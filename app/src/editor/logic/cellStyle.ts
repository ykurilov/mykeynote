// Стиль ячейки для «Формат › Скопировать/Вставить стиль», как в Keynote:
// заливка, начертание текста и выравнивание переходят на другие ячейки, текст остаётся свой.
import type { CharStyle } from "../../bindings/CharStyle";
import type { Fill } from "../../bindings/Fill";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { TableCell } from "../../bindings/TableCell";
import type { VerticalAlign } from "../../bindings/VerticalAlign";
import { emptyCell } from "./table";

export interface CellStyle {
  fill: Fill;
  charStyle: CharStyle;
  paragraphStyle: ParagraphStyle;
  verticalAlign: VerticalAlign;
}

/** Стиль ячейки по её первому абзацу и первому куску текста. */
export function cellStyleOf(cell: TableCell): CellStyle {
  const t = cell.text;
  const p = t.body.paragraphs[0];
  return {
    fill: cell.fill,
    charStyle: { ...t.charStyle, ...(p?.runs[0]?.style ?? {}) },
    paragraphStyle: { ...t.paragraphStyle, ...(p?.style ?? {}) },
    verticalAlign: t.verticalAlign,
  };
}

/** Ячейка с этим стилем: свои начертания у кусков текста снимаются, текст и уровни абзацев остаются. */
export function withCellStyle(cell: TableCell, s: CellStyle): TableCell {
  const t = cell.text;
  const paragraphs = t.body.paragraphs.map((p) => ({ ...p, style: {}, runs: p.runs.map((r) => ({ text: r.text, style: {} })) }));
  return {
    ...cell,
    fill: s.fill,
    text: { ...t, charStyle: s.charStyle, paragraphStyle: s.paragraphStyle, verticalAlign: s.verticalAlign, body: { paragraphs } },
  };
}

/** «Правка › Очистить все» у ячейки, как в Keynote: ни текста, ни своего вида — как ячейка новой таблицы.
 *  Объединение ячеек остаётся. */
export function clearedCell(cell: TableCell): TableCell {
  return { ...emptyCell(), colSpan: cell.colSpan, rowSpan: cell.rowSpan };
}
