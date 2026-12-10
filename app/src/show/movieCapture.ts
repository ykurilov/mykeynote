// Окно съёмки фильма (?view=movie&doc=…): невидимое окно показа, где сборки и действия
// играют так же, как в показе, но по часам фильма. Программа просит кадр в момент t
// (`window.__mkMovie.seek`) и снимает окно. Переходы между слайдами фильм рисует сам.
import { DeckSource } from "./deckSource";
import type { BuildStage } from "../bindings/BuildStage";
import { MotionBlur } from "./motionBlur";
import { pdfBuildStages } from "./pdfStages";
import { Animator, createLayer } from "./stage";
import { hiddenAfter, type SlideSchedule } from "./schedule";
import { installVirtualClock, type VirtualClock } from "./virtualClock";
import "./show.css";

export interface MovieStep {
  auto: boolean;
  durationMs: number;
}

export interface MovieStepStart {
  step: number;
  atMs: number;
}

/** Что программа вызывает в окне съёмки. */
export interface MovieCapturePage {
  /** Шаги сборок слайда так, как их играет показ. */
  steps(slideId: string): MovieStep[];
  /** Поставить слайд, сыграно `stepsDone` шагов; шаги `starts` начнутся в свои моменты. */
  begin(slideId: string, stepsDone: number, starts: MovieStepStart[]): Promise<void>;
  /** Довести слайд до момента `localMs` от его начала. */
  seek(localMs: number): Promise<void>;
  /** Стадии сборок для картинок и PDF — тот же расчёт, что у окна экспорта. */
  stages(): Record<string, BuildStage[]>;
}

declare global {
  interface Window {
    __mkMovie?: MovieCapturePage;
    /** Окно съёмки готово или не смогло открыть документ. */
    __mkMovieReady?: Promise<string | null>;
  }
}

export function startMovieCapture(): void {
  const clock = installVirtualClock();
  const params = new URLSearchParams(window.location.search);
  const doc = params.get("doc") ?? "";
  const root = document.createElement("div");
  // Фильм с прозрачным фоном: ни окно, ни слайд не закрашивают фон — снимок несёт прозрачность.
  const transparent = params.get("transparent") === "1";
  root.className = transparent ? "show-root movie-capture movie-capture--transparent" : "show-root movie-capture";
  const frame = document.createElement("div");
  frame.className = "show-frame";
  frame.style.width = "100vw";
  root.append(frame);
  document.getElementById("root")?.replaceWith(root);
  const source = new DeckSource(doc, "movie", transparent);
  const blur = new MotionBlur(frame);
  blur.enabled = params.get("motionBlur") === "1";
  window.__mkMovieReady = source.load().then(
    () => {
      const { width, height } = source.slideSize;
      frame.style.setProperty("--slide-aspect", String(width / height));
      window.__mkMovie = createCapturePage(source, frame, clock);
      return null;
    },
    (e: unknown) => String(e instanceof Error ? e.message : e),
  );
}

export function createCapturePage(source: DeckSource, frame: HTMLElement, clock: VirtualClock): MovieCapturePage {
  const animator = new Animator();
  let layer: HTMLDivElement | null = null;
  let base = clock.now();
  let timers: number[] = [];

  const slideAt = (slideId: string) => {
    const index = source.deck.slides.findIndex((s) => s.id === slideId);
    if (index < 0) throw new Error(`слайд ${slideId} не найден`);
    return { index, slide: source.deck.slides[index], schedule: source.deck.schedules[index] as SlideSchedule };
  };

  return {
    steps(slideId) {
      return slideAt(slideId).schedule.steps.map((s) => ({ auto: s.auto, durationMs: Math.max(0, Math.ceil(s.durationMs)) }));
    },
    async begin(slideId, stepsDone, starts) {
      const { slide, schedule } = slideAt(slideId);
      for (const t of timers) clearTimeout(t);
      timers = [];
      animator.finishAll();
      for (const a of layer?.getAnimations({ subtree: true }) ?? []) a.cancel();
      layer?.remove();
      const svg = await source.svgOf(slide.id);
      layer = createLayer(svg, schedule, hiddenAfter(schedule, stepsDone), stepsDone);
      frame.append(layer);
      // Картинки слайда — до первого кадра: снимок не ждёт их сам.
      await Promise.all([...layer.querySelectorAll<SVGImageElement>("image")].map((img) => (img as { decode?: () => Promise<void> }).decode?.().catch(() => undefined)));
      const own = layer;
      base = clock.now();
      for (const { step, atMs } of starts) {
        const s = schedule.steps[step];
        if (!s) continue;
        timers.push(
          window.setTimeout(() => {
            void animator.playStep(own, s, source.slideSize);
            void animator.playActions(own, schedule, step);
          }, atMs),
        );
      }
      await clock.advanceTo(base);
    },
    async seek(localMs) {
      await clock.advanceTo(base + Math.max(0, localMs));
    },
    stages() {
      return pdfBuildStages(source.deck.slides);
    },
  };
}
