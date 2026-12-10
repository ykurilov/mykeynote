import { describe, expect, it } from "vitest";

import type { Stroke } from "../../bindings/Stroke";
import type { TableObject } from "../../bindings/TableObject";
import type { TableStyle } from "../../bindings/TableStyle";
import { newTable, setCellText } from "./table";
import { fitColumnWidths, fitRowHeights } from "./tableFit";
import {
  applyTableStyle,
  bordersShown,
  cellPlaces,
  conditionOf,
  currentTableStyle,
  currencyOptions,
  formatOf,
  FORMAT_KINDS,
  gridlinesOf,
  setBorders,
  setColumnCount,
  setGridline,
  setHeaderCount,
  maxEdgeRows,
  setOutline,
  setRowCount,
  setRules,
  sidesFor,
  stepFontSize,
  stepTableFont,
  wholeTable,
  newRule,
  rulesOf,
} from "./tableLook";

const t4 = (): TableObject => newTable(4, 3, { columnWidth: 100, rowHeight: 40 });
const red: Stroke = { color: "#ff0000", width: 2, dash: "solid" };

const style = (fill: string): TableStyle => ({
  look: {
    bodyFill: { type: "solid", color: fill },
    headerRowFill: { type: "none" },
    headerColumnFill: { type: "none" },
    footerFill: { type: "none" },
  },
  grid: { color: "#000000", width: 1, dash: "solid" },
  gridlines: { bodyHorizontal: true, bodyVertical: false, headerRows: true, headerColumns: true, footerRows: true },
  alternatingRows: "#eeeeee",
});

describe("стиль таблицы", () => {
  it("применяется целиком и снимает свои заливки и рамки ячеек", () => {
    let t = t4();
    t = { ...t, rows: t.rows.map((r) => ({ ...r, cells: r.cells.map((c) => ({ ...c, fill: { type: "solid", color: "#123456" }, borders: { top: red } })) })) };
    const s = style("#abcdef");
    const next = applyTableStyle(t, s);
    expect(next.look).toEqual(s.look);
    expect(next.border).toEqual(s.grid);
    expect(next.gridlines).toEqual(s.gridlines);
    expect(next.alternatingRows).toBe("#eeeeee");
    expect(next.rows[1].cells[1].fill).toEqual({ type: "none" });
    expect(next.rows[1].cells[1].borders).toBeUndefined();
    expect(currentTableStyle(next, [style("#000000"), s])).toBe(1);
    expect(currentTableStyle(t, [s])).toBe(-1);
  });
});

describe("заголовки и итоги", () => {
  it("не больше 5 и не перекрывают друг друга", () => {
    // Замер Keynote 02.12: без итогов одна строка остаётся телом — из 4 строк заголовками не больше 3.
    let t = setHeaderCount(t4(), "headerRows", 9);
    expect(t.headerRows).toBe(3);
    t = setHeaderCount(t, "headerRows", 2);
    t = setHeaderCount(t, "footerRows", 5);
    // Итоги тоже оставляют строку тела (замер Keynote 02.12).
    expect(t.footerRows).toBe(1);
    // Замер Keynote 01.12: при 4 столбцах «Столбцы заголовков › 4» серый — один столбец остаётся телом.
    expect(setHeaderCount(t4(), "headerColumns", 7).headerColumns).toBe(2);
    expect(setHeaderCount(t4(), "headerColumns", -1).headerColumns).toBe(0);
  });
});

describe("предел заголовков и итогов", () => {
  it("те же значения, что у max_edge_rows модели", () => {
    // Те же случаи — в тесте модели `edge_rows_leave_one_body_row_like_keynote`.
    const cases: [number, number, number][] = [[5, 0, 4], [5, 1, 3], [4, 1, 2], [1, 0, 0], [10, 0, 5], [2, 3, 0], [7, 5, 1]];
    for (const [rows, other, max] of cases) expect([rows, other, maxEdgeRows(rows, other)]).toEqual([rows, other, max]);
  });
});

describe("строки и столбцы", () => {
  it("новые строки встают перед итогами, лишние уходят из тела", () => {
    let t = setHeaderCount(t4(), "footerRows", 1);
    t = setCellText(t, 3, 0, "итог");
    t = setRowCount(t, 6);
    expect(t.rows).toHaveLength(6);
    expect(t.footerRows).toBe(1);
    expect(t.rows[5].cells[0].text.body.paragraphs[0].runs[0]?.text).toBe("итог");
    t = setRowCount(t, 3);
    expect(t.rows).toHaveLength(3);
    expect(t.rows[2].cells[0].text.body.paragraphs[0].runs[0]?.text).toBe("итог");
    expect(t.headerRows).toBe(1);
  });

  it("число столбцов", () => {
    expect(setColumnCount(t4(), 5).columns).toHaveLength(5);
    const t = setColumnCount(setHeaderCount(t4(), "headerColumns", 1), 1);
    expect(t.columns).toHaveLength(1);
    expect(t.rows.every((r) => r.cells.length === 1)).toBe(true);
  });
});

describe("линии сетки, контур, шрифт", () => {
  it("по умолчанию все линии, переключаются по частям", () => {
    expect(gridlinesOf(t4()).bodyVertical).toBe(true);
    const t = setGridline(t4(), "bodyVertical", false);
    expect(t.gridlines).toMatchObject({ bodyVertical: false, bodyHorizontal: true });
  });

  it("контур: «нет» снимает и заголовок в контуре", () => {
    let t = setOutline(t4(), "solid", "#333333");
    expect(t.outline).toMatchObject({ dash: "solid", color: "#333333" });
    t = { ...t, titleInOutline: true };
    t = setOutline(t, "none", "#333333");
    expect(t.outline).toBeUndefined();
    expect(t.titleInOutline).toBe(false);
  });

  it("кнопки A A идут по шагам размеров", () => {
    expect(stepFontSize(12, 1)).toBe(13);
    expect(stepFontSize(15, -1)).toBe(14);
    const t = stepTableFont(t4(), 1, () => 24);
    expect(t.rows[0].cells[0].text.charStyle.fontSize).toBe(28);
  });
});

describe("рамка", () => {
  const r = { row: 1, col: 0, rowEnd: 2, colEnd: 1 };
  const at = (row: number, col: number) => ({ row, col, rowEnd: row + 1, colEnd: col + 1 });

  it("места рамки выбирают нужные края", () => {
    expect(sidesFor("outer", r, at(1, 0)).sort()).toEqual(["left", "top"]);
    expect(sidesFor("inner", r, at(1, 0)).sort()).toEqual(["bottom", "right"]);
    expect(sidesFor("innerVertical", r, at(2, 1))).toEqual(["left"]);
    expect(sidesFor("bottom", r, at(1, 0))).toEqual([]);
    expect(sidesFor("all", r, at(2, 1)).sort()).toEqual(["bottom", "left", "right", "top"]);
  });

  it("внешняя рамка ставится и соседям за краем, снимается обратно", () => {
    let t = setBorders(t4(), r, "outer", red);
    expect(t.rows[1].cells[0].borders).toEqual({ top: red, left: red });
    expect(t.rows[0].cells[0].borders).toEqual({ bottom: red });
    expect(t.rows[3].cells[1].borders).toEqual({ top: red });
    expect(t.rows[1].cells[2].borders).toEqual({ left: red });
    expect(bordersShown(t, r, "outer")).toEqual(red);
    expect(bordersShown(t, r, "inner")).toBeUndefined();
    t = setBorders(t, r, "outer", undefined);
    expect(t.rows.every((row) => row.cells.every((c) => c.borders === undefined))).toBe(true);
  });

  it("объединённая ячейка: место в сетке и края по своим концам", () => {
    let t = t4();
    t = { ...t, rows: t.rows.map((row, i) => (i === 0 ? { ...row, cells: [{ ...row.cells[0], colSpan: 2, rowSpan: 2 }, row.cells[2]] } : i === 1 ? { ...row, cells: [row.cells[2]] } : row)) };
    const places = cellPlaces(t);
    expect(places.find((p) => p.row === 1)).toMatchObject({ col: 2, index: 0 });
    const all = wholeTable(t);
    t = setBorders(t, all, "outer", red);
    expect(t.rows[0].cells[0].borders).toEqual({ top: red, left: red });
    expect(t.rows[1].cells[0].borders).toEqual({ right: red });
  });
});

describe("формат данных и выделение", () => {
  it("смена формата сохраняет число знаков", () => {
    const cur = formatOf("currency");
    expect(cur).toEqual({ type: "currency", symbol: "₽", decimals: 2, thousands: true });
    expect(formatOf("number", cur)).toEqual({ type: "number", decimals: 2, thousands: true });
    expect(formatOf("auto", cur)).toBeUndefined();
  });

  it("«Валюта» берёт знак и знаки региона документа, выбранную валюту не меняет", () => {
    expect(formatOf("currency", undefined, { symbol: "Rp", digits: 0 })).toEqual({ type: "currency", symbol: "Rp", decimals: 0, thousands: true });
    const euro = { type: "currency", symbol: "€", decimals: 2, thousands: true } as const;
    expect(formatOf("currency", euro, { symbol: "Rp", digits: 0 })).toEqual(euro);
    expect(currencyOptions({ symbol: "Rp", code: "IDR" })[0]).toEqual({ value: "Rp", label: "IDR (Rp)" });
    expect(currencyOptions({ symbol: "₽", code: "RUB" })[0].value).toBe("₽");
  });

  it("новые форматы: ползунок, степпер, меню, дата, длительность", () => {
    expect(formatOf("slider")).toEqual({ type: "slider", min: 0, max: 100, step: 1, decimals: 0 });
    expect(formatOf("stepper", formatOf("slider"))).toEqual({ type: "stepper", min: 0, max: 100, step: 1, decimals: 0 });
    expect(formatOf("popupMenu")).toEqual({ type: "popupMenu", items: ["Пункт 1", "Пункт 2", "Пункт 3"], startBlank: false });
    expect(formatOf("dateTime")).toEqual({ type: "dateTime", date: "long", time: "none" });
    expect(formatOf("duration")).toEqual({ type: "duration", style: "short" });
    expect(FORMAT_KINDS.map((k) => k.label)).toEqual([
      "Авто", "Число", "Валюта", "Проценты", "Дробь", "Научный", "Текст", "Дата и время", "Длительность",
      "Флажок", "Оценка звёздами", "Ползунок", "Степпер", "Всплывающее меню",
    ]);
  });

  it("смена условия сохраняет введённое", () => {
    expect(conditionOf("between", { type: "greaterThan", value: 5 })).toEqual({ type: "between", from: 5, to: 15 });
    expect(conditionOf("textContains", { type: "textIs", text: "да" })).toEqual({ type: "textContains", text: "да" });
    expect(conditionOf("blank")).toEqual({ type: "blank" });
  });

  it("правила ставятся на все выбранные ячейки", () => {
    const t = t4();
    const all = wholeTable(t);
    const next = setRules(t, all, [newRule()]);
    expect(rulesOf(next, all)).toEqual([newRule()]);
    expect(rulesOf(setRules(next, { row: 0, col: 0, rowEnd: 0, colEnd: 0 }, []), all)).toBe("mixed");
  });
});

describe("подогнать", () => {
  // Мерка: строка «X» — 10 pt высоты на каждые 5 символов, что не влезли в ширину по 6 pt на символ.
  const measure = async (c: { body: { paragraphs: { runs: { text: string }[] }[] } }, width: number) => {
    const len = c.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("").length;
    const perLine = Math.max(1, Math.floor(width / 6));
    return Math.ceil(len / perLine) * 10;
  };

  it("высота строки по самой высокой ячейке, ширина — по самому длинному тексту", async () => {
    let t = setCellText(t4(), 1, 0, "x".repeat(40));
    t = setCellText(t, 2, 1, "y".repeat(20));
    const ins = t.rows[1].cells[0].text.insets;
    const fitted = await fitRowHeights(t, [1], measure);
    const inner = 100 - ins.left - ins.right;
    expect(fitted.rows[1].height).toBe(Math.ceil(Math.ceil(40 / Math.floor(inner / 6)) * 10 + ins.top + ins.bottom));
    expect(fitted.rows[0].height).toBe(40);
    const wide = await fitColumnWidths(t, [1], measure);
    expect(wide.columns[1]).toBe(20 * 6 + ins.left + ins.right);
    expect(wide.columns[0]).toBe(100);
  });
});
