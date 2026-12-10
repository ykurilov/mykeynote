import { beforeEach, describe, expect, test, vi } from "vitest";

const a = vi.hoisted(() => ({
  alignSelection: vi.fn(),
  currentSlide: vi.fn(),
  distributeSelection: vi.fn(),
  execute: vi.fn(),
  goToSlide: vi.fn(),
  groupSelection: vi.fn(),
  layer: vi.fn(),
  objectText: vi.fn(),
  selectedObjects: vi.fn(),
  selectedSlideIds: vi.fn(),
  setSlideCollapsed: vi.fn(),
  setSlidesSkipped: vi.fn(),
  ungroupSelection: vi.fn(),
  updateObjects: vi.fn(),
}));
const fmt = vi.hoisted(() => ({ formatChar: vi.fn(), formatParagraph: vi.fn(), mapSelectionTexts: (o: { text: unknown }, f: (t: unknown) => unknown) => ({ ...o, text: f(o.text) }) }));
const editing = vi.hoisted(() => ({ active: vi.fn(() => false), exec: vi.fn(), changeLevel: vi.fn() }));
const style = vi.hoisted(() => ({ commonCharValue: vi.fn() }));
const goTo = vi.hoisted(() => ({ askGoToSlide: vi.fn() }));
const drift = vi.hoisted(() => ({ layoutChanged: vi.fn(() => true) }));
vi.mock("./actions", () => a);
vi.mock("./textFormat", () => fmt);
vi.mock("./ui/textEditing", () => ({ textEditing: editing }));
vi.mock("./logic/textStyle", () => style);
vi.mock("./ui/GoToSlide", () => goTo);
vi.mock("./logic/layoutDrift", () => drift);
vi.mock("@tauri-apps/api/webviewWindow", () => ({ getCurrentWebviewWindow: () => ({}) }));

import { type MenuId, runMenuAction } from "../core/menu";
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { registerSlideFormatArrangeMenu } from "./menuCommands";

const run = async (id: MenuId) => {
  runMenuAction(id);
  await new Promise((r) => setTimeout(r, 0));
};

beforeEach(() => {
  vi.clearAllMocks();
  editing.active.mockReturnValue(false);
  a.selectedObjects.mockReturnValue([{ id: "o1", locked: false, flipHorizontal: false, content: { type: "shape" } }]);
  useEditor.setState({ editing: null });
  registerSlideFormatArrangeMenu();
});

describe("меню «Слайд», «Формат», «Расстановка» — существующие действия", () => {
  test("«Пропустить слайд» пропускает, а у пропущенных — снимает пропуск", async () => {
    a.selectedSlideIds.mockReturnValue(["s1"]);
    useDocument.setState({ presentation: { slides: [{ id: "s1", skipped: false }] } as never });
    await run("slide.skip");
    expect(a.setSlidesSkipped).toHaveBeenCalledWith(true);
    useDocument.setState({ presentation: { slides: [{ id: "s1", skipped: true }] } as never });
    await run("slide.skip");
    expect(a.setSlidesSkipped).toHaveBeenLastCalledWith(false);
  });

  test("«Равномерно» распределяет по более широкой оси", async () => {
    await run("arrange.distributeEven");
    expect(a.distributeSelection).toHaveBeenCalledWith("even");
  });

  test("«Зачеркнутый» при вводе — в выделенном тексте", async () => {
    editing.active.mockReturnValue(true);
    await run("format.strikethrough");
    expect(editing.exec).toHaveBeenCalledWith("strikeThrough");
  });

  test("слои, выравнивание, распределение, группа", async () => {
    await run("arrange.forward");
    await run("arrange.alignBottom");
    await run("arrange.distributeV");
    await run("arrange.group");
    await run("arrange.ungroup");
    expect(a.layer).toHaveBeenCalledWith("forward");
    expect(a.alignSelection).toHaveBeenCalledWith("bottom");
    expect(a.distributeSelection).toHaveBeenCalledWith("vertical");
    expect(a.groupSelection).toHaveBeenCalled();
    expect(a.ungroupSelection).toHaveBeenCalled();
  });

  test("закрепить и зеркально меняют выбранные объекты", async () => {
    await run("arrange.lock");
    const lock = a.updateObjects.mock.calls[0][0];
    expect(lock({ id: "o1", locked: false })).toMatchObject({ locked: true });
    await run("arrange.flipH");
    const flip = a.updateObjects.mock.calls[1][0];
    expect(flip({ id: "o1", locked: false, flipHorizontal: false, content: { type: "shape" } })).toMatchObject({ flipHorizontal: true });
  });

  test("пока идёт ввод текста, объекты не трогаются", async () => {
    useEditor.setState({ editing: { kind: "text", object: "o1" } as never });
    await run("arrange.front");
    await run("arrange.lock");
    expect(a.layer).not.toHaveBeenCalled();
    expect(a.updateObjects).not.toHaveBeenCalled();
  });

  test("«Жирный» при вводе — в выделенном тексте, иначе — у всего текста объекта", async () => {
    editing.active.mockReturnValue(true);
    await run("format.bold");
    expect(editing.exec).toHaveBeenCalledWith("bold");
    expect(fmt.formatChar).not.toHaveBeenCalled();
  });

  test("выравнивание текста", async () => {
    a.objectText.mockReturnValue({});
    await run("format.alignCenter");
    expect(fmt.formatParagraph).toHaveBeenCalledWith({ align: "center" });
  });

  test("«Увеличить» и «Уменьшить» шрифт — на 1 пт; при разном кегле ничего", async () => {
    useDocument.setState({ presentation: { theme: {}, slides: [] } as never });
    a.objectText.mockReturnValue({});
    style.commonCharValue.mockReturnValue(24);
    await run("format.fontBigger");
    await run("format.fontSmaller");
    expect(fmt.formatChar.mock.calls).toEqual([[{ fontSize: 25 }], [{ fontSize: 23 }]]);
    style.commonCharValue.mockReturnValue("mixed");
    await run("format.fontBigger");
    expect(fmt.formatChar).toHaveBeenCalledTimes(2);
  });

  test("отступ меняет уровень абзацев в пределах 0…8; при вводе — у выделенных", async () => {
    a.objectText.mockReturnValue({});
    await run("format.indentLess");
    const less = a.updateObjects.mock.calls[0][0];
    const para = (level: number) => ({ runs: [], style: {}, level });
    const o = { id: "o1", text: { body: { paragraphs: [para(0), para(8), para(3)] } } };
    expect(less(o).text.body.paragraphs.map((p: { level: number }) => p.level)).toEqual([0, 7, 2]);
    await run("format.indentMore");
    const more = a.updateObjects.mock.calls[1][0];
    expect(more(o).text.body.paragraphs.map((p: { level: number }) => p.level)).toEqual([1, 8, 4]);
    editing.active.mockReturnValue(true);
    await run("format.indentMore");
    expect(editing.changeLevel).toHaveBeenCalledWith(1);
  });
});

const slide = (id: string, indent = 0, collapsed = false) => ({ id, indent, collapsed, skipped: false });
const shape = (id: string, fill: string, locked = false) => ({
  id,
  locked,
  content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: fill } },
});

describe("меню «Слайд»: группы, переход, номера, макет", () => {
  const deck = (current: string, ...slides: ReturnType<typeof slide>[]) =>
    useDocument.setState({ layoutMode: false, currentSlide: current, presentation: { slides } as never });

  test("развернуть и свернуть группу текущего слайда", async () => {
    deck("s1", slide("s1"), slide("s2", 1), slide("s3"));
    await run("slide.collapse");
    expect(a.setSlideCollapsed).toHaveBeenCalledWith("s1", true);
    await run("slide.expand");
    expect(a.setSlideCollapsed).toHaveBeenCalledTimes(1);
    deck("s3", slide("s1"), slide("s2", 1), slide("s3"));
    await run("slide.collapse");
    expect(a.setSlideCollapsed).toHaveBeenCalledTimes(1);
  });

  test("«Свернуть все» — одной отменой по всем группам", async () => {
    deck("s1", slide("s1"), slide("s2", 1), slide("s3"), slide("s4", 1, false), slide("s5", 2));
    await run("slide.collapseAll");
    expect(a.execute).toHaveBeenCalledWith({
      type: "batch",
      label: "сворачивание групп",
      commands: [
        { type: "setSlideCollapsed", slide: "s1", collapsed: true },
        { type: "setSlideCollapsed", slide: "s3", collapsed: true },
        { type: "setSlideCollapsed", slide: "s4", collapsed: true },
      ],
    });
  });

  test("переход по видимым слайдам: спрятанные в свёрнутой группе пропускаются", async () => {
    deck("s1", slide("s1", 0, true), slide("s2", 1), slide("s3"), slide("s4"));
    await run("slide.goNext");
    await run("slide.goLast");
    expect(a.goToSlide.mock.calls).toEqual([["s3"], ["s4"]]);
    await run("slide.goPrevious");
    await run("slide.goFirst");
    expect(a.goToSlide).toHaveBeenCalledTimes(2);
  });

  test("номера слайдов на всех слайдах — одной отменой", async () => {
    deck("s1", slide("s1"), slide("s2"));
    await run("slide.numbersOnAll");
    expect(a.execute).toHaveBeenCalledWith({
      type: "batch",
      label: "показ номеров слайдов",
      commands: ["s1", "s2"].map((s) => ({ type: "setSlidePlaceholder", slide: s, kind: "slideNumber", visible: true })),
    });
  });

  test("«Повторно применить макет» к выбранному, без выделения — к слайду", async () => {
    a.currentSlide.mockReturnValue({ id: "s1" });
    await run("format.reapplyLayout");
    expect(a.execute).toHaveBeenCalledWith({ type: "reapplySlideLayout", slide: "s1", objects: ["o1"] });
    a.selectedObjects.mockReturnValue([]);
    await run("format.reapplyLayout");
    expect(a.execute).toHaveBeenLastCalledWith({ type: "reapplySlideLayout", slide: "s1" });
    // Таблица и другие не-заполнители: менять нечего — и шага отмены нет.
    a.execute.mockClear();
    drift.layoutChanged.mockReturnValueOnce(false);
    await run("format.reapplyLayout");
    expect(a.execute).not.toHaveBeenCalled();
  });

  test("«Слайд…» открывает окно номера слайда", async () => {
    deck("s1", slide("s1"));
    await run("slide.goTo");
    expect(goTo.askGoToSlide).toHaveBeenCalled();
  });
});

describe("«Скопировать/Вставить стиль» и «…анимацию»", () => {
  test("стиль одного объекта вставляется на выбранные незакреплённые", async () => {
    const src = shape("a", "#ff0000");
    a.currentSlide.mockReturnValue({ id: "s1", objects: [src, shape("b", "#00ff00"), shape("c", "#0000ff", true)], builds: [] });
    a.selectedObjects.mockReturnValue([src]);
    await run("format.copyStyle");
    a.selectedObjects.mockReturnValue([shape("b", "#00ff00"), shape("c", "#0000ff", true)]);
    await run("format.pasteStyle");
    expect(a.execute).toHaveBeenCalledWith({ type: "pasteStyle", slide: "s1", objects: ["b"], style: expect.objectContaining({ fill: { type: "solid", color: "#ff0000" } }) });
  });

  test("анимация объекта вставляется на другие; без шагов копировать нечего", async () => {
    const build = { id: "b1", object: "a", effect: { type: "dissolve" } };
    a.currentSlide.mockReturnValue({ id: "s1", objects: [shape("a", "#f00"), shape("b", "#0f0"), shape("x", "#00f")], builds: [build] });
    a.selectedObjects.mockReturnValue([shape("x", "#00f")]);
    await run("format.copyAnimation");
    a.selectedObjects.mockReturnValue([shape("a", "#f00")]);
    await run("format.copyAnimation");
    a.selectedObjects.mockReturnValue([shape("b", "#0f0")]);
    await run("format.pasteAnimation");
    expect(a.execute).toHaveBeenCalledWith({ type: "pasteAnimation", slide: "s1", objects: ["b"], builds: [build] });
  });
});
