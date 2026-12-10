// Окно показа (?view=show) и окно докладчика (?view=presenter).
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";
import { useEffect, useRef, useState, type CSSProperties } from "react";
import { flushSync } from "react-dom";

import type { MediaInfo } from "../bindings/MediaInfo";
import type { ShowRecording } from "../bindings/ShowRecording";
import { core } from "../core/api";
import type { SlideId } from "../core/types";
import { errorMessage } from "../core/errors";
import { slideFrameStyle } from "./slideFit";
import { watchSlideshowPrefs } from "../prefs/slideshowPrefs";
import { onHello, onNav, onState, publishFrozen, sendPresenter, type ShowRequest } from "./channel";
import { createFrameProbe } from "./frameStats";
import { keepShowAwake } from "./keepAwake";
import { clickTurnsSlide, createHoverChrome } from "./hoverChrome";
import { ShowController } from "./controller";
import { DeckSource } from "./deckSource";
import { isNavAction, showKey } from "./keys";
import { startAt, type ShowDeck } from "./navigation";
import { ShortcutsHelp } from "./ShortcutsHelp";
import { listenForwardedKeys, toggleShortcutsWindow } from "./shortcutsWindowLink";
import { ShowNavigator } from "./ShowNavigator";
import { closeWithSlide } from "./navigatorLeave";
import { playSoundtrack, soundtrackToPlay } from "./soundtrack";
import { PresenterView } from "./PresenterView";
import { RecordingPlayer } from "./recordingSession";
import { loadVoice } from "./voice";
import { MotionBlur } from "./motionBlur";
import { whenPresenterDrawn } from "./presenterPainted";
import "./show.css";

export function ShowWindow({ presenter }: { presenter: boolean }) {
  const params = new URLSearchParams(window.location.search);
  const doc = params.get("doc");
  const from = params.get("slide");
  const windowed = params.get("windowed") === "1";
  const recording = params.get("recording");
  const mode = recording === "record" || recording === "play" ? recording : null;
  useEffect(() => {
    if (!presenter) return;
    // «В окне» окно докладчика прозрачно, пока не нарисует текущий слайд: программа ждёт этого сигнала.
    return whenPresenterDrawn(document.body, () => void invoke("show_window_painted").catch((e) => console.error(e)));
  }, [presenter]);
  if (!doc) return <div className="show-root show-root--pointer"><div className="show-message">Не указан документ для показа</div></div>;
  return presenter ? <PresenterView doc={doc} recordingStudio={mode === "record"} /> : <SlideshowView doc={doc} from={from} windowed={windowed} mode={mode} />;
}

export const stopShow = () => invoke("show_stop").catch((e) => console.error(e));

/** Сохранить запись показа: сначала голос медиафайлом, затем запись одной командой (отменяется). */
export async function saveRecording(doc: string, rec: ShowRecording, voice: { bytes: Uint8Array; mime: string } | null): Promise<ShowRecording> {
  const audio = voice ? (await invoke<MediaInfo>("show_add_recording_audio", voice.bytes, { headers: { doc, mime: voice.mime } })).id : undefined;
  const saved: ShowRecording = audio ? { ...rec, audio } : rec;
  await core.execute(doc, { type: "setRecording", recording: saved });
  return saved;
}

/** Через сколько после начала показа рисовать миниатюры закрытого навигатора: старт уже сыгран. */
const NAVIGATOR_PREPARE_MS = 1500;

function SlideshowView({ doc, from, windowed, mode }: { doc: string; from: string | null; windowed: boolean; mode: "record" | "play" | null }) {
  const frameRef = useRef<HTMLDivElement>(null);
  const [aspect, setAspect] = useState(16 / 9);
  const [slideWidth, setSlideWidth] = useState(0);
  const [scaleSlidesToFit, setScaleSlidesToFit] = useState<boolean | null>(null);
  const [buffer, setBuffer] = useState("");
  const [pointer, setPointer] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [strip, setStrip] = useState(false);
  /** C: указатель виден всегда, S: номер слайда в углу, ?: окно сочетаний клавиш. */
  const [pointerOn, setPointerOn] = useState(false);
  const [slideNumber, setSlideNumber] = useState<number | null>(null);
  const [numberOn, setNumberOn] = useState(false);
  const [help, setHelp] = useState(false);
  /** Навигатор слайдов (набран номер): колода и слайд на экране в миг открытия. */
  const [nav, setNav] = useState<{ deck: ShowDeck; current: number; svgOf: (id: SlideId) => Promise<string> } | null>(null);
  /** Щелчки в навигаторе: перейти к слайду по номеру, закрыть. */
  const navActions = useRef<{ go: (n: number) => void; close: () => void } | null>(null);

  useEffect(() => {
    const frame = frameRef.current!;
    const source = new DeckSource(doc, "show");
    let controller: ShowController | null = null;
    let typed = "";
    const cleanups: Array<() => void> = [];
    let disposed = false;

    const request = (r: ShowRequest) => {
      if (mode === "play" && r !== "end") return;
      if (typeof r === "object" && "jump" in r) controller?.jump(r.jump, r.slideId);
      else if (isNavAction(r)) controller?.act(r);
      else if (r === "resume") controller?.resume();
      else if (r === "pointer") setPointerOn((v) => !v);
      else if (r === "slideNumber") setNumberOn((v) => !v);
      else controller?.pause(r.pause);
    };
    const svgOf = (id: SlideId) => source.svgOf(id);
    /** Навигатор с колодой и слайдом на экране сейчас; закрытый остаётся в окне с готовыми миниатюрами. */
    const placeNavigator = () => controller && setNav({ deck: controller.deck, current: controller.position?.slide ?? -1, svgOf });
    const setTyped = (value: string) => {
      if (value && !typed) placeNavigator();
      typed = value;
      setBuffer(value);
    };
    // Переход из навигатора: поле, жёлтая рамка и новый слайд меняются одним кадром, затем полоса уезжает,
    // как у Keynote 14.5. Клавиши уже идут показу; полоса закрывается, когда показ поставил слайд.
    const markGoing = (n: number) => setNav((v) => v && { ...v, current: Math.min(Math.max(n - 1, 0), v.deck.slides.length - 1) });
    const leave = closeWithSlide((n) =>
      flushSync(() => {
        markGoing(n);
        if (typed === "") setBuffer("");
      }),
    );
    cleanups.push(() => leave.cancel());
    const goFromNavigator = (n: number) => {
      typed = "";
      leave.going(n);
      request({ goTo: n });
    };
    navActions.current = {
      go: goFromNavigator,
      close: () => setTyped(""),
    };
    const onKey = (e: KeyboardEvent) => {
      const navigatorOpen = typed !== "";
      const r = showKey(e, typed, !!controller?.paused, controller?.deck.slides.length);
      if (r.command && typeof r.command === "object" && "goTo" in r.command) {
        e.preventDefault();
        goFromNavigator(r.command.goTo);
        return;
      }
      setTyped(r.buffer);
      // Клавиши навигатора — его: иначе Esc дойдёт до macOS, та выведет окно из полного экрана и закроет показ.
      if (navigatorOpen || r.buffer) e.preventDefault();
      const c = r.command;
      if (!c) return;
      e.preventDefault();
      // «В окне» справка — отдельное окно, как у Keynote 14.5; во весь экран — панель поверх.
      if (c === "help") {
        if (windowed) void toggleShortcutsWindow();
        else setHelp((v) => !v);
      } else if (c === "hide") invoke("show_hide_app").catch((err) => console.error(err));
      else if (c === "resetTimer" || c === "navigator" || c === "notesUp" || c === "notesDown" || c === "fontUp" || c === "fontDown") void sendPresenter(c);
      else if (c === "swap") invoke("show_swap_displays").catch((err) => console.error(err));
      else request(c);
    };
    const onClick = (e: MouseEvent) => {
      if (mode === "play" || !clickTurnsSlide(e.button, e.target as Element | null)) return;
      if (controller?.followLinkAt(slidePoint(frame, e, source.slideSize))) return;
      controller?.act("next");
    };
    // «В окне»: полоска и кнопки окна — только пока курсор над окном и двигается.
    const chrome = windowed
      ? createHoverChrome((visible) => {
          setStrip(visible);
          invoke("show_window_chrome", { visible }).catch((e) => console.error(e));
        })
      : null;
    const onLeave = () => chrome?.leave();
    // Окно без фокуса не получает движений мыши: курсор над ним сообщает программа.
    if (windowed) {
      // Клавиши, нажатые в окне «Сочетания клавиш», действуют на показ, как у Keynote.
      listenForwardedKeys()
        .then((un) => (disposed ? un() : cleanups.push(un)))
        .catch((e) => console.error(e));
    }
    if (chrome) {
      getCurrentWebviewWindow()
        .listen<boolean>("show-pointer", (e) => {
          if (e.payload) onMove();
          else chrome.leave();
        })
        .then((un) => (disposed ? un() : cleanups.push(un)))
        .catch((e) => console.error(e));
    }
    const onContext = (e: MouseEvent) => {
      e.preventDefault();
      if (mode !== "play") controller?.act("prev");
    };
    let hideTimer: ReturnType<typeof setTimeout> | undefined;
    const onMove = () => {
      chrome?.move();
      controller?.touch();
      setPointer(true);
      clearTimeout(hideTimer);
      hideTimer = setTimeout(() => setPointer(false), 2000);
    };

    (async () => {
      await source.load();
      if (disposed) return;
      const size = source.slideSize;
      setAspect(size.width / size.height);
      setSlideWidth(size.width);
      const saved = mode === "play" ? source.presentation?.recording : null;
      if (mode === "play" && !saved) {
        setError("У презентации нет записи. Esc — выход.");
        return;
      }
      const startSlide = saved?.events[0]?.slide ?? from;
      const index = Math.max(0, source.deck.slides.findIndex((s) => s.id === startSlide));
      const position = startAt(source.deck, index);
      if (!position) {
        setError("Все слайды пропущены — показывать нечего. Esc — выход.");
        return;
      }
      // В режиме «record» записью, обратным отсчётом и сохранением управляет студия записи (PresenterView),
      // а скрытое окно показа крутит слайды, переходы и сборки.
      const end = () => void stopShow();
      // Настройки показа — до первого кадра: кадр скрыт, пока не известно, вписывать ли слайд.
      let exitAfterLastSlide = false;
      const motionBlur = new MotionBlur(frame);
      cleanups.push(() => motionBlur.stop());
      const unwatchPrefs = await watchSlideshowPrefs((p) => {
        exitAfterLastSlide = p.exitAfterLastSlide;
        if (controller) controller.exitAfterLastSlide = p.exitAfterLastSlide;
        motionBlur.enabled = p.motionBlur;
        setScaleSlidesToFit(p.scaleSlidesToFit);
      });
      if (disposed) {
        motionBlur.stop();
        return unwatchPrefs();
      }
      cleanups.push(unwatchPrefs);
      setScaleSlidesToFit((v) => v ?? true);
      controller = new ShowController(source, frame, end);
      controller.onPublish = () => leave.shown();
      controller.exitAfterLastSlide = exitAfterLastSlide;
      controller.onOpenLink = (url) => void invoke("window_open_link", { url }).catch((e) => console.error(e));
      controller.frameProbe = await createFrameProbe();
      cleanups.push(keepShowAwake(document));
      cleanups.push(() => controller?.dispose());
      cleanups.push(source.onChange(() => controller?.refresh()));
      cleanups.push(await source.watch());
      cleanups.push(await onNav(request));
      let shownSlide: string | null = null;
      cleanups.push(
        await onState((st) => {
          setSlideNumber(st.position && !st.ended ? st.position.slide + 1 : null);
          // После выхода редактор встанет на последний показанный слайд, как у Keynote.
          const id = st.position ? controller?.deck.slides[st.position.slide]?.id : undefined;
          if (id && id !== shownSlide) {
            shownSlide = id;
            invoke("show_at_slide", { slide: id }).catch((e) => console.error(e));
          }
        }),
      );
      cleanups.push(
        await onHello(() => {
          controller?.publish();
          // Докладчик открыт посреди показа: текущий слайд — в той версии, что на экране.
          void controller?.frozenSlide().then((f) => f && publishFrozen(f)).catch((e) => console.error(e));
        }),
      );
      controller.start(position);
      // Миниатюры навигатора рисуются заранее, когда начало показа уже сыграно.
      const navTimer = setTimeout(() => !typed && placeNavigator(), NAVIGATOR_PREPARE_MS);
      cleanups.push(() => {
        clearTimeout(navTimer);
        setNav(null);
      });
      if (saved) {
        // Проигрывание: голос ведёт время, показ листается по записи.
        controller.playback = true;
        const voice = saved.audio ? await loadVoice(doc, saved.audio) : null;
        if (disposed) return;
        const startedAt = performance.now();
        // Пока голос звучит — время по нему; голоса нет, он не заиграл или кончился — по часам.
        const elapsed = () => (voice && !voice.paused && !voice.ended ? voice.currentTime * 1000 : performance.now() - startedAt);
        const c = controller;
        const player = new RecordingPlayer(saved, () => c.deck, { get position() { return c.position; }, next: () => c.act("next", true), jump: (to) => c.jump(to) }, elapsed);
        cleanups.push(() => {
          player.stop();
          voice?.pause();
          if (voice) URL.revokeObjectURL(voice.src);
        });
        await voice?.play().catch((e) => console.warn("Голос записи не играет:", e));
        player.start();
      }
      const soundtrack = soundtrackToPlay(source.presentation?.show.soundtrack);
      if (soundtrack) cleanups.push(playSoundtrack(doc, soundtrack));
    })().catch((e) => setError(errorMessage(e)));

    window.addEventListener("keydown", onKey);
    window.addEventListener("mousedown", onClick);
    window.addEventListener("contextmenu", onContext);
    window.addEventListener("mousemove", onMove);
    document.documentElement.addEventListener("mouseleave", onLeave);
    const onEsc = (e: KeyboardEvent) => e.key === "Escape" && !controller && void stopShow();
    window.addEventListener("keydown", onEsc);
    return () => {
      disposed = true;
      clearTimeout(hideTimer);
      window.removeEventListener("keydown", onKey);
      window.removeEventListener("keydown", onEsc);
      window.removeEventListener("mousedown", onClick);
      window.removeEventListener("contextmenu", onContext);
      window.removeEventListener("mousemove", onMove);
      document.documentElement.removeEventListener("mouseleave", onLeave);
      chrome?.dispose();
      cleanups.forEach((c) => c());
    };
  }, [doc, from, windowed, mode]);

  return (
    <div className={`show-root${pointer || pointerOn ? " show-root--pointer" : ""}`} style={{ "--slide-aspect": aspect } as CSSProperties}>
      <div className="show-frame" ref={frameRef} style={slideFrameStyle({ scaleSlidesToFit, windowed, slideWidth })} />
      {error && <div className="show-message" style={{ position: "fixed" }}>{error}</div>}
      {nav && (
        <ShowNavigator
          deck={nav.deck}
          svgOf={nav.svgOf}
          current={nav.current}
          field={buffer}
          open={buffer !== ""}
          onGo={(n) => navActions.current?.go(n)}
          onClose={() => navActions.current?.close()}
        />
      )}
      {numberOn && slideNumber !== null && <div className="show-number">{slideNumber}</div>}
      {help && <ShortcutsHelp onClose={() => setHelp(false)} />}
      {windowed && <WindowStrip visible={strip} onHelp={() => void toggleShortcutsWindow()} />}
    </div>
  );
}

/** Полоска сверху окна «В окне», как у Keynote: за неё окно двигают, двойной щелчок разворачивает. */
function WindowStrip({ visible, onHelp }: { visible: boolean; onHelp: () => void }) {
  // Имя презентации — заголовок окна, его задаёт приложение при открытии показа.
  const [title, setTitle] = useState("");
  useEffect(() => {
    getCurrentWebviewWindow().title().then(setTitle, () => {});
  }, []);
  return (
    <div className={`show-strip${visible ? " show-strip--visible" : ""}`} data-tauri-drag-region>
      <span className="show-strip__title" data-tauri-drag-region>
        {title}
      </span>
      <button
        type="button"
        className="show-strip__button"
        title="Экран докладчика"
        aria-label="Экран докладчика"
        onClick={() => invoke("show_focus_presenter").catch((e) => console.error(e))}
      >
        <svg viewBox="0 0 20 16" width="20" height="16" aria-hidden="true">
          <rect x="1" y="1.5" width="18" height="13" rx="2" fill="none" stroke="currentColor" strokeWidth="1.4" />
          <rect x="3.5" y="4" width="7" height="5" rx="0.8" fill="currentColor" />
          <rect x="12" y="4" width="4.5" height="3.2" rx="0.6" fill="currentColor" opacity="0.7" />
          <path d="M3.5 11.5h13" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" opacity="0.7" />
        </svg>
      </button>
      <button type="button" className="show-strip__button" title="Сочетания клавиш" aria-label="Сочетания клавиш" onClick={onHelp}>
        <svg viewBox="0 0 22 14" width="22" height="14" aria-hidden="true">
          <rect x="0.7" y="0.7" width="20.6" height="12.6" rx="2" fill="none" stroke="currentColor" strokeWidth="1.3" />
          <path d="M4 4.5h1.5M7.5 4.5H9M11 4.5h1.5M14.5 4.5H16M4 7.5h1.5M16.5 7.5H18M7 10.5h8" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
        </svg>
      </button>
    </div>
  );
}

/** Точка слайда под указателем: кадр показа растянут на размер слайда. */
function slidePoint(frame: HTMLElement, e: { clientX: number; clientY: number }, size: { width: number; height: number }) {
  const r = frame.getBoundingClientRect();
  return { x: ((e.clientX - r.left) / r.width) * size.width, y: ((e.clientY - r.top) / r.height) * size.height };
}
