// @vitest-environment happy-dom
// Эфир, пока агент правит ту же презентацию: показ держится за слайд, а не за номер,
// текущий слайд заморожен до ухода с него, удалённый текущий остаётся на экране до перехода.
import { afterEach, beforeEach, describe, expect, test, vi } from "vitest";

import type { Slide, SlideId, SlideObject } from "../core/types";
import { publishState } from "./channel";
import { ShowController } from "./controller";
import type { DeckSource } from "./deckSource";
import { makeDeck } from "./navigation";
import { RecordingPlayer } from "./recordingSession";
import { build, shapeObject, slide } from "./testSlides";

vi.mock("./channel", () => ({ publishState: vi.fn(async () => {}) }));

const settle = () => vi.advanceTimersByTimeAsync(0);

/** Источник документа, который правит «агент»: SVG помечен версией слайда. */
function liveSource(slides: Slide[]) {
  const edits = new Map<SlideId, number>();
  const source = {
    doc: "doc1",
    deck: makeDeck(slides),
    slideSize: { width: 1920, height: 1080 },
    svgOf: vi.fn(async (id: SlideId) => `<svg data-slide="${id}" data-edit="${edits.get(id) ?? 0}"/>`),
    svg: vi.fn(async (i: number) => `<svg data-slide="${source.deck.slides[i]?.id}" data-edit="${edits.get(source.deck.slides[i]?.id) ?? 0}"/>`),
    prefetch: () => {},
  };
  const agent = (next: Slide[], edited: SlideId[] = []) => {
    for (const id of edited) edits.set(id, (edits.get(id) ?? 0) + 1);
    source.deck = makeDeck(next);
  };
  return { source: source as unknown as DeckSource, agent };
}

/** Что сейчас видно в окне показа: id слайда и версия его картинки. */
function onScreen(frame: HTMLElement) {
  const layers = frame.querySelectorAll(".show-layer svg");
  const svg = layers[layers.length - 1];
  return svg ? `${svg.getAttribute("data-slide")}@${svg.getAttribute("data-edit")}` : null;
}

const idAt = (c: ShowController) => (c.position ? c.deck.slides[c.position.slide].id : null);

async function showOn(slides: Slide[], at: number) {
  const { source, agent } = liveSource(slides);
  const frame = document.createElement("div");
  const controller = new ShowController(source, frame, vi.fn());
  controller.start({ slide: at, step: 0 });
  await settle();
  const edit = async (next: Slide[], edited: SlideId[] = []) => {
    agent(next, edited);
    controller.refresh();
    await settle();
  };
  return { controller, frame, edit };
}

const go = async (c: ShowController, action: Parameters<ShowController["act"]>[0]) => {
  c.act(action);
  await vi.advanceTimersByTimeAsync(5000);
};

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

describe("показ держится за слайд, а не за номер", () => {
  test("вставка слайда до текущего не листает показ и не трогает экран", async () => {
    const { controller, frame, edit } = await showOn([slide("a"), slide("b"), slide("c")], 1);
    const layer = frame.querySelector(".show-layer");
    await edit([slide("new"), slide("a"), slide("b"), slide("c")]);
    expect(idAt(controller)).toBe("b");
    expect(controller.position).toEqual({ slide: 2, step: 0 });
    expect(frame.querySelector(".show-layer")).toBe(layer);
    await go(controller, "next");
    expect(idAt(controller)).toBe("c");
  });

  test("удаление и перестановка других слайдов ничего не листают", async () => {
    const { controller, frame, edit } = await showOn([slide("a"), slide("b"), slide("c"), slide("d")], 2);
    await edit([slide("b"), slide("c"), slide("d")]);
    expect(idAt(controller)).toBe("c");
    await edit([slide("d"), slide("c"), slide("b")]);
    expect(idAt(controller)).toBe("c");
    expect(onScreen(frame)).toBe("c@0");
    await go(controller, "next");
    expect(idAt(controller)).toBe("b");
    await go(controller, "prev");
    await go(controller, "prev");
    expect(idAt(controller)).toBe("d");
  });

  test("Z (назад по истории) и ссылка на слайд находят слайд после вставок", async () => {
    const { controller, edit } = await showOn([slide("a"), slide("b"), slide("c")], 0);
    await go(controller, "next");
    await edit([slide("x"), slide("y"), slide("a"), slide("b"), slide("c")]);
    await go(controller, "back");
    expect(idAt(controller)).toBe("a");
  });
});

describe("текущий слайд заморожен до ухода с него", () => {
  const withBuild = (id: string) => slide(id, { objects: [shapeObject("o")], builds: [build("o")] });

  test("правка текущего слайда не видна, пока он на экране", async () => {
    const { controller, frame, edit } = await showOn([slide("a"), slide("b"), slide("c")], 1);
    const layer = frame.querySelector(".show-layer");
    await edit([slide("a"), withBuild("b"), slide("c")], ["b"]);
    expect(frame.querySelector(".show-layer")).toBe(layer);
    expect(onScreen(frame)).toBe("b@0");
    // Расписание шагов прежнее: у слайда не было сборок — щелчок ведёт на следующий слайд.
    await go(controller, "next");
    expect(idAt(controller)).toBe("c");
    // Вернулся — правка видна.
    await go(controller, "prev");
    expect(idAt(controller)).toBe("b");
    expect(onScreen(frame)).toBe("b@1");
    expect(controller.position?.step).toBe(1);
  });

  test("шаг назад внутри слайда показывает замороженную картинку, а не правку", async () => {
    const { controller, frame, edit } = await showOn([slide("a"), withBuild("b"), slide("c")], 1);
    await go(controller, "next");
    expect(controller.position).toEqual({ slide: 1, step: 1 });
    await edit([slide("a"), slide("b"), slide("c")], ["b"]);
    await go(controller, "prev");
    expect(controller.position).toEqual({ slide: 1, step: 0 });
    expect(onScreen(frame)).toBe("b@0");
  });
});

describe("удалённый текущий слайд остаётся до перехода", () => {
  test("«вперёд» ведёт на слайд, что шёл за ним, «назад» — на тот, что шёл перед ним", async () => {
    for (const action of ["next", "prev"] as const) {
      const { controller, frame, edit } = await showOn([slide("a"), slide("b"), slide("c")], 1);
      await edit([slide("a"), slide("c")]);
      expect(idAt(controller)).toBe("b");
      expect(onScreen(frame)).toBe("b@0");
      await go(controller, action);
      expect(idAt(controller)).toBe(action === "next" ? "c" : "a");
      // Ушли — удалённого слайда больше нет в показе.
      expect(controller.deck.slides.map((s) => s.id)).toEqual(["a", "c"]);
    }
  });

  test("пропущенные соседи минуются, как обычно", async () => {
    const skipped = (id: string) => slide(id, { skipped: true });
    const { controller, edit } = await showOn([slide("a"), skipped("s1"), slide("b"), skipped("s2"), slide("c")], 2);
    await edit([slide("a"), skipped("s1"), skipped("s2"), slide("c")]);
    await go(controller, "next");
    expect(idAt(controller)).toBe("c");
    const again = await showOn([slide("a"), skipped("s1"), slide("b"), skipped("s2"), slide("c")], 2);
    await again.edit([slide("a"), skipped("s1"), skipped("s2"), slide("c")]);
    await go(again.controller, "prev");
    expect(idAt(again.controller)).toBe("a");
  });

  test("соседей тоже удалили — «вперёд» ведёт на ближайший уцелевший после него", async () => {
    const { controller, edit } = await showOn([slide("a"), slide("b"), slide("c"), slide("d")], 1);
    await edit([slide("a"), slide("c"), slide("d")]);
    await edit([slide("a"), slide("d")]);
    await go(controller, "next");
    expect(idAt(controller)).toBe("d");
  });

  test("удалили все слайды, кроме текущего на экране — он остаётся, «вперёд» ведёт к концу показа", async () => {
    const { controller, frame, edit } = await showOn([slide("a")], 0);
    await edit([]);
    expect(onScreen(frame)).toBe("a@0");
    await go(controller, "next");
    expect(controller.ended).toBe(true);
  });
});

describe("рядом с показом", () => {
  test("перезапуск по простою ведёт на первый слайд с учётом вставок", async () => {
    const { source, agent } = liveSource([slide("a"), slide("b")]);
    source.deck.settings = { ...source.deck.settings, restartAfterIdleS: 5 };
    const controller = new ShowController(source, document.createElement("div"), vi.fn());
    controller.start({ slide: 1, step: 0 });
    controller.touch();
    await settle();
    agent([slide("new"), slide("a"), slide("b")]);
    source.deck.settings = { ...source.deck.settings, restartAfterIdleS: 5 };
    controller.refresh();
    await vi.advanceTimersByTimeAsync(6000);
    expect(idAt(controller)).toBe("new");
  });

  test("проигрывание записи листает по id слайдов после вставки", async () => {
    const { controller, edit } = await showOn([slide("a"), slide("b"), slide("c")], 0);
    controller.playback = true;
    let now = 0;
    const recording = { durationMs: 3000, events: [{ atMs: 0, slide: "a", step: 0 }, { atMs: 1000, slide: "b", step: 0 }, { atMs: 2000, slide: "c", step: 0 }] };
    const c = controller;
    const player = new RecordingPlayer(recording, () => c.deck, { get position() { return c.position; }, next: () => c.act("next", true), jump: (to) => c.jump(to) }, () => now);
    player.start();
    await edit([slide("x"), slide("a"), slide("b"), slide("c")]);
    now = 1000;
    await vi.advanceTimersByTimeAsync(1000);
    expect(idAt(controller)).toBe("b");
    now = 2000;
    await vi.advanceTimersByTimeAsync(1000);
    expect(idAt(controller)).toBe("c");
    player.stop();
  });

  test("прыжок от докладчика по id слайда попадает на него, даже если номера уже сдвинулись", async () => {
    const { controller, edit } = await showOn([slide("a"), slide("b"), slide("c")], 0);
    await edit([slide("x"), slide("a"), slide("b"), slide("c")]);
    controller.jump({ slide: 2, step: 0 }, "c");
    await settle();
    expect(idAt(controller)).toBe("c");
  });

  test("сквозное аудио и видео докладчика держатся за слайд, когда номера сдвинулись", async () => {
    vi.spyOn(HTMLMediaElement.prototype, "play").mockResolvedValue(undefined);
    const pause = vi.spyOn(HTMLMediaElement.prototype, "pause").mockImplementation(() => {});
    const music: SlideObject = { ...shapeObject("music"), content: { type: "audio", media: "m-music", volume: 1, playAcrossSlides: true, repeat: "none", trimStartMs: 0, description: "" } } as SlideObject;
    const a = slide("a", { objects: [music], builds: [build("music", { effect: { type: "startMovie" }, durationMs: 0, trigger: { type: "afterPrevious", delayMs: 0 } })] });
    const { controller, edit } = await showOn([slide("p"), a, slide("b")], 1);
    await vi.advanceTimersByTimeAsync(100);
    await edit([slide("x"), slide("y"), a, slide("b")]);
    const sent = vi.mocked(publishState).mock.calls.at(-1)![0];
    expect(sent.media?.map((m) => m.slide)).toEqual([controller.position!.slide]);
    await edit([a, slide("b")]);
    pause.mockClear();
    await go(controller, "next");
    expect(idAt(controller)).toBe("b");
    expect(pause).not.toHaveBeenCalled();
  });

  test("окно показа отдаёт докладчику текущий слайд таким, каким заморозило его", async () => {
    const { controller, edit } = await showOn([slide("a"), slide("b")], 1);
    await edit([slide("a"), slide("b", { objects: [shapeObject("o")] })], ["b"]);
    const frozen = await controller.frozenSlide();
    expect(frozen?.slide.id).toBe("b");
    expect(frozen?.slide.objects).toHaveLength(0);
    expect(frozen?.svg).toContain('data-edit="0"');
    expect(frozen?.before).toEqual(["a"]);
  });
});
