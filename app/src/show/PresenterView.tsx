// Окно докладчика как в Keynote: панель с часами, таймером и сигналом готовности,
// навигатор слайдов слева, текущий и следующий слайд, заметки с размером шрифта и правкой.
import { invoke } from "@tauri-apps/api/core";
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";

import { core } from "../core/api";
import type { TextBody } from "../bindings/TextBody";
import type { TextContent } from "../bindings/TextContent";
import { notesBodyOf, notesTextOf, setNotesCommand } from "../editor/logic/notesPane";
import { effectiveTrimSeconds, mediaSrcUrl } from "../editor/logic/media";
import { bodyToHtml, htmlToBody } from "../editor/logic/textHtml";
import { onFrozen, onPresenter, onState, sayHello, sendNav, type FrozenSlide, type PresenterRequest, type ShowMediaSync, type ShowState } from "./channel";
import { presenterClick } from "./presenterClick";
import { DeckSource } from "./deckSource";
import { FrozenDeck } from "./frozenDeck";
import { isNavAction, showKey } from "./keys";
import { extractSlideMedia, type SlideMediaSpec } from "./media";
import { next as nextMove, startAt, type ShowDeck, type ShowPosition } from "./navigation";
import { autoBoxes, fitBox, loadLayout, nextNotesScale, saveLayout, WINDOW_NOTES_BASE_PX, type PresenterBox, type PresenterBoxKey, type PresenterLayout } from "./presenterLayout";
import { paneCaptions } from "./presenterCaptions";
import { CURSOR_LEFT_ONLY, CURSOR_UP_ONLY } from "./presenterCursors";
import { clampNavWidth, DEFAULT_SLIDE_HEIGHT, dragNavWidth, dragSlideHeight, fitSlideHeight, maxSlideHeight, MIN_SLIDE_HEIGHT, NAV_DEFAULT_WIDTH, NAV_MAX_WIDTH, NAV_MIN_WIDTH, type SlidesRow } from "./presenterSplit";
import { clockText, timerText } from "./presenterTimer";
import { hiddenAfter } from "./schedule";
import { ShortcutsHelp } from "./ShortcutsHelp";
import { listenForwardedKeys, toggleShortcutsWindow } from "./shortcutsWindowLink";
import { RecordingStudioBar, type StudioPhase } from "./RecordingStudioBar";
import { createLayer } from "./stage";
import type { Slide, SlideId } from "../core/types";

export function PresenterView({ doc, recordingStudio = false }: { doc: string; recordingStudio?: boolean }) {
  const source = useMemo(() => new DeckSource(doc, "presenter"), [doc]);
  const [version, setVersion] = useState(0);
  const [fromShow, setFromShow] = useState<FrozenSlide | null>(null);
  const [state, setState] = useState<ShowState | null>(null);
  const [timerStart, setTimerStart] = useState<number | null>(null);
  const [now, setNow] = useState(Date.now());
  const [buffer, setBuffer] = useState("");
  // «В окне» (не репетиция и не студия записи) — облик Keynote 14.5 для окна, со своей памятью раскладки.
  const [inWindow] = useState(() => {
    const q = new URLSearchParams(window.location.search);
    return !recordingStudio && q.get("windowed") === "1" && q.get("rehearse") !== "1";
  });
  // Полноэкранный экран докладчика Keynote 14.5 («Опробовать», «Настроить экран докладчика…», показ во весь экран).
  const full = !recordingStudio && !inWindow;
  const [layout, setLayoutState] = useState<PresenterLayout>(() =>
    recordingStudio ? { ...loadLayout(), notes: false } : loadLayout(inWindow),
  );
  // «Настроить экран докладчика…» открывает экран сразу в правке раскладки (у полноэкранного) или с параметрами.
  const askedCustomize = new URLSearchParams(window.location.search).get("customize") === "1";
  const [options, setOptions] = useState(() => askedCustomize && !full);
  const [customizing, setCustomizing] = useState(() => askedCustomize && full);
  const customizingRef = useRef(customizing);
  customizingRef.current = customizing;
  const [help, setHelp] = useState(false);
  const [studioPhase, setStudioPhase] = useState<StudioPhase>("idle");
  const notesRef = useRef<HTMLDivElement>(null);
  const optionsOpen = useRef(options);
  optionsOpen.current = options;
  const navSearchRef = useRef<HTMLInputElement>(null);
  // Раскладка до «Настройки экрана докладчика»: «Отменить» и Esc возвращают её.
  const beforeCustomize = useRef<PresenterLayout | null>(null);
  const layoutRef = useRef(layout);
  layoutRef.current = layout;

  const setLayout = useCallback((change: Partial<PresenterLayout>) => {
    setLayoutState((l) => {
      const next = { ...l, ...change };
      // В правке раскладки полноэкранного экрана запоминает только «ОК».
      if (!customizingRef.current) saveLayout(next, inWindow);
      return next;
    });
  }, [inWindow]);

  const startCustomize = useCallback(() => {
    beforeCustomize.current = layoutRef.current;
    setOptions(false);
    setCustomizing(true);
  }, []);
  const cancelCustomize = useCallback(() => {
    setLayoutState(beforeCustomize.current ?? loadLayout());
    beforeCustomize.current = null;
    setCustomizing(false);
  }, []);
  const acceptCustomize = useCallback(() => {
    saveLayout(layoutRef.current);
    beforeCustomize.current = null;
    setCustomizing(false);
  }, []);

  const local = useCallback(
    (r: PresenterRequest) => {
      const notes = notesRef.current;
      if (r === "resetTimer") setTimerStart(Date.now());
      else if (r === "navigator") {
        setLayout({ navigator: true });
        setTimeout(() => navSearchRef.current?.focus(), 0);
      } else if (r === "notesUp") notes?.scrollBy({ top: -80, behavior: "smooth" });
      else if (r === "notesDown") notes?.scrollBy({ top: 80, behavior: "smooth" });
      else setLayoutState((l) => {
        const next = { ...l, notesScale: nextNotesScale(l.notesScale, r === "fontUp" ? 1 : -1, inWindow) };
        saveLayout(next, inWindow);
        return next;
      });
    },
    [setLayout, inWindow],
  );

  useEffect(() => {
    const cleanups: Array<() => void> = [];
    let disposed = false;
    (async () => {
      await source.load();
      if (disposed) return;
      setVersion((v) => v + 1);
      cleanups.push(source.onChange(() => setVersion((v) => v + 1)));
      cleanups.push(await source.watch());
      cleanups.push(await onState(setState));
      cleanups.push(await onPresenter(local));
      cleanups.push(await onFrozen(setFromShow));
      await sayHello();
    })().catch((e) => console.error("Докладчик:", e));
    const tick = setInterval(() => setNow(Date.now()), 250);
    return () => {
      disposed = true;
      clearInterval(tick);
      cleanups.forEach((c) => c());
    };
  }, [source, local]);

  const paused = !!state?.paused;
  const slideCount = useRef(Infinity);
  useEffect(() => {
    let typed = "";
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target?.closest("input, textarea, [contenteditable='true']")) return;
      // Во время обратного отсчёта и предпросмотра навигация стрелками/пробелом заблокирована.
      if (recordingStudio && (studioPhase === "countdown" || studioPhase === "preview")) return;
      // Esc при открытых «Параметрах экрана» закрывает только их, как у Keynote: показ идёт дальше.
      // Esc в правке раскладки отменяет её; при открытых «Параметрах экрана» закрывает только их.
      if (e.key === "Escape" && customizingRef.current) {
        e.preventDefault();
        cancelCustomize();
        return;
      }
      if (e.key === "Escape" && optionsOpen.current) {
        e.preventDefault();
        setOptions(false);
        return;
      }
      const navigatorOpen = typed !== "";
      const r = showKey(e, typed, paused, slideCount.current);
      typed = r.buffer;
      setBuffer(typed);
      if (navigatorOpen || typed) e.preventDefault();
      const c = r.command;
      if (!c) return;
      e.preventDefault();
      // «В окне» справка — отдельное окно, как у Keynote 14.5; во весь экран — панель поверх.
      if (c === "help") {
        if (inWindow) void toggleShortcutsWindow();
        else setHelp((v) => !v);
      } else if (c === "hide") invoke("show_hide_app").catch((err) => console.error(err));
      else if (c === "swap") invoke("show_swap_displays").catch((err) => console.error(err));
      else if (c === "resetTimer" || c === "navigator" || c === "notesUp" || c === "notesDown" || c === "fontUp" || c === "fontDown") local(c);
      else if (isNavAction(c) || c === "resume" || c === "pointer" || c === "slideNumber" || typeof c === "object") void sendNav(c);
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [paused, local, recordingStudio, studioPhase, cancelCustomize, inWindow]);

  // Клавиши, нажатые в окне «Сочетания клавиш», действуют на показ, как у Keynote.
  useEffect(() => {
    if (!inWindow) return;
    let disposed = false;
    let un: (() => void) | undefined;
    listenForwardedKeys()
      .then((f) => (disposed ? f() : (un = f)))
      .catch((e) => console.error(e));
    return () => {
      disposed = true;
      un?.();
    };
  }, [inWindow]);

  const { deck, svgOf } = usePresenterDeck(source, state?.slideId ?? null, version, fromShow);
  slideCount.current = deck.slides.length || Infinity;
  // До первого ответа скрытого окна показа (или в покое сразу при открытии студии записи)
  // показываем стартовый и следующий слайды по документу, а не «Конец слайд-шоу».
  const initialPos = useMemo(() => {
    if (!deck.slides.length) return null;
    const fromParam = new URLSearchParams(window.location.search).get("slide");
    const idx = fromParam ? Math.max(0, deck.slides.findIndex((s) => s.id === fromParam)) : 0;
    return startAt(deck, idx);
    // version — признак правки документа
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [deck, version]);
  // Номер у окна показа — по его колоде; здесь слайд ищется по id.
  const shownAt = state?.slideId ? deck.slides.findIndex((s) => s.id === state.slideId) : -1;
  const pos = state?.position ? (shownAt >= 0 ? { slide: shownAt, step: state.position.step } : state.position) : initialPos;
  const upcoming: ShowPosition | null = useMemo(() => {
    if (!pos || state?.ended) return null;
    const m = nextMove(deck, pos);
    return m.kind === "build" || m.kind === "slide" ? m.to : null;
    // version — признак правки документа
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [deck, pos?.slide, pos?.step, state?.ended]);

  const size = source.slideSize;
  const started = timerStart ?? state?.startedAt ?? now;
  const slide = pos ? deck.slides[pos.slide] : undefined;
  const buildsLeft = pos ? Math.max(0, (deck.schedules[pos.slide]?.steps.length ?? 0) - pos.step) : 0;
  const captions = paneCaptions({
    current: pos && !state?.ended ? pos.slide : null,
    upcoming: upcoming && pos ? { slide: upcoming.slide, sameSlide: upcoming.slide === pos.slide } : null,
    total: deck.slides.length,
    buildsLeft,
  });
  const timer = timerText(now, started, { mode: layout.timerMode, durationMs: layout.timerMinutes * 60_000 });
  const ready = !!state && !state.busy && !state.ended;
  const boxes = layout.boxes ?? autoBoxes(layout);
  const boxStyle = (k: PresenterBoxKey): CSSProperties | undefined => (full ? boxCss(boxes[k]) : undefined);
  // Перетаскивание блока или его ручки в «Настройке экрана докладчика»: доли экрана, без запоминания до «ОК».
  // Выбранный блок правки: синяя рамка и ручки только у него, как у Keynote.
  const [picked, setPicked] = useState<PresenterBoxKey>("current");
  // «В окне»: разделитель между слайдами и заметками, как у Keynote; размер живёт до конца показа.
  const [slideHeight, setSlideHeight] = useState(DEFAULT_SLIDE_HEIGHT);
  const [splitHidden, setSplitHidden] = useState(false);
  const [mainWidth, setMainWidth] = useState(0);
  const mainRef = useRef<HTMLElement>(null);
  const slidesRow: SlidesRow = { width: mainWidth, aspect: size.width / size.height, count: layout.current && layout.next ? 2 : 1 };
  const slidesRowRef = useRef(slidesRow);
  slidesRowRef.current = slidesRow;
  useEffect(() => {
    if (!inWindow) return;
    const measure = () => setMainWidth(mainRef.current?.getBoundingClientRect().width ?? 0);
    measure();
    window.addEventListener("resize", measure);
    const ro = typeof ResizeObserver === "function" && mainRef.current ? new ResizeObserver(measure) : null;
    if (ro && mainRef.current) ro.observe(mainRef.current);
    return () => {
      window.removeEventListener("resize", measure);
      ro?.disconnect();
    };
  }, [inWindow]);
  // Окно или навигатор сузили правую часть — слайды сжимаются и сами обратно не растут, как у Keynote.
  useEffect(() => {
    if (inWindow) setSlideHeight((h) => fitSlideHeight(h, slidesRowRef.current));
  }, [inWindow, slidesRow.width, slidesRow.aspect, slidesRow.count]);
  // Протяжка разделителя: курсор на всё окно; кончается отпусканием, потерей фокуса окна или концом показа.
  const stopDragRef = useRef<(() => void) | null>(null);
  useEffect(() => () => stopDragRef.current?.(), []);
  const followDrag = (cursor: string, onMove: (m: MouseEvent, root: HTMLElement) => void, onEnd: () => void) => {
    const root = document.documentElement;
    const stop = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", end);
      window.removeEventListener("blur", end);
      root.style.cursor = "";
      stopDragRef.current = null;
    };
    const end = () => {
      stop();
      onEnd();
    };
    const move = (m: MouseEvent) => (m.buttons === 0 ? end() : onMove(m, root));
    stopDragRef.current?.();
    stopDragRef.current = stop;
    root.style.cursor = cursor;
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", end);
    window.addEventListener("blur", end);
  };
  const dragSplit = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const start = slideHeight;
    const sy = e.clientY;
    let collapsed = false;
    followDrag(
      "row-resize",
      (m, root) => {
        const dy = m.clientY - sy;
        const r = dragSlideHeight(start, dy, slidesRowRef.current);
        collapsed = r.collapsed;
        setSplitHidden(r.collapsed);
        setSlideHeight(r.height);
        // У нижнего предела Keynote показывает курсор «только вверх».
        root.style.cursor = !r.collapsed && start + dy > maxSlideHeight(slidesRowRef.current) ? CURSOR_UP_ONLY : "row-resize";
      },
      () => {
        if (!collapsed) return;
        setSplitHidden(false);
        setLayout({ current: false, next: false });
      },
    );
  };
  const showSlides = (layout.current || layout.next) && !splitHidden;
  // «В окне»: линия навигатора, как у Keynote; ширина запоминается в раскладке окна.
  const [navDrag, setNavDrag] = useState<{ width: number; collapsed: boolean } | null>(null);
  const navWidth = navDrag?.width ?? clampNavWidth(layout.navWidth ?? NAV_DEFAULT_WIDTH);
  const navOpen = layout.navigator && !navDrag?.collapsed;
  const dragNav = (e: React.MouseEvent) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const start = navWidth;
    const sx = e.clientX;
    let last = { width: start, collapsed: false };
    followDrag(
      navWidth >= NAV_MAX_WIDTH ? CURSOR_LEFT_ONLY : "col-resize",
      (m, root) => {
        const dx = m.clientX - sx;
        last = dragNavWidth(start, dx);
        setNavDrag(last);
        // У правого предела Keynote показывает курсор «только влево».
        root.style.cursor = !last.collapsed && start + dx >= NAV_MAX_WIDTH ? CURSOR_LEFT_ONLY : "col-resize";
      },
      () => {
        setNavDrag(null);
        setLayout(last.collapsed ? { navigator: false } : { navWidth: last.width });
      },
    );
  };
  const drag = (key: PresenterBoxKey, corner: Corner | null) => (e: React.MouseEvent) => {
    if (!customizing || e.button !== 0) return;
    e.preventDefault();
    e.stopPropagation();
    setPicked(key);
    const start = { ...boxes };
    const sx = e.clientX;
    const sy = e.clientY;
    const move = (m: MouseEvent) => {
      // Esc посреди перетаскивания отменил правку — дальше рамки не двигаем и не запоминаем.
      if (!customizingRef.current) return up();
      const dx = (m.clientX - sx) / Math.max(1, window.innerWidth);
      const dy = (m.clientY - sy) / Math.max(1, window.innerHeight);
      setLayout({ boxes: { ...start, [key]: moveBox(start[key], corner, dx, dy) } });
    };
    const up = () => {
      window.removeEventListener("mousemove", move);
      window.removeEventListener("mouseup", up);
    };
    window.addEventListener("mousemove", move);
    window.addEventListener("mouseup", up);
  };
  // Рамка правки: штриховка вокруг блока с подписью сверху и полосой снизу, ручки по углам и сторонам.
  const handles = (key: PresenterBoxKey) =>
    customizing && (
      <>
        <span className={`presenter__frame presenter__frame--${key}${picked === key ? " presenter__frame--picked" : ""}`} aria-hidden="true">
          {picked === key && CORNERS.map((c) => <span key={c} className={`presenter__handle presenter__handle--${c}`} onMouseDown={drag(key, c)} />)}
        </span>
        {key !== "notes" && (
          <span className="presenter__sources">
            <svg viewBox="0 0 18 12" aria-hidden="true">
              <rect x="0.75" y="1.75" width="11" height="8.5" rx="1.5" fill="none" stroke="currentColor" strokeWidth="1.4" />
              <path d="M12.5 5 17 2.5v7L12.5 7z" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinejoin="round" />
            </svg>
            0 источников
          </span>
        )}
      </>
    );

  return (
    <div
      className={`presenter${recordingStudio ? " presenter--studio" : ""}${full ? " presenter--full" : ""}${customizing ? " presenter--customizing" : ""}${inWindow ? " presenter--window" : ""}${inWindow && navOpen ? " presenter--window-nav" : ""}`}
      style={{ "--slide-aspect": size.width / size.height, "--notes-scale": layout.notesScale, ...(inWindow ? { "--pw-nav-w": `${navWidth}px` } : null) } as CSSProperties}
    >
      {inWindow && navOpen && (
        <div
          className="presenter__nav-split"
          role="separator"
          aria-orientation="vertical"
          aria-label="Ширина навигатора"
          aria-valuenow={navWidth}
          aria-valuemin={NAV_MIN_WIDTH}
          aria-valuemax={NAV_MAX_WIDTH}
          style={{ cursor: navWidth >= NAV_MAX_WIDTH ? CURSOR_LEFT_ONLY : "col-resize" }}
          onMouseDown={dragNav}
        />
      )}
      {recordingStudio && (
        <div
          className={`presenter-studio__ready-bar${ready ? " presenter-studio__ready-bar--go" : ""}`}
          aria-label={ready ? "Можно продолжать" : "Идёт анимация"}
        />
      )}
      {full && layout.ready && (
        <div className={`presenter__ready-bar${ready ? " presenter__ready-bar--go" : ""}${layout.navigator ? " presenter__ready-bar--nav" : ""}`} aria-label={ready ? "Можно продолжать" : "Идёт анимация"} />
      )}
      <header className="presenter__toolbar" data-tauri-drag-region>
        {full && layout.navigator ? null : recordingStudio || full ? (
          <button
            type="button"
            className={`presenter-studio__nav-pill${layout.navigator ? " presenter-studio__nav-pill--on" : ""}`}
            onClick={() => setLayout({ navigator: !layout.navigator })}
          >
            {layout.navigator ? "Скрыть навигатор" : "Показать навигатор"}
          </button>
        ) : (
          <button
            type="button"
            className={`presenter__tool${layout.navigator ? " presenter__tool--on" : ""}`}
            title={layout.navigator ? "Скрыть навигатор слайдов" : "Показать навигатор слайдов"}
            aria-label={layout.navigator ? "Скрыть навигатор слайдов" : "Показать навигатор слайдов"}
            onClick={() => setLayout({ navigator: !layout.navigator })}
          >
            <svg viewBox="0 0 20 16" width="20" height="16" aria-hidden="true">
              <rect x="0.75" y="0.75" width="18.5" height="14.5" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.4" />
              <path d="M7 1v14" stroke="currentColor" strokeWidth="1.4" />
              <path d="M2.8 4.5h2.4M2.8 7h2.4M2.8 9.5h2.4" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
            </svg>
          </button>
        )}
        <div className={`presenter__status${full && layout.clock && layout.timer ? " presenter__status--both" : ""}`} data-tauri-drag-region>
          {inWindow && <span className={`presenter__dot${ready ? " presenter__dot--go" : ""}`} aria-label={ready ? "Можно продолжать" : "Идёт анимация"} />}
          {layout.clock && <span className="presenter__clock">{clockText(new Date(now), recordingStudio || full)}</span>}
          {!recordingStudio && layout.timer && (
            <button
              type="button"
              className={`presenter__timer${timer.overtime ? " presenter__timer--over" : ""}`}
              title="Истекшее время. Нажмите клавишу R для сброса."
              onClick={() => setTimerStart(Date.now())}
            >
              {timer.text}
            </button>
          )}
          {!recordingStudio && !full && layout.ready && <span className={`presenter__ready${ready ? " presenter__ready--go" : ""}`} aria-label={ready ? "Можно продолжать" : "Идёт анимация"} />}
        </div>
        {full ? (
          <div className="presenter__tools-right">
            <button type="button" className="presenter__glyph" title="Сочетания клавиш" aria-label="Справка по клавишам" onClick={() => setHelp((v) => !v)}>
              <svg viewBox="0 0 28 28" aria-hidden="true">
                <circle cx="14" cy="14" r="13.5" fill="currentColor" />
                <path d="M10.2 10.6a3.9 3.9 0 0 1 7.6 1.1c0 2.6-3.6 3-3.6 5.4" fill="none" stroke="#121212" strokeWidth="2.4" strokeLinecap="round" />
                <circle cx="14.2" cy="21" r="1.6" fill="#121212" />
              </svg>
            </button>
            <button
              type="button"
              className={`presenter__glyph presenter__glyph--layout${options ? " presenter__glyph--on" : ""}`}
              title="Настроить экран докладчика"
              aria-label="Настроить экран докладчика"
              onClick={() => !customizing && setOptions((v) => !v)}
            >
              <svg viewBox="0 0 37 29" aria-hidden="true">
                <rect x="0" y="0" width="17" height="12.5" rx="1.6" fill="currentColor" />
                <rect x="20" y="0" width="17" height="12.5" rx="1.6" fill="currentColor" />
                <rect x="0" y="15.5" width="37" height="13.5" rx="1.6" fill="currentColor" />
              </svg>
            </button>
            <button type="button" className="presenter__glyph" title="Завершить слайд-шоу" aria-label="Завершить слайд-шоу" onClick={() => void sendNav("end")}>
              <svg viewBox="0 0 30 30" aria-hidden="true">
                <path d="M3 3l24 24M27 3L3 27" stroke="currentColor" strokeWidth="5" strokeLinecap="round" />
              </svg>
            </button>
          </div>
        ) : (
        <div className="presenter__tools-right">
          <button type="button" className={`presenter__tool${options ? " presenter__tool--on" : ""}`} title="Параметры экрана" aria-label="Параметры экрана" onClick={() => setOptions((v) => !v)}>
            <svg viewBox="0 0 20 16" width="20" height="16" aria-hidden="true">
              <rect x="0.75" y="0.75" width="18.5" height="14.5" rx="2.5" fill="none" stroke="currentColor" strokeWidth="1.4" />
              <rect x="3" y="3.2" width="8" height="5.2" rx="0.8" fill="currentColor" />
              <rect x="12.5" y="3.2" width="4.5" height="3" rx="0.6" fill="currentColor" opacity="0.7" />
              <path d="M3 11.6h14" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" opacity="0.7" />
            </svg>
          </button>
          {recordingStudio && (
            <button
              type="button"
              className="presenter__tool"
              title="Закрыть режим записи (Esc)"
              aria-label="Закрыть режим записи"
              onClick={() => window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))}
            >
              <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
                <path d="M3.5 3.5l9 9M12.5 3.5l-9 9" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
              </svg>
            </button>
          )}
        </div>
        )}
        {options && <ScreenOptions layout={layout} inWindow={inWindow} full={full} onChange={setLayout} onClose={() => setOptions(false)} onCustomize={startCustomize} />}
      </header>

      <div className="presenter__body">
        {(inWindow ? navOpen : layout.navigator) && (
          <SlideNavigator source={source} deck={deck} svgOf={svgOf} version={version} current={pos?.slide ?? -1} searchRef={navSearchRef} inWindow={inWindow} full={full} onClose={() => setLayout({ navigator: false })} />
        )}
        <main className="presenter__main" ref={mainRef}>
          {showSlides && (
            <div
              className="presenter__slides"
              style={inWindow ? ({ "--pw-slide-h": `${slideHeight}px` } as CSSProperties) : undefined}
              onMouseDown={(e) => {
                if (customizing) return;
                if (recordingStudio && (studioPhase === "countdown" || studioPhase === "preview")) return;
                const c = presenterClick(e, e.target as Element);
                if (c) void sendNav(c);
              }}
              onContextMenu={(e) => {
                if (recordingStudio && (studioPhase === "countdown" || studioPhase === "preview")) return;
                if (presenterClick({ button: 2, ctrlKey: false }, e.target as Element)) e.preventDefault();
              }}
            >
              {layout.current && (
                <figure
                  className={`presenter__pane presenter__pane--current${recordingStudio && studioPhase === "recording" ? " presenter__pane--recording" : ""}`}
                  style={boxStyle("current")}
                  onMouseDown={drag("current", null)}
                >
                  <figcaption>
                    {captions.current}
                    {recordingStudio && studioPhase === "recording" && <span className="rec-studio__live-pill">ЗАПИСЬ</span>}
                  </figcaption>
                  <div className="presenter__slot">
                    {state?.ended ? <div className="presenter__end">Конец слайд-шоу</div> : <StaticSlide source={source} deck={deck} svgOf={svgOf} position={pos} liveMedia={layout.motion ? state?.media : undefined} mediaSlide={state?.position?.slide} paused={paused} />}
                    {state?.paused && <div className={`presenter__paused presenter__paused--${state.paused}`}>Пауза — любая клавиша продолжит</div>}
                  </div>
                  {handles("current")}
                </figure>
              )}
              {layout.next && (
                <figure className="presenter__pane presenter__pane--next" style={boxStyle("next")} onMouseDown={drag("next", null)}>
                  <figcaption>{captions.next}</figcaption>
                  <div className="presenter__slot">
                    {upcoming ? <StaticSlide source={source} deck={deck} svgOf={svgOf} position={upcoming} version={version} /> : <div className="presenter__end">{inWindow ? null : "Конец слайд-шоу"}</div>}
                  </div>
                  {handles("next")}
                </figure>
              )}
            </div>
          )}
          {inWindow && showSlides && (
            <div
              className="presenter__split"
              role="separator"
              aria-orientation="horizontal"
              aria-label="Размер слайдов"
              aria-valuenow={slideHeight}
              aria-valuemin={MIN_SLIDE_HEIGHT}
              aria-valuemax={maxSlideHeight(slidesRow)}
              onMouseDown={dragSplit}
            />
          )}
          {layout.notes && full && (
            <div className="presenter__notes-box" style={boxStyle("notes")} onMouseDown={drag("notes", null)}>
              <Notes doc={doc} slideId={slide?.id ?? null} slideNumber={pos && !state?.ended ? pos.slide + 1 : null} inWindow={false} full body={notesBodyOf(slide)} layout={layout} onLayout={setLayout} notesRef={notesRef} />
              {handles("notes")}
            </div>
          )}
          {layout.notes && !full && <Notes doc={doc} slideId={slide?.id ?? null} slideNumber={pos && !state?.ended ? pos.slide + 1 : null} inWindow={inWindow} body={notesBodyOf(slide)} layout={layout} onLayout={setLayout} notesRef={notesRef} />}
        </main>
      </div>
      {recordingStudio && (
        <RecordingStudioBar
          doc={doc}
          deck={deck}
          state={state && pos ? { ...state, position: pos } : state}
          recording={source.presentation?.recording ?? null}
          onPhaseChange={setStudioPhase}
          onExit={() => void sendNav("end")}
        />
      )}
      {customizing && <CustomizePanel layout={layout} onChange={setLayout} onAuto={() => setLayout({ boxes: null })} onCancel={cancelCustomize} onOk={acceptCustomize} />}
      {buffer && <div className="presenter__jump">Слайд № {buffer}</div>}
      {help && <ShortcutsHelp onClose={() => setHelp(false)} />}
    </div>
  );
}

/** Ручка рамки блока: угол или середина стороны, как у Keynote. */
type Corner = "nw" | "n" | "ne" | "e" | "se" | "s" | "sw" | "w";
const CORNERS: Corner[] = ["nw", "n", "ne", "e", "se", "s", "sw", "w"];
const pct = (v: number) => `${(v * 100).toFixed(3)}%`;
const boxCss = (b: PresenterBox): CSSProperties => ({ left: pct(b.x), top: pct(b.y), width: pct(b.w), height: pct(b.h) });

/** Блок после сдвига (`corner` null) или после растяжения за угол на dx, dy долей экрана. */
function moveBox(b: PresenterBox, corner: Corner | null, dx: number, dy: number): PresenterBox {
  if (!corner) return fitBox({ ...b, x: b.x + dx, y: b.y + dy });
  const west = corner.includes("w");
  const north = corner.includes("n");
  const east = corner.includes("e");
  const south = corner.includes("s");
  const w = Math.max(0.08, b.w + (west ? -dx : east ? dx : 0));
  const h = Math.max(0.08, b.h + (north ? -dy : south ? dy : 0));
  return fitBox({ x: west ? b.x + b.w - w : b.x, y: north ? b.y + b.h - h : b.y, w, h });
}

/** «Прошло» / «Осталось» и длительность ЧЧ:ММ у флажка «Таймер», как у Keynote 14.5. */
function TimerModes({ layout, onChange }: { layout: PresenterLayout; onChange: (c: Partial<PresenterLayout>) => void }) {
  const hh = Math.floor(layout.timerMinutes / 60);
  const mm = layout.timerMinutes % 60;
  return (
    <div className="presenter-timer-modes">
      <label>
        <input type="radio" name="presenter-timer-mode" disabled={!layout.timer} checked={layout.timerMode === "elapsed"} onChange={() => onChange({ timerMode: "elapsed" })} />
        Прошло
      </label>
      <span className="presenter-timer-modes__remaining">
        <label>
          <input type="radio" name="presenter-timer-mode" disabled={!layout.timer} checked={layout.timerMode === "remaining"} onChange={() => onChange({ timerMode: "remaining" })} />
          Осталось
        </label>
        <input
          className="presenter-timer-modes__duration"
          aria-label="Длительность"
          disabled={!layout.timer || layout.timerMode !== "remaining"}
          defaultValue={`${String(hh).padStart(2, "0")}:${String(mm).padStart(2, "0")}`}
          onBlur={(e) => {
            const m = /^(\d{1,3}):(\d{1,2})$/.exec(e.target.value.trim());
            const minutes = m ? Number(m[1]) * 60 + Number(m[2]) : Number(e.target.value);
            if (minutes >= 0) onChange({ timerMinutes: Math.min(999, Math.round(minutes)) });
          }}
        />
      </span>
    </div>
  );
}

/** «Настройка экрана докладчика» Keynote 14.5: что видно, «Автоматический макет», «Отменить», «ОК». */
function CustomizePanel({
  layout,
  onChange,
  onAuto,
  onCancel,
  onOk,
}: {
  layout: PresenterLayout;
  onChange: (c: Partial<PresenterLayout>) => void;
  onAuto: () => void;
  onCancel: () => void;
  onOk: () => void;
}) {
  const check = (key: "current" | "next" | "notes" | "videoFeed" | "ready" | "clock" | "timer" | "motion", label: string) => (
    <label className="presenter-customize__row">
      <input type="checkbox" checked={layout[key]} onChange={(e) => onChange({ [key]: e.target.checked })} />
      {label}
    </label>
  );
  return (
    <div className="presenter-customize" role="dialog" aria-label="Настройка экрана докладчика" onMouseDown={(e) => e.stopPropagation()}>
      <div className="presenter-customize__title">Настройка экрана докладчика</div>
      <div className="presenter-customize__text">Для настройки Вашего макета переместите объекты и измените их размер.</div>
      <div className="presenter-customize__columns">
        <div className="presenter-customize__column">
          {check("current", "Текущий слайд")}
          {check("next", "Следующий слайд")}
          {check("notes", "Заметки докладчика")}
          {check("videoFeed", "Всегда показывать видеотрансляцию")}
        </div>
        <div className="presenter-customize__column">
          {check("ready", "Сигнал готовности продолжить")}
          {check("clock", "Часы")}
          <div className="presenter-customize__timer">
            {check("timer", "Таймер")}
            <TimerModes layout={layout} onChange={onChange} />
          </div>
        </div>
      </div>
      <hr className="presenter-customize__separator" />
      {check("motion", "Показать анимации и видео")}
      <div className="presenter-customize__hint">Может повлиять на качество воспроизведения.</div>
      <div className="presenter-customize__buttons">
        <button type="button" disabled={layout.boxes === null} onClick={onAuto}>
          Автоматический макет
        </button>
        <span className="presenter-customize__spacer" />
        <button type="button" onClick={onCancel}>
          Отменить
        </button>
        <button type="button" className="presenter-customize__ok" onClick={onOk}>
          ОК
        </button>
      </div>
    </div>
  );
}

/** «Параметры экрана»: что показывать в окне докладчика. */
function ScreenOptions({
  layout,
  inWindow,
  full,
  onChange,
  onClose,
  onCustomize,
}: {
  layout: PresenterLayout;
  inWindow: boolean;
  full: boolean;
  onChange: (c: Partial<PresenterLayout>) => void;
  onClose: () => void;
  onCustomize: () => void;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const onDown = (e: MouseEvent) => {
      if (!ref.current?.contains(e.target as Node) && !(e.target as Element).closest?.("[aria-label='Параметры экрана'], [aria-label='Настроить экран докладчика']")) onClose();
    };
    window.addEventListener("mousedown", onDown);
    return () => window.removeEventListener("mousedown", onDown);
  }, [onClose]);
  const check = (key: "current" | "next" | "notes" | "clock" | "timer" | "ready" | "motion" | "videoFeed", label: string) => (
    <label className="presenter-options__row">
      <input type="checkbox" checked={layout[key]} onChange={(e) => onChange({ [key]: e.target.checked })} />
      {label}
    </label>
  );
  if (full) {
    // Полноэкранный Keynote 14.5 (замер 05.12): список под значком раскладки, флажки действуют сразу.
    return (
      <div className="presenter-options presenter-options--full" ref={ref} role="dialog" aria-label="Параметры экрана" onMouseDown={(e) => e.stopPropagation()}>
        {check("current", "Текущий слайд")}
        {check("next", "Следующий слайд")}
        {check("notes", "Заметки докладчика")}
        {check("ready", "Сигнал при готовности продолжить")}
        {check("clock", "Часы")}
        <div className="presenter-options__timer-row">
          {check("timer", "Таймер")}
          <TimerModes layout={layout} onChange={onChange} />
        </div>
        {check("videoFeed", "Всегда показывать видеотрансляцию")}
        <hr className="presenter-options__separator" />
        {check("motion", "Показать анимации и видео")}
        <div className="presenter-options__hint">Может повлиять на качество воспроизведения.</div>
        <hr className="presenter-options__separator" />
        <button type="button" className="presenter-options__customize" onClick={onCustomize}>
          Настройка экрана докладчика
        </button>
      </div>
    );
  }
  if (inWindow) {
    // Keynote 14.5 «В окне»: заголовок, два слайда, черта и «Показать анимации и видео» с подсказкой.
    return (
      <div className="presenter-options" ref={ref} role="dialog" aria-label="Параметры экрана">
        <div className="presenter-options__title">Параметры экрана</div>
        {check("current", "Текущий слайд")}
        {check("next", "Следующий слайд")}
        <hr className="presenter-options__separator" />
        {check("motion", "Показать анимации и видео")}
        <div className="presenter-options__hint">Может повлиять на качество воспроизведения.</div>
      </div>
    );
  }
  return (
    <div className="presenter-options" ref={ref} role="dialog" aria-label="Параметры экрана">
      {check("current", "Текущий слайд")}
      {check("next", "Следующий слайд")}
      {check("notes", "Заметки докладчика")}
      {check("clock", "Часы")}
      {check("timer", "Таймер")}
      {layout.timer && (
        <div className="presenter-options__timer">
          <label>
            <input type="radio" name="timer-mode" checked={layout.timerMode === "elapsed"} onChange={() => onChange({ timerMode: "elapsed" })} />
            Прошло
          </label>
          <label>
            <input type="radio" name="timer-mode" checked={layout.timerMode === "remaining"} onChange={() => onChange({ timerMode: "remaining" })} />
            Осталось
          </label>
          {layout.timerMode === "remaining" && (
            <label className="presenter-options__minutes">
              <input
                type="number"
                min={1}
                max={999}
                value={layout.timerMinutes}
                onChange={(e) => {
                  const v = Number(e.target.value);
                  if (v > 0) onChange({ timerMinutes: Math.min(999, Math.round(v)) });
                }}
              />
              мин
            </label>
          )}
        </div>
      )}
      {check("ready", "Сигнал готовности продолжить")}
    </div>
  );
}

/** Навигатор слайдов: «Перейти к слайду» и миниатюры; щелчок или Return — перейти. */
function SlideNavigator({
  source,
  deck,
  svgOf,
  version,
  current,
  searchRef,
  inWindow,
  full = false,
  onClose,
}: {
  source: DeckSource;
  deck: ShowDeck;
  svgOf: (id: SlideId) => Promise<string>;
  version: number;
  current: number;
  searchRef: React.RefObject<HTMLInputElement | null>;
  inWindow: boolean;
  /** Полноэкранный экран Keynote 14.5: навигатор поверх слайдов, слева стрелка «Скрыть». */
  full?: boolean;
  onClose: () => void;
}) {
  const [query, setQuery] = useState("");
  const slides = deck.slides;
  const target = query ? Number(query) - 1 : -1;
  const go = (n: number) => void sendNav({ goTo: n });
  const jump = () => {
    if (!query) return;
    go(Number(query));
    setQuery("");
    searchRef.current?.blur();
  };
  const listRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    listRef.current?.querySelector(".presenter-nav__item--target, .presenter-nav__item--current")?.scrollIntoView({ block: "nearest" });
  }, [current, target]);
  return (
    <aside className="presenter-nav" aria-label="Навигатор слайдов">
      <div className="presenter-nav__jump">
        {full && (
          <button type="button" className="presenter-nav__hide" title="Скрыть навигатор" aria-label="Скрыть навигатор" onClick={onClose}>
            <svg viewBox="0 0 12 22" aria-hidden="true">
              <path d="M10 2L2 11l8 9" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
          </button>
        )}
      <input
        ref={searchRef}
        className="presenter-nav__search"
        placeholder={inWindow ? "Перейти к слайду" : "№ слайда"} aria-label="Перейти к слайду"
        inputMode="numeric"
        value={query}
        onChange={(e) => setQuery(e.target.value.replace(/\D/g, "").slice(0, 4))}
        onKeyDown={(e) => {
          if (e.key === "Enter") jump();
          else if (e.key === "Escape") {
            setQuery("");
            e.currentTarget.blur();
            onClose();
          }
          e.stopPropagation();
        }}
      />
        {!inWindow && (
          <button type="button" className="presenter-nav__go" disabled={!query} onClick={jump}>
            Переход
          </button>
        )}
      </div>
      <div className="presenter-nav__list" ref={listRef}>
        {slides.map((s, i) => (
            <button
              type="button"
              key={s.id}
              className={`presenter-nav__item${i === current ? " presenter-nav__item--current" : ""}${i === target ? " presenter-nav__item--target" : ""}${s.skipped ? " presenter-nav__item--skipped" : ""}`}
              onClick={() => {
                // По id: пока просьба идёт в окно показа, номера могут сдвинуться от правок.
                const to = startAt(deck, i);
                if (to) void sendNav({ jump: to, slideId: deck.slides[to.slide].id });
              }}
              title={`Слайд ${i + 1}`}
            >
              <span className="presenter-nav__number">{i + 1}</span>
              <span className="presenter-nav__thumb">
                <StaticSlide source={source} deck={deck} svgOf={svgOf} position={{ slide: i, step: deck.schedules[i]?.steps.length ?? 0 }} version={version} actionsAtStart />
              </span>
            </button>
        ))}
      </div>
    </aside>
  );
}

/** Заметки докладчика: размер шрифта, инверсия цветов и правка во время показа. */
/** Базовый кегль заметок в окне докладчика и кегль заметок по умолчанию у Keynote: свой кегль куска растёт вместе с A+/A−. */
const PRESENTER_NOTES_PX = 28;
/** «В окне» у Keynote 14.5 заметки мельче: кегль по умолчанию на экране докладчика в окне (замер 05.12). */
const WINDOW_NOTES_PX = WINDOW_NOTES_BASE_PX;
const NOTES_DEFAULT_PT = 22;
const asContent = (body: TextBody): TextContent => ({ body, charStyle: {}, paragraphStyle: {} }) as unknown as TextContent;

function Notes({
  doc,
  slideId,
  slideNumber,
  inWindow,
  full = false,
  body,
  layout,
  onLayout,
  notesRef,
}: {
  doc: string;
  slideId: string | null;
  slideNumber: number | null;
  inWindow: boolean;
  /** Полноэкранный докладчик: у Keynote заметки светлые, «Инвертировать цвета» делает их тёмными. */
  full?: boolean;
  body: TextBody;
  layout: PresenterLayout;
  onLayout: (c: Partial<PresenterLayout>) => void;
  notesRef: React.RefObject<HTMLDivElement | null>;
}) {
  const [editing, setEditing] = useState(false);
  const field = useRef<HTMLDivElement>(null);
  const scale = ((inWindow ? WINDOW_NOTES_PX : PRESENTER_NOTES_PX) * layout.notesScale) / NOTES_DEFAULT_PT;
  const html = bodyToHtml(asContent(body), scale);
  const text = notesTextOf(body);
  useEffect(() => setEditing(false), [slideId]);
  useEffect(() => {
    if (editing && field.current) {
      field.current.innerHTML = html;
      field.current.focus();
    }
    // Разметку ставим один раз при входе в правку: дальше поле живёт само.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [editing]);
  const finish = () => {
    setEditing(false);
    if (!slideId || !field.current) return;
    // Оформление (жирный, курсив, кегль) остаётся: пишем куски, а не только текст.
    const next = htmlToBody(field.current, scale, asContent(body));
    if (bodyToHtml(asContent(next), scale) !== html) core.execute(doc, setNotesCommand(slideId, next)).catch((e) => console.error("Заметки:", e));
  };
  const font = (d: 1 | -1) => onLayout({ notesScale: nextNotesScale(layout.notesScale, d, inWindow) });
  const editor = (
    <div
      ref={field}
      className="presenter-notes__text presenter-notes__edit"
      contentEditable
      suppressContentEditableWarning
      role="textbox"
      aria-multiline
      onKeyDown={(e) => {
        if (e.key === "Escape") {
          e.preventDefault();
          finish();
        } else if (e.metaKey && !e.shiftKey && !e.altKey && ["b", "i", "u"].includes(e.key.toLowerCase())) {
          e.preventDefault();
          const k = e.key.toLowerCase();
          document.execCommand("styleWithCSS", false, "true");
          document.execCommand(k === "b" ? "bold" : k === "i" ? "italic" : "underline");
        }
      }}
    />
  );
  if (inWindow) return (
    <section className="presenter-notes" aria-label="Заметки докладчика">
      <div className="presenter-notes__bar">
        <div className="presenter-notes__sizes" role="group">
          <button type="button" title="Уменьшить размер шрифта" aria-label="Уменьшить размер шрифта" onClick={() => font(-1)}>
            <span className="presenter-notes__a presenter-notes__a--small">A</span>
          </button>
          <button type="button" title="Увеличить размер шрифта" aria-label="Увеличить размер шрифта" onClick={() => font(1)}>
            <span className="presenter-notes__a presenter-notes__a--big">A</span>
          </button>
        </div>
        <span className="presenter-notes__title">{slideNumber ? `Заметки: слайд ${slideNumber}` : "Заметки"}</span>
        <button type="button" className={`presenter-notes__edit-button${editing ? " presenter-notes__on" : ""}`} disabled={!slideId} onClick={() => (editing ? finish() : setEditing(true))}>
          {editing ? "Готово" : "Правка"}
        </button>
      </div>
      {editing ? editor : <div ref={notesRef} className="presenter-notes__text" dangerouslySetInnerHTML={{ __html: text.trim() ? html : "" }} />}
    </section>
  );
  return (
    <section
      className={`presenter-notes${full ? (layout.notesInverted ? "" : " presenter-notes--light") : layout.notesInverted ? " presenter-notes--inverted" : ""}`}
      aria-label="Заметки докладчика"
    >
      <div className="presenter-notes__bar">
        {full && <span className="presenter-notes__heading">{!layout.current && slideNumber ? `Заметки докладчика: слайд ${slideNumber}` : "Заметки докладчика"}</span>}
        <button type="button" title="Уменьшить шрифт заметок." aria-label="Уменьшить шрифт заметок." onClick={() => font(-1)}>
          <span style={{ fontSize: 11 }}>A</span>
        </button>
        <button type="button" title="Увеличить шрифт заметок." aria-label="Увеличить шрифт заметок." onClick={() => font(1)}>
          <span style={{ fontSize: 16 }}>A</span>
        </button>
        <button type="button" className={layout.notesInverted ? "presenter-notes__on" : ""} title="Инвертировать цвета текста и фона." onClick={() => onLayout({ notesInverted: !layout.notesInverted })}>
          Инвертировать цвета
        </button>
        <span className="presenter-notes__spacer" />
        <button type="button" className={editing ? "presenter-notes__on" : ""} disabled={!slideId} onClick={() => (editing ? finish() : setEditing(true))}>
          {editing ? "Готово" : "Правка"}
        </button>
      </div>
      {editing ? (
        editor
      ) : text.trim() ? (
        <div ref={notesRef} className="presenter-notes__text" dangerouslySetInnerHTML={{ __html: html }} />
      ) : (
        <div ref={notesRef} className="presenter-notes__text presenter-notes__text--empty">
          Заметок к этому слайду нет
        </div>
      )}
    </section>
  );
}

/**
 * Колода докладчика, пока документ правят во время эфира: текущий слайд (по id от окна показа)
 * заморожен вместе с картинкой, как на экране у зрителей; остальные — свежие.
 */
/**
 * Колода докладчика: текущий слайд заморожен, как в окне показа. `fromShow` — копия текущего слайда
 * от окна показа: докладчик, открытый посреди показа, берёт её, а не уже поправленный документ.
 */
function usePresenterDeck(source: DeckSource, slideId: SlideId | null, version: number, fromShow: FrozenSlide | null) {
  const frozen = useRef<{ deck: FrozenDeck; live: ShowDeck; svg: { id: SlideId; svg: Promise<string> } | null; applied: FrozenSlide | null } | null>(null);
  const deck = useMemo(() => {
    const f = (frozen.current ??= { deck: new FrozenDeck(source.deck), live: source.deck, svg: null, applied: null });
    if (f.live !== source.deck) {
      f.deck.update(source.deck);
      f.live = source.deck;
    }
    if (slideId && slideId !== f.deck.current && f.deck.enterId(slideId) !== null) f.svg = { id: slideId, svg: source.svgOf(slideId) };
    // Копия годится только для слайда, на котором стоят сейчас; опоздавшая к уходу с него — выбрасывается,
    // иначе при возврате встала бы старая версия вместо новой заморозки.
    // Слайда может не быть в документе (его удалили, пока он на экране) — тогда копия и ставит его.
    if (fromShow && fromShow !== f.applied && slideId) {
      if (fromShow.slide.id === slideId) {
        f.deck.freeze(fromShow.slide, fromShow.before);
        f.svg = { id: fromShow.slide.id, svg: Promise.resolve(fromShow.svg) };
      }
      f.applied = fromShow;
    }
    return f.deck.deck;
    // version — признак правки документа: source.deck к этому времени уже новый
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [source, slideId, version, fromShow]);
  const svgOf = useCallback((id: SlideId) => {
    const f = frozen.current?.svg;
    return f?.id === id ? f.svg : source.svgOf(id);
  }, [source]);
  return { deck, svgOf };
}

/** `actionsAtStart` — объекты на исходных местах, как миниатюры в Keynote: действия не применяются. */
function StaticSlide({
  source,
  deck,
  svgOf,
  position,
  version = 0,
  actionsAtStart = false,
  liveMedia,
  mediaSlide,
  paused = false,
}: {
  source: DeckSource;
  deck: ShowDeck;
  svgOf: (id: SlideId) => Promise<string>;
  position: ShowPosition | null;
  /** Признак правки документа; текущий слайд его не берёт — он заморожен. */
  version?: number;
  actionsAtStart?: boolean;
  liveMedia?: ShowMediaSync[];
  /** Номер слайда у окна показа: по нему приходят видео. */
  mediaSlide?: number;
  paused?: boolean;
}) {
  const ref = useRef<HTMLDivElement>(null);
  const slide = position ? deck.slides[position.slide] : undefined;
  const schedule = position ? deck.schedules[position.slide] : undefined;
  useEffect(() => {
    const box = ref.current;
    if (!box || !position || !slide || !schedule) return;
    let cancelled = false;
    void svgOf(slide.id).then((svg) => {
      if (cancelled) return;
      const layer = createLayer(svg, schedule, hiddenAfter(schedule, position.step), actionsAtStart ? 0 : position.step);
      // Слайд на всю коробку: её высота по сторонам слайда дробная, иначе по краю чёрная полоса фона.
      layer.querySelector("svg")?.setAttribute("preserveAspectRatio", "none");
      box.replaceChildren(layer);
    });
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [svgOf, slide?.id, schedule, position?.step, version, actionsAtStart]);
  return (
    <div className="presenter__slide">
      <div ref={ref} className="presenter__slide-svg" />
      {liveMedia && liveMedia.length > 0 && position && (
        <PresenterMediaLayer source={source} slideIndex={mediaSlide ?? position.slide} slide={slide} media={liveMedia} paused={paused} />
      )}
    </div>
  );
}

/** Живое зеркало видео на текущем слайде окна докладчика (всегда без звука, чтобы не было эха). */
export function PresenterMediaLayer({
  source,
  slideIndex,
  slide: shown,
  media,
  paused,
}: {
  source: DeckSource;
  slideIndex: number;
  /** Слайд на экране (замороженный); по умолчанию — из документа по номеру. */
  slide?: Slide;
  media: ShowMediaSync[];
  paused: boolean;
}) {
  const slide = shown ?? source.deck.slides[slideIndex];
  const specs = useMemo(() => (slide ? extractSlideMedia(slide) : []), [slide]);
  const syncByObject = useMemo(() => {
    const map = new Map<string, ShowMediaSync>();
    for (const m of media) {
      if (m.slide === slideIndex && m.kind === "video" && (m.playing || m.hasPlayed)) {
        map.set(m.objectId, m);
      }
    }
    return map;
  }, [media, slideIndex]);

  const activeVideos = specs.filter((s) => s.kind === "video" && syncByObject.has(s.objectId));
  if (activeVideos.length === 0) return null;
  const size = source.slideSize;

  return (
    <div className="show-media-layer">
      {activeVideos.map((spec) => (
        <PresenterVideoItem
          key={`${slideIndex}:${spec.objectId}`}
          doc={source.doc}
          spec={spec}
          sync={syncByObject.get(spec.objectId)!}
          slideSize={size}
          paused={paused}
        />
      ))}
    </div>
  );
}

function PresenterVideoItem({
  doc,
  spec,
  sync,
  slideSize,
  paused,
}: {
  doc: string;
  spec: SlideMediaSpec;
  sync: ShowMediaSync;
  slideSize: { width: number; height: number };
  paused: boolean;
}) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const src = mediaSrcUrl(doc, spec.media);

  useEffect(() => {
    const el = videoRef.current;
    if (!el) return;
    el.muted = true;
    el.volume = 0;
    const { startS, endS } = effectiveTrimSeconds(spec.durationMs, sync.trimStartMs, sync.trimEndMs);
    const elapsed = sync.playing && !paused ? Math.max(0, (Date.now() - sync.updatedAt) / 1000) : 0;
    let target = sync.currentTimeS + sync.direction * elapsed;
    if (endS !== null) target = Math.min(endS, target);
    target = Math.max(startS, target);
    if (!Number.isFinite(el.currentTime) || Math.abs(el.currentTime - target) > 0.35) {
      try {
        el.currentTime = target;
      } catch {
        // Ожидаем loadedmetadata.
      }
    }
    if (sync.playing && !paused && sync.direction === 1) {
      void el.play().catch(() => {});
    } else {
      el.pause();
    }
  }, [spec.durationMs, sync, paused]);

  useEffect(() => {
    if (!sync.playing || paused || sync.direction !== -1) return;
    let raf = 0;
    let last = performance.now();
    const { startS } = effectiveTrimSeconds(spec.durationMs, sync.trimStartMs, sync.trimEndMs);
    const tick = (now: number) => {
      const el = videoRef.current;
      const dt = Math.max(0, (now - last) / 1000);
      last = now;
      if (el) el.currentTime = Math.max(startS, el.currentTime - dt);
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [spec.durationMs, sync.playing, sync.direction, sync.trimStartMs, sync.trimEndMs, paused]);

  const flips = `${spec.flipHorizontal ? "scaleX(-1) " : ""}${spec.flipVertical ? "scaleY(-1)" : ""}`.trim();
  const boxStyle: CSSProperties = {
    left: `${(spec.frame.x / slideSize.width) * 100}%`,
    top: `${(spec.frame.y / slideSize.height) * 100}%`,
    width: `${(spec.frame.width / slideSize.width) * 100}%`,
    height: `${(spec.frame.height / slideSize.height) * 100}%`,
    transform: spec.frame.rotation ? `rotate(${spec.frame.rotation}deg)` : undefined,
    opacity: spec.opacity < 1 ? spec.opacity : undefined,
  };

  return (
    <div className="show-media-box" data-object-id={spec.objectId} style={boxStyle}>
      <video
        ref={videoRef}
        className="show-media-video"
        style={flips ? { transform: flips } : undefined}
        src={src}
        muted
        playsInline
        onLoadedMetadata={(e) => {
          const el = e.currentTarget;
          el.muted = true;
          el.volume = 0;
          const { startS } = effectiveTrimSeconds(spec.durationMs, sync.trimStartMs, sync.trimEndMs);
          try {
            el.currentTime = Math.max(startS, sync.currentTimeS);
          } catch {
            // ignore
          }
          if (sync.playing && !paused && sync.direction === 1) void el.play().catch(() => {});
        }}
      />
    </div>
  );
}
