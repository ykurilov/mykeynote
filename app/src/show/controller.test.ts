// @vitest-environment happy-dom
// Конец показа: щелчок, пробел, стрелка вправо, Page Down, пульт докладчика,
// агент и самовоспроизведение не закрывают показ — во время эфира у зрителей
// ничего не должно пропасть. Закрывает только явный выход (Esc, «Завершить»).
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { ShowSettings } from "../bindings/ShowSettings";
import type { SlideObject } from "../core/types";
import { publishState, type ShowState } from "./channel";
import { ShowController } from "./controller";
import type { DeckSource } from "./deckSource";
import { isNavAction, showKey } from "./keys";
import { DEFAULT_SHOW_SETTINGS, makeDeck } from "./navigation";
import { slide } from "./testSlides";

vi.mock("./channel", () => ({ publishState: vi.fn(async () => {}) }));

const settle = () => vi.advanceTimersByTimeAsync(0);

/** Показ из трёх слайдов, начатый с последнего. */
async function showAtLastSlide(settings: ShowSettings = DEFAULT_SHOW_SETTINGS) {
  const deck = makeDeck([slide("a"), slide("b"), slide("c")], settings);
  const source = { deck, slideSize: { width: 1920, height: 1080 }, svg: async () => "<svg/>", svgOf: async () => "<svg/>", prefetch: () => {} } as unknown as DeckSource;
  const onEnd = vi.fn();
  const controller = new ShowController(source, document.createElement("div"), onEnd);
  controller.start({ slide: 2, step: 0 });
  await settle();
  return { controller, onEnd };
}

/** Нажать клавишу так же, как окно показа и докладчика. */
function press(controller: ShowController, key: string) {
  const { command } = showKey({ key }, "", false);
  if (command && isNavAction(command)) controller.act(command);
}

beforeEach(() => {
  vi.useFakeTimers();
});
afterEach(() => {
  vi.useRealTimers();
});

describe("конец показа не закрывает окно", () => {
  test("щелчок на последнем слайде показывает конец, а повторные щелчки окно не закрывают", async () => {
    const { controller, onEnd } = await showAtLastSlide();
    for (let i = 0; i < 4; i++) {
      controller.act("next");
      await settle();
    }
    expect(controller.ended).toBe(true);
    expect(onEnd).not.toHaveBeenCalled();
  });

  test.each([
    ["пробел", " "],
    ["стрелка вправо", "ArrowRight"],
    ["Page Down", "PageDown"],
    ["Enter", "Enter"],
    ["N", "n"],
    ["стрелка вниз", "ArrowDown"],
    ["]", "]"],
  ])("%s в конце показа не закрывает окно", async (_name, key) => {
    const { controller, onEnd } = await showAtLastSlide();
    for (let i = 0; i < 4; i++) {
      press(controller, key);
      await settle();
    }
    expect(onEnd).not.toHaveBeenCalled();
  });

  test("следующий слайд и шаг без анимации (кнопки докладчика и агент) окно не закрывают", async () => {
    const { controller, onEnd } = await showAtLastSlide();
    for (const action of ["nextSlide", "skipNext", "next", "nextSlide", "skipNext"] as const) {
      controller.act(action);
      await settle();
    }
    expect(onEnd).not.toHaveBeenCalled();
  });

  test("после конца показа «назад» возвращает на последний слайд", async () => {
    const { controller, onEnd } = await showAtLastSlide();
    controller.act("next");
    controller.act("next");
    controller.act("prev");
    await settle();
    expect(controller.ended).toBe(false);
    expect(controller.position).toEqual({ slide: 2, step: 0 });
    expect(onEnd).not.toHaveBeenCalled();
  });

  test("самовоспроизведение без повтора останавливается на последнем слайде", async () => {
    const settings: ShowSettings = { ...DEFAULT_SHOW_SETTINGS, kind: { type: "selfPlaying", buildDelayMs: 500, transitionDelayMs: 500 } as ShowSettings["kind"] };
    const { controller, onEnd } = await showAtLastSlide(settings);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(controller.position).toEqual({ slide: 2, step: 0 });
    expect(onEnd).not.toHaveBeenCalled();
  });

  test("самовоспроизведение с первого слайда доходит до последнего и не закрывает окно", async () => {
    const settings: ShowSettings = { ...DEFAULT_SHOW_SETTINGS, kind: { type: "selfPlaying", buildDelayMs: 500, transitionDelayMs: 500 } as ShowSettings["kind"] };
    const deck = makeDeck([slide("a"), slide("b"), slide("c")], settings);
    const source = { deck, slideSize: { width: 1920, height: 1080 }, svg: async () => "<svg/>", svgOf: async () => "<svg/>", prefetch: () => {} } as unknown as DeckSource;
    const onEnd = vi.fn();
    const controller = new ShowController(source, document.createElement("div"), onEnd);
    controller.start({ slide: 0, step: 0 });
    await vi.advanceTimersByTimeAsync(60_000);
    expect(controller.position?.slide).toBe(2);
    expect(onEnd).not.toHaveBeenCalled();
  });

  test("Esc, Q и точка закрывают показ явно, в конце тоже", async () => {
    for (const key of ["Escape", "q", "."]) {
      const atLast = await showAtLastSlide();
      press(atLast.controller, key);
      await settle();
      expect(atLast.onEnd).toHaveBeenCalledTimes(1);

      const atEnd = await showAtLastSlide();
      atEnd.controller.act("next");
      await settle();
      press(atEnd.controller, key);
      await settle();
      expect(atEnd.onEnd).toHaveBeenCalledTimes(1);
    }
  });

  test("пульт докладчика: лишние «вперёд» на конце окна не закрывают, Esc закрывает один раз", async () => {
    // Окна показа и докладчика закрывает только «end» (stopShow); все ходы пульта идут тем же путём.
    const { controller, onEnd } = await showAtLastSlide();
    for (const key of ["ArrowRight", " ", "PageDown", "Enter", "ArrowRight", "n", "]"]) {
      press(controller, key);
      await settle();
    }
    expect(controller.ended).toBe(true);
    expect(onEnd).not.toHaveBeenCalled();
    press(controller, "Escape");
    await settle();
    expect(onEnd).toHaveBeenCalledTimes(1);
  });

  test("пауза на конце показа снимается ходом вперёд, окно остаётся", async () => {
    const { controller, onEnd } = await showAtLastSlide();
    controller.act("next");
    await settle();
    controller.pause("black");
    expect(controller.paused).toBe("black");
    controller.act("next");
    await settle();
    expect(controller.paused).toBeNull();
    expect(controller.ended).toBe(true);
    expect(onEnd).not.toHaveBeenCalled();
  });
});

describe("видео и звук в окне показа и синхронизация с докладчиком", () => {
  const mkVideo = (id: string, overrides: Partial<Extract<SlideObject["content"], { type: "video" }>> = {}): SlideObject => ({
    id,
    frame: { x: 100, y: 100, width: 640, height: 360, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "video",
      media: "vid1",
      posterTimeMs: 0,
      volume: 0.75,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      description: "",
      ...overrides,
    },
  });

  const lastPublished = (): ShowState | undefined => {
    const calls = vi.mocked(publishState).mock.calls;
    return calls[calls.length - 1]?.[0];
  };

  test("видео по щелчку скрыто до щелчка, запускается по щелчку и ставится на паузу по B/W/F", async () => {
    vi.mocked(publishState).mockClear();
    const s1 = slide("s1", { objects: [mkVideo("v1")] });
    const deck = makeDeck([s1]);
    const frame = document.createElement("div");
    const source = { doc: "doc1", deck, slideSize: { width: 1920, height: 1080 }, svg: async () => "<svg/>", svgOf: async () => "<svg/>", prefetch: () => {} } as unknown as DeckSource;
    const controller = new ShowController(source, frame, vi.fn());
    controller.start({ slide: 0, step: 0 });
    await settle();

    const box = frame.querySelector<HTMLDivElement>(".show-media-box[data-object-id='v1']");
    expect(box).not.toBeNull();
    expect(box!.style.display).toBe("none");
    expect(lastPublished()?.media).toEqual([]);

    controller.act("next");
    await settle();
    expect(box!.style.display).toBe("");
    expect(lastPublished()?.media?.[0]).toMatchObject({ slide: 0, objectId: "v1", kind: "video", playing: true });

    controller.pause("black");
    expect(lastPublished()?.media?.[0]).toMatchObject({ objectId: "v1", playing: false });

    controller.resume();
    expect(lastPublished()?.media?.[0]).toMatchObject({ objectId: "v1", playing: true });

    controller.dispose();
  });

  test("видео со сборкой startMovie («После перехода») запускается сразу при входе на слайд и останавливается на следующем слайде", async () => {
    vi.mocked(publishState).mockClear();
    const s1 = slide("s1", {
      objects: [mkVideo("v1")],
      builds: [{ id: "b1", object: "v1", phase: "in", effect: { type: "startMovie" }, trigger: { type: "afterPrevious", delayMs: 0 }, durationMs: 0, delivery: "allAtOnce" }],
    });
    const s2 = slide("s2");
    const deck = makeDeck([s1, s2]);
    const frame = document.createElement("div");
    const source = { doc: "doc1", deck, slideSize: { width: 1920, height: 1080 }, svg: async () => "<svg/>", svgOf: async () => "<svg/>", prefetch: () => {} } as unknown as DeckSource;
    const controller = new ShowController(source, frame, vi.fn());
    controller.start({ slide: 0, step: 0 });
    await settle();

    expect(lastPublished()?.media?.[0]).toMatchObject({ slide: 0, objectId: "v1", playing: true });

    controller.act("next");
    await settle();
    expect(controller.position).toEqual({ slide: 1, step: 0 });
    expect(lastPublished()?.media).toEqual([]);

    controller.dispose();
  });
});

describe("«Завершить презентацию после последнего слайда» (настройки › Слайд‑шоу)", () => {
  test("включено: первый щелчок после последнего слайда — чёрный экран конца, следующий закрывает показ, как у Keynote", async () => {
    const { controller, onEnd } = await showAtLastSlide();
    controller.exitAfterLastSlide = true;
    controller.act("next");
    await settle();
    expect(controller.ended).toBe(true);
    expect(onEnd).not.toHaveBeenCalled();
    press(controller, " ");
    await settle();
    expect(onEnd).toHaveBeenCalledTimes(1);
  });

  test.each(["nextSlide", "skipNext"] as const)("включено: %s на чёрном экране конца тоже закрывает показ", async (action) => {
    const { controller, onEnd } = await showAtLastSlide();
    controller.exitAfterLastSlide = true;
    controller.act("next");
    controller.act(action);
    await settle();
    expect(onEnd).toHaveBeenCalledTimes(1);
  });

  test("включено: «назад» с чёрного экрана по-прежнему возвращает на последний слайд", async () => {
    const { controller, onEnd } = await showAtLastSlide();
    controller.exitAfterLastSlide = true;
    controller.act("next");
    controller.act("prev");
    await settle();
    expect(controller.ended).toBe(false);
    expect(onEnd).not.toHaveBeenCalled();
  });
});

describe("пауза B и W проявляется и уходит плавно, как у Keynote 14.5", () => {
  async function showWithFrame() {
    const deck = makeDeck([slide("a"), slide("b")], DEFAULT_SHOW_SETTINGS);
    const source = { deck, slideSize: { width: 1920, height: 1080 }, svg: async () => "<svg/>", svgOf: async () => "<svg/>", prefetch: () => {} } as unknown as DeckSource;
    const frame = document.createElement("div");
    const controller = new ShowController(source, frame, vi.fn());
    controller.start({ slide: 0, step: 0 });
    await settle();
    return { controller, covers: () => [...frame.querySelectorAll<HTMLElement>(".show-pause")] };
  }

  test("чёрный экран наплывает за 130 мс, а не появляется одним кадром (запись Keynote: 4 кадра)", async () => {
    const { controller, covers } = await showWithFrame();
    controller.pause("black");
    expect(covers()).toHaveLength(1);
    expect(covers()[0].style.animation).toBe("show-pause-in 130ms linear");
  });

  test("после B слайд проявляется за 170 мс, покрышка уходит после растворения", async () => {
    const { controller, covers } = await showWithFrame();
    controller.pause("black");
    controller.resume();
    expect(controller.paused).toBeNull();
    expect(covers()).toHaveLength(1);
    expect(covers()[0].style.animation).toBe("show-pause-out 170ms ease-in-out forwards");
    await vi.advanceTimersByTimeAsync(169);
    expect(covers()).toHaveLength(1);
    await vi.advanceTimersByTimeAsync(2);
    expect(covers()).toHaveLength(0);
  });

  test("B снова, пока экран светлеет: остаётся одна покрышка, и она наплывает", async () => {
    const { controller, covers } = await showWithFrame();
    controller.pause("black");
    controller.resume();
    controller.pause("black");
    expect(covers()).toHaveLength(1);
    expect(covers()[0].style.animation).toBe("show-pause-in 130ms linear");
    await vi.advanceTimersByTimeAsync(500);
    expect(covers()).toHaveLength(1);
  });
});
