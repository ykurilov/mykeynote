// Тексты выделения для меню: у текстового блока и фигуры — их текст, у таблицы —
// выбранные ячейки (или все, если ячейки не выбраны).
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { CellSelection } from "./cellSelection";
import type { TableCell } from "../../bindings/TableCell";
import { selectionRange } from "./cellSelection";
import { cellsIn, wholeTable } from "./tableLook";

export function selectionTexts(objects: readonly SlideObject[], cell: CellSelection | null): TextContent[] {
  return objects.flatMap((o) => {
    const c = o.content;
    if (c.type === "text") return [c.text];
    if (c.type === "shape") return c.text ? [c.text] : [];
    if (c.type !== "table") return [];
    const range = cell && cell.object === o.id ? selectionRange(c, cell) : wholeTable(c);
    return cellsIn(c, range).map((p) => c.rows[p.row].cells[p.index].text);
  });
}

/** Правка текста таблицы по выбору: выбраны ячейки этой таблицы — только они, иначе все. */
export function mapSelectedTableTexts(o: SlideObject, cell: CellSelection | null, f: (t: TextContent) => TextContent): SlideObject {
  const c = o.content;
  if (c.type !== "table") return o;
  const range = cell && cell.object === o.id ? selectionRange(c, cell) : wholeTable(c);
  const inside = new Set(cellsIn(c, range).map((p) => `${p.row}:${p.index}`));
  const rows = c.rows.map((r, ri) => ({
    ...r,
    cells: r.cells.map((x: TableCell, ci) => (inside.has(`${ri}:${ci}`) ? { ...x, text: f(x.text) } : x)),
  }));
  return { ...o, content: { ...c, rows } };
}
