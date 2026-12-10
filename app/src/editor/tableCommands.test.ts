// Защита от гонки в командах таблицы: пока строки дорастают по тексту, таблицу могли
// поменять. Свежая копия того же слайда из Rust изменением не считается.
import { beforeEach, describe, expect, it, vi } from "vitest";
import { newTable } from "./logic/table";

const table = () => {
  const t = newTable(3, 3, { columnWidth: 100, rowHeight: 40 });
  // Замер идёт только для ячеек с текстом.
  t.rows[1].cells[0].text.body.paragraphs = [{ runs: [{ text: "груша", style: {} }], style: {}, level: 0 }] as never;
  return { id: "t", frame: { x: 0, y: 0, width: 300, height: 120, rotation: 0 }, content: { type: "table", ...t } };
};
let slide = { id: "s", objects: [table()] };
let onMeasure: () => void = () => {};
const executed: unknown[] = [];
/** Ядро отклонит следующую правку (execute вернёт null, как store при ошибке). */
let rejectNext = false;
const told: string[] = [];
vi.mock("@tauri-apps/plugin-dialog", () => ({ message: async (text: string) => void told.push(text) }));
vi.mock("./actions", () => ({
  currentSlide: () => slide,
  execute: async (c: unknown) => (rejectNext ? ((rejectNext = false), null) : (executed.push(c), {})),
  seal: async () => {},
  measureText: async () => (onMeasure(), 0),
  measureCellText: async () => (onMeasure(), 0),
}));

const { runTableCommand, autofillCells, extractSelectedLines } = await import("./tableCommands");
const { useEditor } = await import("./editorState");
const { useDocument } = await import("../core/store");

beforeEach(() => {
  executed.length = 0;
  slide = { id: "s", objects: [table()] };
  // Выбранную таблицу команда находит в документе.
  useDocument.setState({ presentation: { slides: [slide] } as never, currentSlide: "s" });
  onMeasure = () => {};
  useEditor.setState({ selectedObjects: [], editing: null, activeCell: { object: "t", row: 0, col: 0 } });
});

describe("команда таблицы и свежий слайд", () => {
  it("тот же слайд пришёл из Rust заново — действие не пропадает", async () => {
    let measured = 0;
    onMeasure = () => (measured++, (slide = JSON.parse(JSON.stringify(slide))));
    await runTableCommand("addRowBelow");
    expect(measured).toBeGreaterThan(0);
    expect(executed).toHaveLength(1);
  });

  it("таблицу поменяли, пока шёл замер, — старой копией не затираем", async () => {
    onMeasure = () => {
      const o = JSON.parse(JSON.stringify(slide.objects[0]));
      o.content.columns[0] = 150;
      slide = { id: "s", objects: [o] };
    };
    await runTableCommand("addRowBelow");
    expect(executed).toHaveLength(0);
  });
});

describe("автозаполнение жёлтой точкой", () => {
  it("заполняет ячейки ниже одной правкой и выбирает исходные с заполненными", async () => {
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0 } });
    await autofillCells("down", 5);
    expect(executed).toHaveLength(1);
    const cmd = executed[0] as { label: string; commands: { objects: { content: { rows: { cells: { text: { body: { paragraphs: { runs: { text: string }[] }[] } } }[] }[] } }[] }[] };
    expect(cmd.label).toBe("Автозаполнение");
    expect(cmd.commands[0].objects[0].content.rows[2].cells[0].text.body.paragraphs[0].runs[0].text).toBe("груша");
    expect(useEditor.getState().activeCell).toEqual({ object: "t", row: 1, col: 0, toRow: 2, toCol: 0 });
  });

  it("объединённые ячейки на пути — сообщение, таблица та же", async () => {
    const o = slide.objects[0];
    o.content.rows[2].cells[0].colSpan = 2;
    o.content.rows[2].cells.splice(1, 1);
    told.length = 0;
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0 } });
    await autofillCells("down", 1);
    expect(executed).toHaveLength(0);
    expect(told[0]).toMatch(/объединённые/);
  });

  it("без выбранных ячеек — ничего", async () => {
    useEditor.setState({ activeCell: null, selectedObjects: ["t"] });
    await autofillCells("down", 1);
    expect(executed).toHaveLength(0);
  });
});

describe("команды меню и ссылки из других таблиц", () => {
  it("вставка и удаление строк доходят до ядра со сдвигом ссылок на таблицу", async () => {
    const { withTableShifts } = await import("./logic/tableRefShifts");
    const shifts = () => {
      const sent = withTableShifts(executed.at(-1) as never).command;
      return sent.type === "batch" ? sent.commands.filter((c) => c.type === "shiftTableReferences") : [];
    };
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0 } });
    await runTableCommand("addRowAbove");
    expect(shifts()).toEqual([{ type: "shiftTableReferences", slide: "s", table: "t", shifts: [{ kind: "insertRow", at: 1 }] }]);
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0, toRow: 2, toCol: 0 } });
    await runTableCommand("deleteRows");
    expect(shifts()[0]).toMatchObject({ shifts: [{ kind: "deleteRow", at: 2 }, { kind: "deleteRow", at: 1 }] });
  });
});

describe("строки, вытянутые за таблицу, — новая таблица", () => {
  it("одна правка: строки уходят из таблицы, новая таблица встаёт в точке и выбрана", async () => {
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0, toRow: 1, toCol: 2 } });
    await extractSelectedLines("rows", { x: 30, y: 200 });
    expect(executed).toHaveLength(1);
    type Obj = { id: string; frame: { x: number; y: number; width: number; height: number }; content: { rows: unknown[] } };
    const cmd = executed[0] as { label: string; commands: { type: string; objects: Obj[]; index?: number }[] };
    expect(cmd.label).toBe("перемещение строки");
    expect(cmd.commands.map((c) => c.type)).toEqual(["updateObjects", "insertObjects"]);
    const [rest, piece] = [cmd.commands[0].objects[0], cmd.commands[1].objects[0]];
    expect([rest.id, rest.content.rows.length, rest.frame.height]).toEqual(["t", 2, 80]);
    expect(piece.id).not.toBe("t");
    expect(piece.frame).toEqual({ x: 30, y: 200, width: 300, height: 40, rotation: 0 });
    expect(piece.content.rows).toHaveLength(1);
    expect(cmd.commands[1].index).toBeUndefined();
    expect(useEditor.getState()).toMatchObject({ selectedObjects: [piece.id], activeCell: null });
  });

  it("отпущенные на другую таблицу — встают в неё одной правкой; выбраны в ней", async () => {
    const other = { ...table(), id: "u", frame: { x: 0, y: 300, width: 300, height: 120, rotation: 0 } };
    slide = { id: "s", objects: [table(), other] };
    useDocument.setState({ presentation: { slides: [slide] } as never, currentSlide: "s" });
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0, toRow: 1, toCol: 2 } });
    await extractSelectedLines("rows", { x: 30, y: 350 }, { object: "u", at: 1 });
    expect(executed).toHaveLength(1);
    type Obj = { id: string; frame: { height: number }; content: { rows: unknown[] } };
    const cmd = executed[0] as { label: string; commands: { type: string; objects: Obj[] }[] };
    expect(cmd.label).toBe("перемещение строки");
    expect(cmd.commands.map((c) => c.type)).toEqual(["updateObjects"]);
    const [rest, target] = cmd.commands[0].objects;
    expect([rest.id, rest.content.rows.length, rest.frame.height]).toEqual(["t", 2, 80]);
    expect([target.id, target.content.rows.length, target.frame.height]).toEqual(["u", 4, 160]);
    expect(useEditor.getState()).toMatchObject({ selectedObjects: ["u"], activeCell: { object: "u", row: 1, col: 0, toRow: 1, toCol: 2 } });
  });

  it("ядро не приняло вставку в другую таблицу — выбор прежний: строк, которых нет, не выбираем", async () => {
    const other = { ...table(), id: "u", frame: { x: 0, y: 300, width: 300, height: 120, rotation: 0 } };
    slide = { id: "s", objects: [table(), other] };
    useDocument.setState({ presentation: { slides: [slide] } as never, currentSlide: "s" });
    const before = { activeCell: { object: "t", row: 1, col: 0, toRow: 1, toCol: 2 }, selectedObjects: ["t"] };
    useEditor.setState(before);
    rejectNext = true;
    await extractSelectedLines("rows", { x: 30, y: 350 }, { object: "u", at: 3 });
    expect(useEditor.getState()).toMatchObject(before);
  });

  it("у новой таблицы нет места макета (как в модели)", async () => {
    slide = { id: "s", objects: [{ ...table(), placeholder: "media" } as never] };
    useDocument.setState({ presentation: { slides: [slide] } as never, currentSlide: "s" });
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0, toRow: 1, toCol: 2 } });
    await extractSelectedLines("rows", { x: 30, y: 200 });
    const cmd = executed[0] as { commands: { objects: { placeholder?: string }[] }[] };
    expect(cmd.commands[1].objects[0].placeholder).toBeUndefined();
  });

  it("повёрнутую таблицу старого файла не выносим и в неё не вставляем: линеек у неё нет, тянуть нечем", async () => {
    const turned = { ...table(), frame: { ...table().frame, rotation: 30 } };
    slide = { id: "s", objects: [turned] };
    useDocument.setState({ presentation: { slides: [slide] } as never, currentSlide: "s" });
    useEditor.setState({ activeCell: { object: "t", row: 1, col: 0, toRow: 1, toCol: 2 } });
    await extractSelectedLines("rows", { x: 30, y: 200 });
    const other = { ...table(), id: "u", frame: { x: 0, y: 300, width: 300, height: 120, rotation: 30 } };
    slide = { id: "s", objects: [table(), other] };
    useDocument.setState({ presentation: { slides: [slide] } as never, currentSlide: "s" });
    await extractSelectedLines("rows", { x: 30, y: 350 }, { object: "u", at: 1 });
    expect(executed).toHaveLength(0);
  });

  it("все строки вытянуть нельзя — ничего", async () => {
    useEditor.setState({ activeCell: { object: "t", row: 0, col: 0, toRow: 2, toCol: 2 } });
    await extractSelectedLines("rows", { x: 30, y: 200 });
    expect(executed).toHaveLength(0);
  });
});
