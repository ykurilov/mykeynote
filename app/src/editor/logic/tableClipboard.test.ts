import { describe, expect, it } from "vitest";

import { cellPlainText, newTable, setCellText } from "./table";
import { cellPlaces } from "./tableLook";
import { mergeCells } from "./tableMerge";
import type { SlideObject } from "../../bindings/SlideObject";
import { cellsOfRange, newTableFromData, parseTableText, pasteCells, plainCells, tableAsText, tableAsTextFitted, tableTextOfRange } from "./tableClipboard";

const texts = (t: ReturnType<typeof newTable>) => {
  const g = t.rows.map(() => t.columns.map(() => ""));
  for (const p of cellPlaces(t)) g[p.row][p.col] = cellPlainText(p.cell);
  return g;
};

describe("текст таблицы в буфере: строки — переводы строки, ячейки — табуляция", () => {
  it("табличный текст разбирается в сетку, хвостовой перевод строки не даёт пустой строки", () => {
    expect(parseTableText("a\tb\nc\td\n")).toEqual([
      ["a", "b"],
      ["c", "d"],
    ]);
    expect(parseTableText("a\tb\r\nc\td")).toEqual([
      ["a", "b"],
      ["c", "d"],
    ]);
  });

  it("неровные строки дополняются пустыми ячейками", () => {
    expect(parseTableText("a\tb\tc\nd")).toEqual([
      ["a", "b", "c"],
      ["d", "", ""],
    ]);
  });

  it("ячейка в кавычках может содержать перевод строки и табуляцию, \"\" — кавычка", () => {
    expect(parseTableText('"x\ny"\tz\n"say ""hi"""\t"a\tb"')).toEqual([
      ["x\ny", "z"],
      ['say "hi"', "a\tb"],
    ]);
  });

  it("обычный текст без табуляций — не таблица", () => {
    expect(parseTableText("просто текст\nвторая строка")).toBeNull();
    expect(parseTableText("")).toBeNull();
  });

  it("выбранные ячейки копируются текстом: многострочная ячейка — в кавычках", () => {
    let t = newTable(2, 3, { columnWidth: 100, rowHeight: 40 });
    t = setCellText(t, 0, 0, "a");
    t = setCellText(t, 0, 1, "b\nc");
    t = setCellText(t, 1, 2, 'q"');
    expect(tableTextOfRange(t, { row: 0, col: 0, rowEnd: 1, colEnd: 2 })).toBe('a\t"b\nc"\t\n\t\t"q"""');
    expect(parseTableText(tableTextOfRange(t, { row: 0, col: 0, rowEnd: 1, colEnd: 2 }))).toEqual([
      ["a", "b\nc", ""],
      ["", "", 'q"'],
    ]);
  });
});

describe("ячейка с формулой в буфере, как в Keynote: снаружи — значение", () => {
  it("текст — результат формулы (кадр Keynote 2: «=B1*2» при B1 = 5 копируется как «10»)", () => {
    const t = setCellText(setCellText(newTable(1, 2, { columnWidth: 100, rowHeight: 40 }), 0, 0, "5"), 0, 1, "=A1*2");
    const range = { row: 0, col: 0, rowEnd: 0, colEnd: 1 };
    expect(tableTextOfRange(t, range, [["5", "10"]])).toBe("5\t10");
    expect(tableTextOfRange(t, range), "значения ещё не посчитаны — текст как есть").toBe("5\t=A1*2");
  });
});

describe("вставка в выбранные ячейки, как в Keynote", () => {
  const base = () => newTable(2, 2, { columnWidth: 100, rowHeight: 40 });

  it("текст ложится с выбранной ячейки вправо и вниз; не хватает места — таблица растёт", () => {
    const t = pasteCells(base(), { row: 1, col: 1 }, [
      ["a", "b"],
      ["c", "d"],
    ]);
    expect(t.columns).toEqual([100, 100, 100]);
    expect(t.rows.map((r) => r.height)).toEqual([40, 40, 40]);
    expect(texts(t)).toEqual([
      ["", "", ""],
      ["", "a", "b"],
      ["", "c", "d"],
    ]);
  });

  it("вставка текста сохраняет вид ячеек; скопированные ячейки переносят и свой вид", () => {
    let src = setCellText(base(), 0, 0, "x");
    src = { ...src, rows: src.rows.map((r, i) => (i === 0 ? { ...r, cells: r.cells.map((c) => ({ ...c, fill: { type: "solid", color: "#ff0000" } })) } : r)) };
    const cells = cellsOfRange(src, { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
    const t = pasteCells(base(), { row: 1, col: 0 }, cells);
    expect(t.rows[1].cells[0].fill).toEqual({ type: "solid", color: "#ff0000" });
    expect(cellPlainText(t.rows[1].cells[0])).toBe("x");
    expect(t.rows[0].cells[0].fill).toEqual(base().rows[0].cells[0].fill);
  });

  it("вставка поверх объединённой ячейки — она разъединяется", () => {
    const merged = mergeCells(newTable(2, 2, { columnWidth: 100, rowHeight: 40 }), { row: 0, col: 0, rowEnd: 1, colEnd: 1 });
    const t = pasteCells(merged, { row: 0, col: 1 }, [["a"], ["b"]]);
    expect(texts(t)).toEqual([
      ["", "a"],
      ["", "b"],
    ]);
  });
});

describe("табличный текст на слайде без выбранных ячеек — новая таблица", () => {
  it("размер по данным, тексты на месте, по центру слайда", () => {
    const obj = newTableFromData([["a", "b", "c"], ["d"]], { width: 1920, height: 1080 });
    const o = obj.content;
    if (o.type !== "table") throw new Error("не таблица");
    expect(o.rows.length).toBe(2);
    expect(o.columns.length).toBe(3);
    expect(cellPlainText(o.rows[0].cells[2])).toBe("c");
    expect(cellPlainText(o.rows[1].cells[0])).toBe("d");
    expect(cellPlainText(o.rows[1].cells[1])).toBe("");
    expect(obj.frame.x * 2 + obj.frame.width).toBeCloseTo(1920);
  });
});

describe("«Преобразовать в текст»: таблица становится текстовым блоком на том же месте", () => {
  it("ячейки через табуляцию, строки — абзацы; переводы строки в ячейке — пробелы", () => {
    let t = newTable(2, 3, { columnWidth: 100, rowHeight: 40 });
    t = setCellText(setCellText(setCellText(t, 0, 0, "a"), 0, 2, "b\nc"), 1, 1, "d");
    const obj = { id: "t", frame: { x: 10, y: 20, width: 300, height: 80, rotation: 0 }, content: { type: "table" as const, ...t } } as SlideObject;
    const out = tableAsText(obj);
    if (out.content.type !== "text") throw new Error("не текст");
    expect(out.id).toBe("t");
    expect(out.frame).toMatchObject({ x: 10, y: 20, width: 300 });
    expect(out.content.text.body.paragraphs.map((p) => p.runs.map((r) => r.text).join(""))).toEqual(["a\t\tb c", "\td\t"]);
  });

  it("рамка блока — по высоте текста, а не прежняя высота таблицы", async () => {
    const t = newTable(3, 2, { columnWidth: 100, rowHeight: 40 });
    const obj = { id: "t", frame: { x: 10, y: 20, width: 200, height: 120, rotation: 0 }, content: { type: "table" as const, ...t } } as SlideObject;
    const widths: number[] = [];
    const out = await tableAsTextFitted(obj, async (text, w) => {
      widths.push(w);
      return text.body.paragraphs.length * 50;
    });
    if (out.content.type !== "text") throw new Error("не текст");
    const { top, bottom, left, right } = out.content.text.insets;
    expect(widths).toEqual([200 - left - right]);
    expect(out.frame).toMatchObject({ x: 10, y: 20, width: 200, height: Math.ceil(150 + top + bottom) });
  });
});

describe("«Вставить в текущем стиле» в ячейки", () => {
  it("скопированные ячейки становятся одним текстом: оформление берётся у ячеек, куда вставляют", () => {
    const src = setCellText(newTable(1, 2, { columnWidth: 100, rowHeight: 40 }), 0, 0, "груша\nспелая");
    const data = cellsOfRange(src, { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
    expect(plainCells(data)).toEqual([["груша\nспелая", ""]]);
    expect(plainCells([["a", "b"]])).toEqual([["a", "b"]]);
  });
});

describe("копия объединённой ячейки (colSpan 2)", () => {
  // Источник: «груша» в объединённой A1:B1; куда вставляем — таблица 2×2 с текстом во всех клетках.
  const source = () => mergeCells(setCellText(newTable(1, 2, { columnWidth: 100, rowHeight: 40 }), 0, 0, "груша"), { row: 0, col: 0, rowEnd: 0, colEnd: 1 });
  const target = () => {
    let t = newTable(2, 2, { columnWidth: 100, rowHeight: 40 });
    for (const [r, c] of [[0, 0], [0, 1], [1, 0], [1, 1]]) t = setCellText(t, r, c, `${r}${c}`);
    return t;
  };
  const copied = () => cellsOfRange(source(), { row: 0, col: 0, rowEnd: 0, colEnd: 1 });

  it("«в текущем стиле»: текст только в выбранную клетку, сосед не затирается, таблица не растёт", () => {
    const t = pasteCells(target(), { row: 1, col: 1 }, plainCells(copied()));
    expect(t.columns).toEqual([100, 100]);
    expect(texts(t)).toEqual([
      ["00", "01"],
      ["10", "груша"],
    ]);
    const left = pasteCells(target(), { row: 1, col: 0 }, plainCells(copied()));
    expect(texts(left)).toEqual([
      ["00", "01"],
      ["груша", "11"],
    ]);
  });

  it("обычная вставка, как в Keynote: одна обычная ячейка с текстом, объединение не переносится, таблица не растёт", () => {
    // Кадры Keynote 1b, 1c (tmp-table-n1/keynote): и в последний столбец, и с местом справа.
    for (const col of [0, 1]) {
      const t = pasteCells(target(), { row: 1, col }, copied());
      expect(t.columns).toEqual([100, 100]);
      expect(cellPlaces(t).every((p) => p.colEnd - p.col === 1 && p.rowEnd - p.row === 1)).toBe(true);
      const want = [["00", "01"], col === 0 ? ["груша", "11"] : ["10", "груша"]];
      expect(texts(t)).toEqual(want);
    }
  });

  it("свой буфер переживает JSON: закрытая клетка — пропуск", () => {
    const data = JSON.parse(JSON.stringify(copied()));
    expect(plainCells(data)).toEqual([["груша"]]);
  });
});
