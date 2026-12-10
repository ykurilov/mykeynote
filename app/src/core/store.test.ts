import { beforeEach, describe, expect, it, vi } from "vitest";

const api = vi.hoisted(() => ({
  listDocuments: vi.fn(),
  presentation: vi.fn(),
  summary: vi.fn(),
  renderSlideSvg: vi.fn(),
  execute: vi.fn(),
  executePaste: vi.fn(),
  undo: vi.fn(),
  redo: vi.fn(),
}));
vi.mock("./api", () => ({ core: api }));

import { useDocument } from "./store";

const flush = () => new Promise((r) => setTimeout(r, 0));

function deferred<T>() {
  let resolve!: (v: T) => void;
  const promise = new Promise<T>((r) => (resolve = r));
  return { promise, resolve };
}

const slides = (...ids: string[]) => ({ id: "p", slides: ids.map((id) => ({ id })) });
const changed = (...ids: string[]) => ({ documentChanged: false, changedSlides: ids });

beforeEach(() => {
  vi.clearAllMocks();
  api.presentation.mockImplementation(async () => slides("s1", "s2"));
  api.summary.mockImplementation(async (doc: string) => ({ id: doc }));
  useDocument.setState({ doc: "a", presentation: null, summary: null, currentSlide: null, svgs: {} });
});

describe("окно показывает только свой документ", () => {
  it("документ, открытый агентом, не перехватывает окно (у него будет своё)", async () => {
    useDocument.getState().handleEvent({ type: "documentOpened", doc: "b", origin: "agent" } as never);
    await flush();
    expect(useDocument.getState().doc).toBe("a");
  });

  it("закрытие чужого документа окно не трогает", async () => {
    useDocument.setState({ svgs: { s1: "x" } });
    useDocument.getState().handleEvent({ type: "documentClosed", doc: "b" } as never);
    await flush();
    expect(useDocument.getState().doc).toBe("a");
    expect(useDocument.getState().svgs).toEqual({ s1: "x" });
  });
});

describe("в svgs попадает только самая свежая картинка слайда", () => {
  it("опоздавший старый ответ не затирает свежую картинку", async () => {
    const old = deferred<string>();
    const fresh = deferred<string>();
    api.renderSlideSvg.mockReturnValueOnce(old.promise).mockReturnValueOnce(fresh.promise);

    const { handleEvent } = useDocument.getState();
    handleEvent({ type: "documentChanged", doc: "a", change: changed("s1") } as never);
    await flush();
    handleEvent({ type: "documentChanged", doc: "a", change: changed("s1") } as never);
    await flush();

    fresh.resolve("<svg>новая</svg>");
    await flush();
    old.resolve("<svg>старая</svg>");
    await flush();

    expect(useDocument.getState().svgs.s1).toBe("<svg>новая</svg>");
  });

  it("старый ответ по слайду, который свежий запрос не перерисовывал, принимается", async () => {
    const s1 = deferred<string>();
    api.renderSlideSvg.mockImplementation((_doc: string, slide: string) => (slide === "s1" ? s1.promise : Promise.resolve(`<svg>${slide}</svg>`)));

    const { handleEvent } = useDocument.getState();
    handleEvent({ type: "documentChanged", doc: "a", change: changed("s1") } as never);
    await flush();
    handleEvent({ type: "documentChanged", doc: "a", change: changed("s2") } as never);
    await flush();
    s1.resolve("<svg>s1</svg>");
    await flush();

    expect(useDocument.getState().svgs).toEqual({ s1: "<svg>s1</svg>", s2: "<svg>s2</svg>" });
  });
});

describe("режим «Редактировать макеты слайдов»", () => {
  const withLayouts = () => ({
    id: "p",
    theme: { layouts: [{ id: "title", name: "Титульный", objects: [] }, { id: "blank", name: "Пустой", objects: [] }] },
    slides: [{ id: "s1", layout: "blank" }, { id: "s2", layout: "title" }],
  });

  beforeEach(async () => {
    api.presentation.mockImplementation(async () => withLayouts());
    api.renderSlideSvg.mockImplementation(async (_d: string, id: string) => `svg:${id}`);
    useDocument.setState({ layoutMode: false, documentPresentation: null });
    await useDocument.getState().showDocument("a");
    useDocument.getState().selectSlide("s2");
  });

  it("вход: лента — макеты, на холсте макет текущего слайда; выход — назад к слайду", async () => {
    await useDocument.getState().enterLayoutMode();
    let s = useDocument.getState();
    expect(s.presentation?.slides.map((x) => x.id)).toEqual(["layout:title", "layout:blank"]);
    expect(s.currentSlide).toBe("layout:title");
    expect(s.svgs["layout:blank"]).toBe("svg:layout:blank");
    expect(s.svgs.s1).toBe("svg:s1");

    await useDocument.getState().exitLayoutMode();
    s = useDocument.getState();
    expect(s.layoutMode).toBe(false);
    expect(s.presentation?.slides.map((x) => x.id)).toEqual(["s1", "s2"]);
    expect(s.currentSlide).toBe("s2");
  });

  it("правка на макете уходит в ядро как editLayout, заметки — никуда", async () => {
    await useDocument.getState().enterLayoutMode("blank");
    await useDocument.getState().execute({ type: "deleteObjects", slide: "layout:blank", objects: ["x"] });
    expect(api.execute).toHaveBeenCalledWith("a", { type: "editLayout", layout: "blank", commands: [{ type: "deleteObjects", slide: "layout:blank", objects: ["x"] }] }, undefined);
    api.execute.mockClear();
    await useDocument.getState().execute({ type: "setNotes", slide: "layout:blank", notes: "x" });
    expect(api.execute).not.toHaveBeenCalled();
  });
});

describe("пришли котировки для АКЦИЯ", () => {
  it("все слайды перерисовываются: формулы считаются заново", async () => {
    api.renderSlideSvg.mockImplementation(async (_doc: string, slide: string) => `<svg>${slide}</svg>`);
    useDocument.setState({ layoutMode: false });
    useDocument.getState().formulaDataArrived();
    await vi.waitFor(() => expect(api.renderSlideSvg.mock.calls.map((c) => c[1])).toEqual(["s1", "s2"]));
  });
});

// Как в Keynote: отмена вставки слайдов возвращает к слайду, выделенному до вставки,
// а любое другое исчезновение вставленного слайда — к соседу.
describe("вставка слайдов и отмена", () => {
  async function pasteX() {
    api.presentation.mockImplementation(async () => slides("a", "b", "c"));
    useDocument.setState({ currentSlide: "b", presentation: slides("a", "b", "c") as never, layoutMode: false } as never);
    api.executePaste.mockResolvedValue({ revision: 1, createdSlides: ["x"], createdObjects: [] });
    await useDocument.getState().executePaste({ type: "batch", label: "вставку", commands: [] });
    api.presentation.mockImplementation(async () => slides("a", "b", "x", "c"));
    useDocument.getState().handleEvent({ type: "documentChanged", doc: "a", change: changed("x") } as never);
    await flush();
    useDocument.getState().selectSlide("x");
    api.presentation.mockImplementation(async () => slides("a", "b", "c"));
  }

  it("удалили вставленный слайд — выбран сосед", async () => {
    await pasteX();
    useDocument.getState().handleEvent({ type: "documentChanged", doc: "a", change: changed() } as never);
    await flush();
    expect(useDocument.getState().currentSlide).toBe("c");
  });

  it("отменили вставку — выбран слайд, выделенный до неё", async () => {
    await pasteX();
    api.undo.mockImplementation(async () => {
      useDocument.getState().handleEvent({ type: "documentChanged", doc: "a", change: changed() } as never);
      return null;
    });
    await useDocument.getState().undo();
    await flush();
    expect(useDocument.getState().currentSlide).toBe("b");
  });
});

describe("отмена и повтор ведут выделение слайда, как Keynote 14.5 (сверка 05.12)", () => {
  /** Шаг истории меняет набор слайдов ядра на `after` и шлёт событие, как настоящее ядро. */
  function historyStep(kind: "undo" | "redo", after: string[]) {
    api[kind].mockImplementation(async () => {
      api.presentation.mockImplementation(async () => slides(...after));
      useDocument.getState().handleEvent({ type: "documentChanged", doc: "a", change: changed() } as never);
      return null;
    });
  }
  async function at(order: string[], current: string) {
    api.presentation.mockImplementation(async () => slides(...order));
    useDocument.setState({ presentation: slides(...order) as never, currentSlide: current, layoutMode: false, pasteReturn: null } as never);
  }

  it("отменили удаление — выбран вернувшийся слайд, а не сосед", async () => {
    await at(["a", "b", "c"], "c");
    historyStep("undo", ["a", "b", "x", "c"]);
    await useDocument.getState().undo();
    await flush();
    expect(useDocument.getState().currentSlide).toBe("x");
  });

  it("отменили дублирование — выбран исходный слайд перед копией", async () => {
    await at(["a", "b", "b2", "c"], "b2");
    historyStep("undo", ["a", "b", "c"]);
    await useDocument.getState().undo();
    await flush();
    expect(useDocument.getState().currentSlide).toBe("b");
  });

  it("повторили дублирование — выбрана копия", async () => {
    await at(["a", "b", "c"], "b");
    historyStep("redo", ["a", "b", "b2", "c"]);
    await useDocument.getState().redo();
    await flush();
    expect(useDocument.getState().currentSlide).toBe("b2");
  });

  it("повторили удаление — выбран следующий слайд, как при удалении", async () => {
    await at(["a", "b", "x", "c"], "x");
    historyStep("redo", ["a", "b", "c"]);
    await useDocument.getState().redo();
    await flush();
    expect(useDocument.getState().currentSlide).toBe("c");
  });

  it("правка без смены набора слайдов выделение не трогает", async () => {
    await at(["a", "b", "c"], "c");
    historyStep("undo", ["a", "b", "c"]);
    await useDocument.getState().undo();
    await flush();
    expect(useDocument.getState().currentSlide).toBe("c");
  });
});
