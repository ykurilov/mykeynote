// Ход показа в окне показа: позиция, слои, анимации, автопереход.
import { isExternalLink, linkUrl } from "../core/objectLinkUrl";
import type { Transition } from "../bindings/Transition";
import { publishState, type FrozenSlide } from "./channel";
import type { DeckSource } from "./deckSource";
import { FrozenDeck } from "./frozenDeck";
import {
  autoAdvanceDelay,
  firstMove,
  goToNumber,
  idleRestartMs,
  isActionAllowed,
  lastMove,
  linkMove,
  next,
  nextSlideMove,
  prev,
  prevSlideMove,
  skipMove,
  startAt,
  visitSlide,
  type NavAction,
  type ShowDeck,
  type ShowMove,
  type ShowPosition,
} from "./navigation";
import { hiddenAfter } from "./schedule";
import { linkAt } from "./linkHit";
import { ShowMediaPlayer } from "./showMedia";
import { extractSlideMedia } from "./media";
import { drawnAsScene } from "./glScenes";
import type { SlideId } from "../core/types";
import { Animator, createLayer, prepareTwistIncoming, prepareTwistOutgoing, prepareTwistSlide, releaseTwist } from "./stage";

/** Пауза B и W по записи Keynote 14.5: экран гаснет за 130 мс, слайд возвращается за 170 мс. */
export const PAUSE_FADE_IN_MS = 130;
export const PAUSE_FADE_OUT_MS = 170;

export class ShowController {
  position: ShowPosition | null = null;
  ended = false;
  readonly startedAt = Date.now();
  private layer: HTMLDivElement | null = null;
  private animator = Object.assign(new Animator(), { note: (line: string) => this.frameProbe?.note?.(line) });
  private media: ShowMediaPlayer;
  private queue: Promise<void> = Promise.resolve();
  private autoTimer: ReturnType<typeof setTimeout> | null = null;
  private idleTimer: ReturnType<typeof setTimeout> | null = null;
  /** Просмотренные слайды для Z (назад по истории) — по id: номера сдвигаются от правок. */
  private history: SlideId[] = [];
  /** Колода показа: текущий слайд заморожен до ухода с него, правки остальных видны сразу. */
  private view: FrozenDeck;
  /** Картинка текущего слайда, снятая при входе на него. */
  private frozenSvg: { id: SlideId; svg: Promise<string> } | null = null;
  private busy = false;
  /** Замер плавности: начало и конец каждой сборки и перехода. */
  frameProbe: { begin(label: string): void; end(): void; note?(line: string): void } | null = null;
  /** Пауза (B, W, F): чёрный, белый экран или замерший слайд. */
  paused: "black" | "white" | "freeze" | null = null;
  private pauseCover: HTMLDivElement | null = null;
  /** Покрышки паузы, которые ещё растворяются после снятия паузы. */
  private readonly leavingCovers = new Map<HTMLDivElement, ReturnType<typeof setTimeout>>();
  /** Проигрывание записи: листает только запись, человек может лишь выйти (Esc). */
  playback = false;
  /**
   * «Завершить презентацию после последнего слайда»: шаг вперёд на чёрном экране конца
   * закрывает показ, как у Keynote. Выключено по умолчанию — во время эфира показ сам не закрывается.
   */
  exitAfterLastSlide = false;
  /** Щелчок по ссылке на сайт, письмо или телефон: адрес для системы. */
  onOpenLink: ((url: string) => void) | null = null;
  /** Каждое новое состояние показа — для записи. */
  onPublish: ((position: ShowPosition | null, ended: boolean) => void) | null = null;

  constructor(
    private readonly source: DeckSource,
    private readonly frame: HTMLElement,
    private readonly onEnd: () => void,
  ) {
    this.media = new ShowMediaPlayer(source.doc, () => this.publishWindowState());
    this.view = new FrozenDeck(source.deck);
  }

  /** Колода, по которой идёт показ (номера в `position` — по ней). */
  get deck(): ShowDeck {
    return this.view.deck;
  }

  start(position: ShowPosition): void {
    this.touch();
    this.run(() => this.enter(position));
  }

  /**
   * Действие от клавиш, мыши или докладчика. Идущая анимация доигрывается сразу.
   * `auto` — шаг сделал сам показ (таймер), а не человек.
   */
  act(action: NavAction, auto = false): void {
    if (!auto && this.playback && action !== "end") return;
    if (!auto) {
      if (!isActionAllowed(this.deck, action)) return;
      this.touch();
    }
    if (this.paused) return this.resume();
    this.animator.finishAll();
    this.run(async () => {
      if (action === "end") return this.onEnd();
      if (this.ended) {
        if (this.exitAfterLastSlide && FORWARD.has(action)) return this.onEnd();
        // Без настройки лишний щелчок, пробел или стрелка в конце показа окно не закрывают:
        // во время эфира у зрителей не должно ничего пропасть. Закрывает только «end».
        if (action === "prev" || action === "prevSlide" || action === "back") {
          this.ended = false;
          const pos = this.position;
          if (pos) await this.show(pos, undefined);
        }
        return;
      }
      const pos = this.position;
      if (!pos) return;
      if (action === "back") return this.goBack();
      await this.perform(moveFor(this.deck, pos, action));
    });
  }

  /**
   * Щелчок в точке слайда: если там объект со ссылкой — переход по ней, даже в «Только ссылки».
   * `false` — ссылки под точкой нет, щелчок листает как обычно.
   */
  followLinkAt(p: { x: number; y: number }): boolean {
    const pos = this.position;
    if (this.playback || this.paused || this.ended || !pos) return false;
    const deck = this.deck;
    const link = linkAt(deck.slides[pos.slide].objects, p, hiddenAfter(deck.schedules[pos.slide], pos.step));
    if (!link) return false;
    this.touch();
    if (isExternalLink(link)) {
      // Сайт, письмо, звонок открывает система; показ стоит на месте.
      const url = linkUrl(link);
      if (url) this.onOpenLink?.(url);
      return true;
    }
    this.animator.finishAll();
    this.run(async () => {
      const at = this.position;
      if (!at || this.ended) return;
      const move = linkMove(this.deck, at, link);
      if (move === "back") return this.goBack();
      await this.perform(move);
    });
    return true;
  }

  /**
   * Перейти сразу к позиции (проигрывание записи, докладчик). `slideId` — слайд по id:
   * номер мог сдвинуться, пока просьба шла из другого окна; такого слайда нет — показ стоит.
   */
  jump(to: ShowPosition, slideId?: SlideId): void {
    this.animator.finishAll();
    this.run(() => {
      const slide = slideId === undefined ? to.slide : this.view.indexOf(slideId);
      if (slide === null || !this.deck.slides[slide]) return;
      return this.enter({ slide, step: Math.min(to.step, this.deck.schedules[slide].steps.length) });
    });
  }

  /**
   * Документ изменился (правит редактор или агент во время эфира). Показ держится за
   * текущий слайд: номер следует за ним, а экран не меняется, пока с него не уйдут.
   */
  refresh(): void {
    this.run(() => {
      const before = this.deck.slides.map((s) => s.id);
      this.view.update(this.source.deck);
      this.media.renumber((i) => (before[i] === undefined ? -1 : (this.view.indexOf(before[i]) ?? -1)));
      const id = this.view.current;
      const at = id === null ? null : this.view.indexOf(id);
      if (this.position && at !== null) this.position = { ...this.position, slide: at };
      this.publish();
    });
  }

  /** Текущий слайд таким, каким его заморозил показ, — для докладчика, открытого посреди показа. */
  async frozenSlide(): Promise<FrozenSlide | null> {
    const id = this.view.current;
    const at = id === null ? null : this.view.indexOf(id);
    if (id === null || at === null) return null;
    const svg = await (this.frozenSvg?.id === id ? this.frozenSvg.svg : this.source.svgOf(id));
    return { slide: this.deck.slides[at], svg, before: this.deck.slides.slice(0, at).map((s) => s.id) };
  }

  /** Z или ссылка «Последний просмотренный»: прошлый просмотренный слайд, удалённые минуются. */
  private goBack(): Promise<void> | void {
    const rest = this.history.slice(0, -1);
    while (rest.length > 0 && this.view.indexOf(rest[rest.length - 1]) === null) rest.pop();
    const slide = rest.length > 0 ? this.view.indexOf(rest[rest.length - 1]) : null;
    if (slide === null) return;
    this.history = rest;
    return this.enter({ slide, step: 0 }, undefined, false);
  }

  /** Человек что-то сделал (клавиша, мышь): отсчёт простоя начинается заново. */
  touch(): void {
    if (this.idleTimer) clearTimeout(this.idleTimer);
    this.idleTimer = null;
    const ms = this.playback ? null : idleRestartMs(this.deck.settings);
    if (ms !== null) this.idleTimer = setTimeout(() => this.restartFromBeginning(), ms);
  }

  /** «Перезапускать показ, если не активно»: вернуться к первому слайду. */
  private restartFromBeginning(): void {
    this.touch();
    this.animator.finishAll();
    this.run(async () => {
      const first = startAt(this.deck, 0);
      if (!first) return;
      if (this.position?.slide === first.slide && this.position.step === 0 && !this.ended) return;
      await this.enter(first);
    });
  }

  /** Убрать покрышку паузы и те, что ещё растворяются: новая пауза кладёт свою. */
  private dropPauseCovers(): void {
    this.pauseCover?.remove();
    this.pauseCover = null;
    for (const [cover, timer] of this.leavingCovers) {
      clearTimeout(timer);
      cover.remove();
    }
    this.leavingCovers.clear();
  }

  dispose(): void {
    this.dropPauseCovers();
    if (this.idleTimer) clearTimeout(this.idleTimer);
    if (this.autoTimer) clearTimeout(this.autoTimer);
    this.animator.finishAll();
    this.media.stopAll();
    releaseTwist();
  }

  private run(task: () => Promise<void> | void): void {
    this.queue = this.queue.then(task).catch((e) => console.error("Показ:", e));
  }

  /** B, W, F: пауза. Ход показа и автопереход стоят, пока пауза. */
  pause(kind: "black" | "white" | "freeze"): void {
    this.animator.finishAll();
    this.clearAuto();
    this.paused = kind;
    this.media.pauseAll();
    this.dropPauseCovers();
    if (kind !== "freeze") {
      const cover = document.createElement("div");
      cover.className = `show-pause show-pause--${kind}`;
      // Keynote 14.5 гасит экран за ≈0,13 с (запись 05.12: 4 кадра), а не одним кадром.
      cover.style.animation = `show-pause-in ${PAUSE_FADE_IN_MS}ms linear`;
      this.frame.appendChild(cover);
      this.pauseCover = cover;
    }
    this.publish();
  }

  resume(): void {
    if (!this.paused) return;
    this.paused = null;
    const cover = this.pauseCover;
    this.pauseCover = null;
    if (cover) {
      // И возвращает слайд за ≈0,17 с: покрышка растворяется и только потом уходит.
      cover.style.animation = `show-pause-out ${PAUSE_FADE_OUT_MS}ms ease-in-out forwards`;
      const timer = setTimeout(() => {
        cover.remove();
        this.leavingCovers.delete(cover);
      }, PAUSE_FADE_OUT_MS);
      this.leavingCovers.set(cover, timer);
    }
    this.media.resumeAll();
    this.publish();
    this.scheduleAuto();
  }

  private async perform(move: ShowMove): Promise<void> {
    switch (move.kind) {
      case "build": {
        if (!this.layer || !this.position) return;
        this.position = move.to;
        await this.busyWhile(this.playStepAt(move.to.slide, move.step), `сборка ${this.position.slide + 1}`);
        this.prepareTwistLeave();
        this.scheduleAuto();
        return;
      }
      case "slide":
        return this.enter(move.to, move.transition);
      case "jump":
        return this.enter(move.to);
      case "end":
        this.ended = true;
        this.clearAuto();
        this.media.stopAll();
        this.layer?.remove();
        this.layer = null;
        this.publish();
        return;
      case "none":
        return;
    }
  }

  /** Войти на слайд (с переходом), затем сыграть шаги без щелчка. */
  private async enter(to: ShowPosition, transition?: Transition, remember = true): Promise<void> {
    await this.show(to, transition);
    const at = this.position?.slide ?? to.slide;
    if (remember) this.history = visitSlide(this.history, this.deck.slides[at].id);
    const schedule = this.deck.schedules[at];
    if (to.step === 0 && schedule.steps[0]?.auto && this.layer) {
      this.position = { slide: at, step: 1 };
      await this.busyWhile(this.playStepAt(at, 0), `сборка ${this.position.slide + 1}`);
      this.prepareTwistLeave();
    }
    this.scheduleAuto();
  }

  /** Сыграть шаг слайда: появления и разборки — Web Animations, действия — по кадрам, медиа — плеер. */
  private playStepAt(slide: number, stepIndex: number): Promise<void> {
    const layer = this.layer;
    if (!layer) return Promise.resolve();
    const schedule = this.deck.schedules[slide];
    const step = schedule.steps[stepIndex];
    this.media.playStep(this.deck.slides[slide], step);
    return Promise.all([
      this.animator.playStep(layer, step, this.source.slideSize),
      this.animator.playActions(layer, schedule, stepIndex),
    ]).then(() => undefined);
  }

  /** Пока идёт анимация, индикатор готовности у докладчика красный. */
  private async busyWhile(p: Promise<void>, label: string): Promise<void> {
    this.busy = true;
    this.publish();
    this.frameProbe?.begin(label);
    try {
      await p;
    } finally {
      this.frameProbe?.end();
      this.busy = false;
      this.publish();
    }
  }

  /**
   * Поставить слайд в состоянии «сыграно step шагов». Другой слайд замораживается
   * таким, каков он сейчас; тот же — показывается замороженным.
   */
  private async show(target: ShowPosition, transition: Transition | undefined): Promise<void> {
    this.clearAuto();
    const from = this.position ? this.deck.slides[this.position.slide] : undefined;
    const handoff = this.media.prepareSlideChange(this.position?.slide ?? null, target.slide, this.deck.slides[target.slide]);
    const to = { slide: this.view.enter(target.slide), step: target.step };
    const nextSlide = this.deck.slides[to.slide];
    if (this.frozenSvg?.id !== nextSlide.id) {
      const svg = this.source.svgOf(nextSlide.id);
      this.frozenSvg = { id: nextSlide.id, svg };
      svg.catch(() => {
        if (this.frozenSvg?.svg === svg) this.frozenSvg = null;
      });
    }
    const svg = await this.frozenSvg.svg;
    const schedule = this.deck.schedules[to.slide];
    const incoming = createLayer(svg, schedule, hiddenAfter(schedule, to.step), to.step);
    const outgoing = this.layer;
    const slides = from ? { from, to: nextSlide } : undefined;
    this.frame.appendChild(incoming);
    this.layer = incoming;
    this.position = to;
    this.ended = false;
    const playing = this.animator.playTransition(this.frame, outgoing, incoming, outgoing ? transition : undefined, slides);
    if (outgoing && transition) await this.busyWhile(playing, `переход к ${to.slide + 1}`);
    else {
      this.publish();
      await playing;
    }
    // Ушедший слой со всем деревом слайда — вместе с его анимациями: законченные с заливкой иначе держат его в памяти.
    for (const a of outgoing?.getAnimations({ subtree: true }) ?? []) a.cancel();
    outgoing?.remove();
    // Соседние слайды — после перехода: разбор их SVG посреди ленты стоил бы кадров.
    const live = this.source.deck.slides.findIndex((s) => s.id === nextSlide.id);
    if (live >= 0) this.source.prefetch(live);
    // Следующий переход — «Кручение»: картинки этого и следующего слайда готовятся, пока идёт этот слайд.
    if (drawnAsScene(nextSlide.transition?.effect.type)) {
      prepareTwistSlide(svg, this.frame, this.source.slideSize.width);
      const following = this.deck.slides[to.slide + 1];
      const followingSchedule = this.deck.schedules[to.slide + 1];
      if (following) void this.source.svgOf(following.id).then((next) => {
        prepareTwistSlide(next, this.frame, this.source.slideSize.width);
        if (followingSchedule) void prepareTwistIncoming(next, followingSchedule, this.frame);
      }, () => {});
    }
    this.media.mountSlide(to.slide, nextSlide, schedule, to.step, incoming, this.source.slideSize, handoff);
    if (this.pauseCover) this.frame.appendChild(this.pauseCover);
    this.prepareTwistLeave();
  }

  /** С этого слайда уйдёт «Кручение», все шаги сыграны, медиа нет — снять его конечное состояние, пока он стоит. */
  private prepareTwistLeave(): void {
    const pos = this.position;
    const layer = this.layer;
    if (!pos || !layer) return;
    const slide = this.deck.slides[pos.slide];
    const schedule = this.deck.schedules[pos.slide];
    const frozen = this.frozenSvg;
    if (!drawnAsScene(slide?.transition?.effect.type) || !schedule || pos.step < schedule.steps.length) return;
    if (extractSlideMedia(slide).length > 0 || frozen?.id !== slide.id) return;
    void frozen.svg.then((svg) => {
      if (this.layer === layer) void prepareTwistOutgoing(layer, svg, schedule, this.frame);
    }, () => {});
  }

  private scheduleAuto(): void {
    this.clearAuto();
    const pos = this.position;
    if (!pos) return;
    if (this.paused || this.playback) return;
    const delay = autoAdvanceDelay(this.deck, pos);
    if (delay === null) return;
    this.autoTimer = setTimeout(() => this.act("next", true), delay);
  }

  private clearAuto(): void {
    if (this.autoTimer) clearTimeout(this.autoTimer);
    this.autoTimer = null;
  }

  publish(): void {
    this.onPublish?.(this.position, this.ended);
    this.publishWindowState();
  }

  private publishWindowState(): void {
    const media = this.media.snapshot();
    void publishState({
      position: this.position,
      slideId: this.position ? (this.deck.slides[this.position.slide]?.id ?? null) : null,
      ended: this.ended,
      startedAt: this.startedAt,
      busy: this.busy,
      paused: this.paused,
      media,
    });
  }
}

/** Шаги вперёд: щелчок, клавиши, кнопки докладчика и агент. */
const FORWARD: ReadonlySet<NavAction> = new Set<NavAction>(["next", "nextSlide", "skipNext"]);

function moveFor(deck: ShowDeck, pos: ShowPosition, action: Exclude<NavAction, "end" | "back">): ShowMove {
  switch (action) {
    case "next":
      return next(deck, pos);
    case "prev":
      return prev(deck, pos);
    case "nextSlide":
      return nextSlideMove(deck, pos);
    case "prevSlide":
      return prevSlideMove(deck, pos);
    case "skipNext":
      return skipMove(deck, pos);
    case "first":
      return firstMove(deck);
    case "last":
      return lastMove(deck);
    default:
      return goToNumber(deck, action.goTo);
  }
}
