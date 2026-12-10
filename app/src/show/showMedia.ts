// Воспроизведение видео и аудио в окне показа:
// - видео накладывается поверх слоя слайда только когда запущено (в покое виден SVG-постер);
// - аудио играет без значка (как в Keynote 14);
// - поддержка громкости, обрезки (точная проверка границы по кадрам), повтора (включая «вперёд-назад»),
//   «Запускать по щелчку», «Играть на нескольких слайдах», паузы B/W/F (с сохранением остатка задержки)
//   и синхронизации с окном докладчика.
import type { Size } from "../bindings/Size";
import type { ObjectId, Slide, SlideObject } from "../core/types";
import { effectiveTrimSeconds, mediaSrcUrl } from "../editor/logic/media";
import { clampLiveVideoCornerRadius, clampLiveVideoScale } from "../editor/logic/liveVideo";
import { acquireCameraStream } from "../editor/logic/liveVideoStream";
import {
  buildSafeEmbedUrl,
  WEB_VIDEO_IFRAME_ALLOW,
  WEB_VIDEO_IFRAME_SANDBOX,
  webVideoProviderName,
} from "../editor/logic/webVideo";
import type { ShowMediaSync } from "./channel";
import {
  extractSlideMedia,
  mediaEventsInStep,
  mediaStateAfter,
  nextPlaybackAction,
  planSlideMediaTransition,
  type ActiveMediaTrack,
  type SlideMediaSpec,
  type SlideMediaTransition,
  videoStrokeInset,
} from "./media";
import type { ClickStep, SlideSchedule } from "./schedule";

interface MountedTrack {
  key: string;
  originSlide: number;
  spec: SlideMediaSpec;
  el: HTMLVideoElement | HTMLAudioElement;
  box?: HTMLDivElement;
  playing: boolean;
  hasPlayed: boolean;
  handedOff: boolean;
  hiddenByOut: boolean;
  pausedByShow: boolean;
  destroyed: boolean;
  direction: 1 | -1;
  checkBoundary: (ended: boolean) => void;
  hasTrimEnd: () => boolean;
  cleanup: () => void;
}

interface PendingStepAction {
  timer: ReturnType<typeof setTimeout> | null;
  remainingMs: number;
  scheduledAt: number;
  run: () => void;
}

export class ShowMediaPlayer {
  /** Дорожки текущего слайда (по objectId). */
  private slideTracks = new Map<ObjectId, MountedTrack>();
  /** Аудио с «Играть на нескольких слайдах», перенесённое с предыдущих слайдов. */
  private acrossAudio = new Map<string, MountedTrack>();
  /** Очистка встроенных карточек/плееров «Видео из интернета» на текущем слайде. */
  private webVideoCleanups: (() => void)[] = [];
  /** Очистка потоков камеры «Видеотрансляция» на текущем слайде. */
  private liveVideoCleanups: (() => void)[] = [];
  private pendingSteps = new Set<PendingStepAction>();
  private syncTimer: ReturnType<typeof setInterval> | null = null;
  private frameRaf: number | null = null;
  private frameLastTs = 0;
  private retryWired = false;
  private paused = false;
  private currentSlide = -1;

  constructor(
    private readonly doc: string | undefined,
    private readonly onSync: () => void,
  ) {}

  /**
   * Документ поправили во время показа: номера слайдов сдвинулись. `renumber` даёт новый номер
   * по старому (-1 — слайда больше нет), чтобы сквозное аудио и докладчик держались за свой слайд.
   */
  renumber(renumber: (index: number) => number): void {
    if (this.currentSlide >= 0) this.currentSlide = renumber(this.currentSlide);
    for (const track of [...this.slideTracks.values(), ...this.acrossAudio.values()]) track.originSlide = renumber(track.originSlide);
  }

  /**
   * Перед сменой слайда: зафиксировать активные дорожки, оставить сквозное аудио
   * и остановить медиа уходящего слайда.
   */
  prepareSlideChange(fromSlide: number | null, toSlide: number, nextSlide: Slide): SlideMediaTransition {
    this.clearPendingSteps();
    this.clearWebVideos();
    this.clearLiveVideos();
    const active = this.collectActiveTracks();
    const transition = planSlideMediaTransition(fromSlide, toSlide, nextSlide, active);

    // Переместить аудио текущего слайда, которые нужно сохранить, в acrossAudio.
    for (const track of this.slideTracks.values()) {
      if (track.spec.kind === "audio" && transition.keepAudioKeys.has(track.key)) {
        this.acrossAudio.set(track.key, track);
      } else {
        this.destroyTrack(track);
      }
    }
    this.slideTracks.clear();

    // Остановить сквозное аудио, которое больше не должно играть (возврат назад и т.п.).
    for (const [key, track] of [...this.acrossAudio.entries()]) {
      if (!transition.keepAudioKeys.has(key)) {
        this.destroyTrack(track);
        this.acrossAudio.delete(key);
      }
    }

    this.updateTimers();
    return transition;
  }

  /** Смонтировать медиа текущего слайда поверх `layer` и привести их к состоянию `stepsDone`. */
  mountSlide(
    slideIndex: number,
    slide: Slide,
    schedule: SlideSchedule,
    stepsDone: number,
    layer: HTMLElement,
    slideSize: Size,
    transition?: SlideMediaTransition,
  ): void {
    this.currentSlide = slideIndex;
    this.clearWebVideos();
    this.clearLiveVideos();
    const specs = extractSlideMedia(slide);
    const webVideos = collectSlideWebVideos(slide.objects);
    const liveVideos = collectSlideLiveVideos(slide.objects);
    if (specs.length === 0 && webVideos.length === 0 && liveVideos.length === 0) {
      this.updateTimers();
      this.onSync();
      return;
    }

    const states = mediaStateAfter(slide, schedule, stepsDone);
    let mediaLayer: HTMLDivElement | null = null;
    const ensureMediaLayer = () => {
      if (!mediaLayer) {
        mediaLayer = document.createElement("div");
        mediaLayer.className = "show-media-layer";
        layer.appendChild(mediaLayer);
      }
      return mediaLayer;
    };

    for (const spec of specs) {
      const handoff = spec.kind === "video" ? transition?.videoHandoff.get(spec.objectId) : undefined;
      const autoStartsOnEnter =
        stepsDone === 0 &&
        schedule.steps[0]?.auto === true &&
        schedule.steps[0].animations.some(
          (a) => a.target.object === spec.objectId && (a.effect.type === "startMovie" || a.effect.type === "startAudio"),
        );
      const startsNow = Boolean(handoff) || states.get(spec.objectId) === "playing" || autoStartsOnEnter;

      const track = this.createTrack(slideIndex, spec, slideSize, startsNow, ensureMediaLayer);
      this.slideTracks.set(spec.objectId, track);

      if (handoff) {
        track.handedOff = true;
        this.startTrack(track, handoff.currentTimeS, handoff.direction);
      } else if (states.get(spec.objectId) === "playing") {
        this.startTrack(track);
      }
    }

    for (const wvObj of webVideos) {
      this.mountWebVideo(wvObj, slideSize, ensureMediaLayer());
    }
    for (const lvObj of liveVideos) {
      this.mountLiveVideo(lvObj, slideSize, ensureMediaLayer());
    }

    this.updateTimers();
    this.onSync();
  }

  /** Выполнить запуски/остановки медиа, приходящиеся на шаг `step`. */
  playStep(slide: Slide, step: ClickStep): void {
    const events = mediaEventsInStep(slide, step);
    if (events.length === 0) return;

    const runAction = (objectId: ObjectId, action: "start" | "stop", hideOnStop: boolean) => {
      const track = this.slideTracks.get(objectId);
      if (!track || track.destroyed) return;
      if (action === "start") {
        track.hiddenByOut = false;
        if (track.handedOff) {
          track.handedOff = false;
          if (track.playing) {
            this.updateTimers();
            this.onSync();
            return;
          }
        }
        this.startTrack(track);
      } else {
        track.handedOff = false;
        if (hideOnStop) track.hiddenByOut = true;
        this.stopTrack(track);
      }
      this.updateTimers();
      this.onSync();
    };

    // Определить, какие остановки пришли из визуального выхода (out) — тогда видео надо скрыть.
    const visualOutObjects = new Set(
      step.animations
        .filter((a) => a.phase === "out" && a.effect.type !== "stopMovie" && a.effect.type !== "stopAudio")
        .map((a) => a.target.object),
    );

    for (const ev of events) {
      const hideOnStop = ev.action === "stop" && visualOutObjects.has(ev.objectId);
      const run = () => runAction(ev.objectId, ev.action, hideOnStop);
      if (ev.delayMs <= 0 && !this.paused) {
        run();
      } else {
        const job: PendingStepAction = { timer: null, remainingMs: Math.max(0, ev.delayMs), scheduledAt: 0, run };
        this.pendingSteps.add(job);
        if (!this.paused) this.armPendingStep(job);
      }
    }
  }

  /** Пауза показа (B, W, F): поставить на паузу все играющие видео, аудио и отложенные шаги. */
  pauseAll(): void {
    if (this.paused) return;
    this.paused = true;
    const now = Date.now();
    for (const job of this.pendingSteps) {
      if (job.timer !== null) {
        clearTimeout(job.timer);
        job.timer = null;
        job.remainingMs = Math.max(0, job.remainingMs - (now - job.scheduledAt));
      }
    }
    for (const track of this.allTracks()) {
      if (track.playing) {
        track.pausedByShow = true;
        track.playing = false;
        track.el.pause();
      }
    }
    this.updateTimers();
    this.onSync();
  }

  /** Снятие паузы показа: продолжить то, что играло, и доиграть отложенные шаги с остатком времени. */
  resumeAll(): void {
    if (!this.paused) return;
    this.paused = false;
    for (const track of this.allTracks()) {
      if (track.pausedByShow) {
        track.pausedByShow = false;
        track.playing = true;
        if (track.direction === 1) this.tryPlay(track);
      }
    }
    for (const job of [...this.pendingSteps]) {
      this.armPendingStep(job);
    }
    this.updateTimers();
    this.onSync();
  }

  /** Полная остановка (конец показа, закрытие окна). */
  stopAll(): void {
    this.paused = false;
    this.clearPendingSteps();
    this.clearWebVideos();
    this.clearLiveVideos();
    for (const track of this.slideTracks.values()) this.destroyTrack(track);
    this.slideTracks.clear();
    for (const track of this.acrossAudio.values()) this.destroyTrack(track);
    this.acrossAudio.clear();
    this.unwireRetry();
    this.updateTimers();
    this.onSync();
  }

  /** Снимок состояния медиа для окна докладчика. */
  snapshot(): ShowMediaSync[] {
    const now = Date.now();
    const out: ShowMediaSync[] = [];
    for (const track of this.slideTracks.values()) {
      if (!track.hasPlayed && !track.playing) continue;
      if (track.hiddenByOut) continue;
      out.push({
        slide: this.currentSlide,
        objectId: track.spec.objectId,
        kind: track.spec.kind,
        media: track.spec.media,
        playing: track.playing,
        hasPlayed: track.hasPlayed,
        currentTimeS: Number.isFinite(track.el.currentTime) ? track.el.currentTime : track.spec.trimStartMs / 1000,
        updatedAt: now,
        trimStartMs: track.spec.trimStartMs,
        trimEndMs: track.spec.trimEndMs,
        repeat: track.spec.repeat,
        direction: track.direction,
      });
    }
    return out;
  }

  private armPendingStep(job: PendingStepAction): void {
    job.scheduledAt = Date.now();
    job.timer = setTimeout(() => {
      job.timer = null;
      if (!this.pendingSteps.delete(job)) return;
      if (!this.paused) job.run();
    }, job.remainingMs);
  }

  private clearPendingSteps(): void {
    for (const job of this.pendingSteps) {
      if (job.timer !== null) clearTimeout(job.timer);
      job.timer = null;
    }
    this.pendingSteps.clear();
  }

  private allTracks(): MountedTrack[] {
    return [...this.slideTracks.values(), ...this.acrossAudio.values()];
  }

  private collectActiveTracks(): ActiveMediaTrack[] {
    return this.allTracks().map((t) => ({
      key: t.key,
      objectId: t.spec.objectId,
      kind: t.spec.kind,
      media: t.spec.media,
      originSlide: t.originSlide,
      playAcrossSlides: t.spec.playAcrossSlides,
      currentTimeS: Number.isFinite(t.el.currentTime) ? t.el.currentTime : t.spec.trimStartMs / 1000,
      direction: t.direction,
      playing: t.playing || t.pausedByShow,
    }));
  }

  private createTrack(
    slideIndex: number,
    spec: SlideMediaSpec,
    slideSize: Size,
    startsNow: boolean,
    ensureMediaLayer: () => HTMLDivElement,
  ): MountedTrack {
    const isVideo = spec.kind === "video";
    const el = isVideo ? document.createElement("video") : document.createElement("audio");
    if (isVideo) {
      const video = el as HTMLVideoElement;
      video.className = "show-media-video";
      video.playsInline = true;
      const flips = `${spec.flipHorizontal ? "scaleX(-1) " : ""}${spec.flipVertical ? "scaleY(-1)" : ""}`.trim();
      if (flips) video.style.transform = flips;
    }
    el.preload = startsNow ? "auto" : "metadata";
    el.volume = spec.volume;
    if (this.doc) el.src = mediaSrcUrl(this.doc, spec.media);

    let box: HTMLDivElement | undefined;
    if (isVideo) {
      box = document.createElement("div");
      box.className = "show-media-box";
      box.dataset.objectId = spec.objectId;
      const inset = videoStrokeInset(spec.frame.width, spec.frame.height, spec.strokeWidth);
      box.style.left = `${((spec.frame.x + inset) / slideSize.width) * 100}%`;
      box.style.top = `${((spec.frame.y + inset) / slideSize.height) * 100}%`;
      box.style.width = `${((spec.frame.width - 2 * inset) / slideSize.width) * 100}%`;
      box.style.height = `${((spec.frame.height - 2 * inset) / slideSize.height) * 100}%`;
      if (spec.frame.rotation) box.style.transform = `rotate(${spec.frame.rotation}deg)`;
      if (spec.opacity < 1) box.style.opacity = String(spec.opacity);
      box.style.display = "none";
      box.appendChild(el);
      ensureMediaLayer().appendChild(box);
    }

    const getBounds = () => {
      const elDur = Number.isFinite(el.duration) && el.duration > 0 ? Math.round(el.duration * 1000) : undefined;
      return effectiveTrimSeconds(spec.durationMs ?? elDur, spec.trimStartMs, spec.trimEndMs);
    };

    const handleBoundary = (ended: boolean) => {
      if (!track.playing || track.destroyed) return;
      const { startS, endS } = getBounds();
      const step = nextPlaybackAction(el.currentTime, startS, endS, spec.repeat, track.direction, ended);
      if (step.kind === "continue") return;
      if (step.kind === "loop") {
        el.currentTime = step.seekS;
        track.direction = 1;
        this.tryPlay(track);
        this.onSync();
      } else if (step.kind === "reverse") {
        if (spec.kind === "video") {
          el.pause();
          track.direction = -1;
          this.updateTimers();
          this.onSync();
        } else {
          // Аудио в браузере назад не декодируется — повторяем с начала обрезки.
          el.currentTime = startS;
          this.tryPlay(track);
        }
      } else if (step.kind === "stop") {
        el.pause();
        if (endS !== null && el.currentTime > endS) {
          try {
            el.currentTime = endS;
          } catch {
            // happy-dom
          }
        }
        track.playing = false;
        this.updateTimers();
        this.onSync();
      }
    };

    const track: MountedTrack = {
      key: `${slideIndex}:${spec.objectId}`,
      originSlide: slideIndex,
      spec,
      el,
      box,
      playing: false,
      hasPlayed: false,
      handedOff: false,
      hiddenByOut: false,
      pausedByShow: false,
      destroyed: false,
      direction: 1,
      checkBoundary: handleBoundary,
      hasTrimEnd: () => spec.trimEndMs !== undefined,
      cleanup: () => {},
    };

    const onLoadedMetadata = () => {
      if (track.destroyed) return;
      el.volume = spec.volume;
      const { startS } = getBounds();
      if (el.currentTime < startS) {
        try {
          el.currentTime = startS;
        } catch {
          // Среда без реализации seek (например, happy-dom).
        }
      }
      if (track.playing && track.direction === 1) this.tryPlay(track);
    };
    const onTimeUpdate = () => handleBoundary(false);
    const onEnded = () => handleBoundary(true);

    el.addEventListener("loadedmetadata", onLoadedMetadata);
    el.addEventListener("timeupdate", onTimeUpdate);
    el.addEventListener("ended", onEnded);

    track.cleanup = () => {
      track.destroyed = true;
      el.removeEventListener("loadedmetadata", onLoadedMetadata);
      el.removeEventListener("timeupdate", onTimeUpdate);
      el.removeEventListener("ended", onEnded);
      el.pause();
      el.removeAttribute("src");
      try {
        el.load();
      } catch {
        // happy-dom
      }
      box?.remove();
    };

    return track;
  }

  private startTrack(track: MountedTrack, resumeAtS?: number, direction: 1 | -1 = 1): void {
    const { startS } = effectiveTrimSeconds(track.spec.durationMs, track.spec.trimStartMs, track.spec.trimEndMs);
    const seekS = resumeAtS !== undefined ? Math.max(startS, resumeAtS) : startS;
    track.hasPlayed = true;
    track.direction = direction;
    if (track.el.preload !== "auto") track.el.preload = "auto";
    if (track.box && !track.hiddenByOut) track.box.style.display = "";
    try {
      if (track.el.readyState >= 1 || resumeAtS !== undefined || startS > 0) {
        track.el.currentTime = seekS;
      }
    } catch {
      // Отложенная установка произойдёт в loadedmetadata.
    }
    track.el.volume = track.spec.volume;
    if (this.paused) {
      track.pausedByShow = true;
      track.playing = false;
      return;
    }
    track.playing = true;
    if (direction === 1 && this.doc) this.tryPlay(track);
  }

  private stopTrack(track: MountedTrack): void {
    track.playing = false;
    track.pausedByShow = false;
    track.el.pause();
    if (track.box && (track.hiddenByOut || !track.hasPlayed)) {
      track.box.style.display = "none";
    }
  }

  private destroyTrack(track: MountedTrack): void {
    track.playing = false;
    track.pausedByShow = false;
    track.cleanup();
  }

  private tryPlay(track: MountedTrack): void {
    if (!this.doc || track.destroyed) return;
    const p = track.el.play();
    if (p && typeof p.catch === "function") {
      p.catch((err: unknown) => {
        // AbortError приходит от pause()/load() при уходе со слайда или остановке — слушатель жеста не вешаем.
        if (track.destroyed || !track.playing) return;
        const name = (err as { name?: string } | null)?.name;
        if (name === "AbortError") return;
        this.wireRetry();
      });
    }
  }

  private onUserGesture = () => {
    this.unwireRetry();
    if (this.paused) return;
    for (const track of this.allTracks()) {
      if (!track.destroyed && track.playing && track.direction === 1 && track.el.paused) {
        void track.el.play()?.catch?.(() => {});
      }
    }
  };

  private wireRetry(): void {
    if (this.retryWired || typeof window === "undefined") return;
    this.retryWired = true;
    window.addEventListener("keydown", this.onUserGesture, { once: true });
    window.addEventListener("pointerdown", this.onUserGesture, { once: true });
  }

  private unwireRetry(): void {
    if (!this.retryWired || typeof window === "undefined") return;
    this.retryWired = false;
    window.removeEventListener("keydown", this.onUserGesture);
    window.removeEventListener("pointerdown", this.onUserGesture);
  }

  private clearWebVideos(): void {
    for (const fn of this.webVideoCleanups) fn();
    this.webVideoCleanups = [];
  }

  /** Интерактивный плеер «Видео из интернета» в показе: песочница + честный офлайн с постером. */
  private mountWebVideo(obj: SlideObject, slideSize: Size, container: HTMLDivElement): void {
    if (obj.content.type !== "webVideo") return;
    const wv = obj.content;
    const f = obj.frame;
    const box = document.createElement("div");
    box.className = "show-media-box show-web-video-box";
    const inset = videoStrokeInset(f.width, f.height, wv.stroke?.width ?? 0);
    const x = f.x + inset;
    const y = f.y + inset;
    const w = Math.max(1, f.width - inset * 2);
    const h = Math.max(1, f.height - inset * 2);
    box.style.left = `${(x / slideSize.width) * 100}%`;
    box.style.top = `${(y / slideSize.height) * 100}%`;
    box.style.width = `${(w / slideSize.width) * 100}%`;
    box.style.height = `${(h / slideSize.height) * 100}%`;
    box.style.opacity = String(obj.opacity);
    if (f.rotation) box.style.transform = `rotate(${f.rotation}deg)`;

    let active = false;
    const providerName = webVideoProviderName(wv.provider);
    const posterUrl = this.doc && wv.poster ? mediaSrcUrl(this.doc, wv.poster) : null;

    const stopBubble = (e: Event) => e.stopPropagation();

    const renderIdle = () => {
      active = false;
      box.classList.remove("show-web-video-box--active");
      box.replaceChildren();
      const btn = document.createElement("button");
      btn.type = "button";
      btn.className = "show-web-video-play";
      btn.title = "Воспроизвести видео из интернета";
      btn.setAttribute("aria-label", "Воспроизвести видео из интернета");
      btn.innerHTML = `<svg viewBox="0 0 24 24" width="38" height="38" aria-hidden="true"><path d="M7.5 3.5v17L20.5 12z" fill="currentColor"/></svg>`;
      btn.addEventListener("pointerdown", stopBubble);
      btn.addEventListener("click", (e) => {
        e.stopPropagation();
        renderActive();
      });
      box.appendChild(btn);
    };

    const renderOffline = (invalid: boolean) => {
      box.classList.add("show-web-video-box--active");
      box.replaceChildren();
      const wrap = document.createElement("div");
      wrap.className = "show-web-video-offline";
      wrap.setAttribute("role", "status");
      wrap.addEventListener("pointerdown", stopBubble);
      wrap.addEventListener("click", stopBubble);
      if (posterUrl) {
        const img = document.createElement("img");
        img.className = "show-web-video-offline__poster";
        img.src = posterUrl;
        img.alt = "";
        img.onerror = () => {
          img.style.display = "none";
        };
        wrap.appendChild(img);
      }
      const card = document.createElement("div");
      card.className = "show-web-video-offline__card";
      const title = document.createElement("div");
      title.className = "show-web-video-offline__title";
      title.textContent = invalid ? "Недопустимая ссылка видео" : "Нет подключения к интернету";
      const sub = document.createElement("div");
      sub.className = "show-web-video-offline__sub";
      sub.textContent = invalid
        ? "Поддерживаются только видео YouTube и Vimeo."
        : `Видео из интернета (${providerName}) недоступно без сети.`;
      const actions = document.createElement("div");
      actions.className = "show-web-video-offline__actions";
      if (!invalid) {
        const retry = document.createElement("button");
        retry.type = "button";
        retry.className = "show-web-video-offline__btn";
        retry.textContent = "Повторить";
        retry.addEventListener("click", (e) => {
          e.stopPropagation();
          renderActive();
        });
        actions.appendChild(retry);
      }
      const close = document.createElement("button");
      close.type = "button";
      close.className = "show-web-video-offline__btn";
      close.textContent = "Закрыть";
      close.addEventListener("click", (e) => {
        e.stopPropagation();
        renderIdle();
      });
      actions.appendChild(close);
      card.append(title, sub, actions);
      wrap.appendChild(card);
      box.appendChild(wrap);
    };

    const renderActive = (autoplay = true) => {
      active = true;
      const embedUrl = buildSafeEmbedUrl(wv, autoplay);
      if (!embedUrl) {
        renderOffline(true);
        return;
      }
      const isOnline = typeof navigator === "undefined" ? true : navigator.onLine !== false;
      if (!isOnline) {
        renderOffline(false);
        return;
      }
      box.classList.add("show-web-video-box--active");
      box.replaceChildren();
      const iframe = document.createElement("iframe");
      iframe.className = "show-web-video-iframe";
      iframe.src = embedUrl;
      iframe.title = wv.title || `Видео ${providerName}`;
      iframe.setAttribute("sandbox", WEB_VIDEO_IFRAME_SANDBOX);
      iframe.setAttribute("allow", WEB_VIDEO_IFRAME_ALLOW);
      iframe.referrerPolicy = "strict-origin-when-cross-origin";
      iframe.allowFullscreen = true;
      iframe.addEventListener("error", () => {
        if (active) renderOffline(false);
      });
      box.append(iframe);
    };

    const onOffline = () => {
      if (active) renderOffline(false);
    };
    const onOnline = () => {
      if (active) renderActive();
    };
    if (typeof window !== "undefined") {
      window.addEventListener("offline", onOffline);
      window.addEventListener("online", onOnline);
    }

    if (wv.loadOnClick === false) {
      renderActive(false);
    } else {
      renderIdle();
    }
    container.appendChild(box);
    this.webVideoCleanups.push(() => {
      active = false;
      if (typeof window !== "undefined") {
        window.removeEventListener("offline", onOffline);
        window.removeEventListener("online", onOnline);
      }
      box.remove();
    });
  }

  private clearLiveVideos(): void {
    for (const cleanup of this.liveVideoCleanups) {
      try {
        cleanup();
      } catch {
        // ignore cleanup error
      }
    }
    this.liveVideoCleanups = [];
  }

  private mountLiveVideo(obj: SlideObject, slideSize: Size, container: HTMLElement): void {
    if (obj.content.type !== "liveVideo") return;
    const lv = obj.content;
    const f = obj.frame;
    const inset = videoStrokeInset(f.width, f.height, lv.stroke?.width ?? 0);
    const x = f.x + inset;
    const y = f.y + inset;
    const w = Math.max(1, f.width - inset * 2);
    const h = Math.max(1, f.height - inset * 2);

    const box = document.createElement("div");
    box.className = "show-media-box";
    box.style.left = `${(x / slideSize.width) * 100}%`;
    box.style.top = `${(y / slideSize.height) * 100}%`;
    box.style.width = `${(w / slideSize.width) * 100}%`;
    box.style.height = `${(h / slideSize.height) * 100}%`;
    box.style.opacity = String(obj.opacity);
    box.style.overflow = "hidden";
    box.style.pointerEvents = "none";
    if (f.rotation) box.style.transform = `rotate(${f.rotation}deg)`;
    if (lv.mask === "circle") {
      box.style.borderRadius = "50%";
    } else if ((lv.cornerRadius ?? 0) > 0) {
      const cr = clampLiveVideoCornerRadius(lv.cornerRadius ?? 0);
      const rx = (cr / Math.max(1, w)) * 100;
      const ry = (cr / Math.max(1, h)) * 100;
      box.style.borderRadius = `${rx}% / ${ry}%`;
    }

    const video = document.createElement("video");
    video.className = "live-video-canvas__video";
    video.autoplay = true;
    video.playsInline = true;
    video.muted = true;
    const zoom = clampLiveVideoScale(lv.scale);
    const sx = (obj.flipHorizontal ? -1 : 1) * zoom;
    const sy = (obj.flipVertical ? -1 : 1) * zoom;
    video.style.transform = `scale(${sx}, ${sy})`;
    video.style.display = "none";
    box.appendChild(video);
    container.appendChild(box);

    let cancelled = false;
    let release: (() => void) | null = null;
    void acquireCameraStream(lv.deviceId)
      .then((acquired) => {
        if (cancelled) {
          acquired.release();
          return;
        }
        release = acquired.release;
        video.srcObject = acquired.stream;
        video.style.display = "block";
        void video.play().catch(() => {});
      })
      .catch(() => {
        // При недоступной камере остаётся карточка, отрисованная SVG-слоем слайда.
      });

    this.liveVideoCleanups.push(() => {
      cancelled = true;
      video.srcObject = null;
      release?.();
      box.remove();
    });
  }

  private updateTimers(): void {
    const tracks = this.allTracks();
    const anyPlayingVideo = tracks.some((t) => t.playing && t.spec.kind === "video");
    const needsFrameLoop = tracks.some(
      (t) => t.playing && (t.direction === -1 || t.hasTrimEnd() || t.spec.repeat !== "none"),
    );

    if (anyPlayingVideo && !this.syncTimer) {
      this.syncTimer = setInterval(() => this.onSync(), 1000);
    } else if (!anyPlayingVideo && this.syncTimer) {
      clearInterval(this.syncTimer);
      this.syncTimer = null;
    }

    if (needsFrameLoop && this.frameRaf === null && typeof requestAnimationFrame === "function") {
      this.frameLastTs = performance.now();
      const tick = (now: number) => {
        const dt = Math.max(0, (now - this.frameLastTs) / 1000);
        this.frameLastTs = now;
        for (const t of this.allTracks()) {
          if (!t.playing || t.destroyed) continue;
          if (t.direction === -1 && t.spec.kind === "video") {
            const elDur = Number.isFinite(t.el.duration) && t.el.duration > 0 ? Math.round(t.el.duration * 1000) : undefined;
            const { startS, endS } = effectiveTrimSeconds(t.spec.durationMs ?? elDur, t.spec.trimStartMs, t.spec.trimEndMs);
            const next = Math.max(startS, t.el.currentTime - dt);
            t.el.currentTime = next;
            const action = nextPlaybackAction(next, startS, endS, t.spec.repeat, -1, false);
            if (action.kind === "forward") {
              t.el.currentTime = action.seekS;
              t.direction = 1;
              this.tryPlay(t);
              this.onSync();
            }
          } else if (t.direction === 1 && (t.hasTrimEnd() || t.spec.repeat !== "none")) {
            // Покадровая проверка конца обрезки — без перелёта до 250 мс от timeupdate.
            t.checkBoundary(false);
          }
        }
        const stillNeeded = this.allTracks().some(
          (t) => t.playing && !t.destroyed && (t.direction === -1 || t.hasTrimEnd() || t.spec.repeat !== "none"),
        );
        if (stillNeeded) {
          this.frameRaf = requestAnimationFrame(tick);
        } else {
          this.frameRaf = null;
        }
      };
      this.frameRaf = requestAnimationFrame(tick);
    } else if (!needsFrameLoop && this.frameRaf !== null && typeof cancelAnimationFrame === "function") {
      cancelAnimationFrame(this.frameRaf);
      this.frameRaf = null;
    }
  }
}

function collectSlideWebVideos(objects: readonly SlideObject[]): SlideObject[] {
  const out: SlideObject[] = [];
  for (const o of objects) {
    if (o.content.type === "webVideo") out.push(o);
    else if (o.content.type === "group") out.push(...collectSlideWebVideos(o.content.objects));
  }
  return out;
}

function collectSlideLiveVideos(objects: readonly SlideObject[]): SlideObject[] {
  const out: SlideObject[] = [];
  for (const o of objects) {
    if (o.content.type === "liveVideo") out.push(o);
    else if (o.content.type === "group") out.push(...collectSlideLiveVideos(o.content.objects));
  }
  return out;
}
