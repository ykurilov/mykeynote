// Кружки «‖» и «=» у выбранной таблицы, как в Keynote: протяжка вправо или вниз
// добавляет столбцы или строки, назад — убирает пустые с конца (текст не теряется).
import type { TableObject } from "../../bindings/TableObject";
import { deleteColumn, deleteRow, insertColumn, insertRow } from "./table";

export type GrowAxis = "columns" | "rows";

const lastSize = (t: TableObject, axis: GrowAxis) =>
  axis === "columns" ? t.columns[t.columns.length - 1] : t.rows[t.rows.length - 1 - t.footerRows]?.height ?? t.rows[t.rows.length - 1].height;

/** Сколько столбцов или строк даёт протяжка на `delta` точек слайда: шаг — размер последнего. */
export function growSteps(t: TableObject, axis: GrowAxis, delta: number): number {
  const step = lastSize(t, axis);
  return step > 0 ? Math.round(delta / step) : 0;
}

const hasText = (c: TableObject["rows"][number]["cells"][number]) => c.text.body.paragraphs.some((p) => p.runs.some((r) => r.text.length > 0));

/** Таблица после протяжки на `steps`: плюс — добавить в конец (строки — перед итогами), минус — убрать пустые с конца. */
export function growTable(t: TableObject, axis: GrowAxis, steps: number): TableObject {
  let next = t;
  if (axis === "columns") {
    for (let i = 0; i < steps; i++) next = insertColumn(next, next.columns.length);
    for (let i = 0; i > steps && next.columns.length > 1; i--) {
      const last = next.columns.length - 1;
      if (next.rows.some((r) => hasText(r.cells[last]))) break;
      next = deleteColumn(next, last);
    }
    return next;
  }
  for (let i = 0; i < steps; i++) next = insertRow(next, next.rows.length - next.footerRows);
  for (let i = 0; i > steps && next.rows.length > 1; i--) {
    const last = Math.max(next.rows.length - next.footerRows - 1, 0);
    if (next.rows[last].cells.some(hasText)) break;
    next = deleteRow(next, last);
  }
  return next;
}
