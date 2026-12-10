// Таблица: строки и колонки. Рамка объекта — сумма колонок и строк.
import type { TableCell } from "../../bindings/TableCell";
import type { TableObject } from "../../bindings/TableObject";
import type { TextContent } from "../../bindings/TextContent";
import type { Point, Rect } from "./geometry";
import { shiftTableFormulas } from "./formulaRefs";

export function cellText(text = ""): TextContent {
  return {
    body: {
      paragraphs: [{ runs: [{ text, style: {} }], style: {}, level: 0 }],
    },
    role: "label",
    charStyle: {},
    // Как в новой таблице Keynote: по центру и посередине.
    // Абзацы вплотную, как в ячейке Keynote: у темы после абзаца 12 пт.
    paragraphStyle: { bullet: { type: "none" }, align: "center", spaceBefore: 0, spaceAfter: 0 },
    // Поле текста ячейки новой таблицы Keynote — 4 пт со всех сторон.
    insets: { top: 4, right: 4, bottom: 4, left: 4 },
    columns: 1,
    columnGap: 18,
    verticalAlign: "middle",
    autofit: "none",
  };
}

function emptyCellLike(cell?: TableCell): TableCell {
  return {
    text: {
      ...cellText(),
      ...(cell ? { insets: { ...cell.text.insets } } : {}),
      verticalAlign: cell?.text.verticalAlign ?? "middle",
      charStyle: { ...(cell?.text.charStyle ?? {}) },
      paragraphStyle: {
        ...(cell?.text.paragraphStyle ?? cellText().paragraphStyle),
      },
    },
    fill: cell?.fill ?? { type: "none" },
    colSpan: 1,
    rowSpan: 1,
  };
}

/** Ячейка новой таблицы: без текста и своего вида. */
export function emptyCell(): TableCell {
  return emptyCellLike();
}

export function newTable(
  rows: number,
  cols: number,
  size: { columnWidth: number; rowHeight: number },
): TableObject {
  return {
    columns: Array.from({ length: cols }, () => size.columnWidth),
    rows: Array.from({ length: rows }, () => ({
      height: size.rowHeight,
      cells: Array.from({ length: cols }, () => emptyCellLike()),
    })),
    border: { color: "#8e8e93", width: 0.5, dash: "solid" },
    headerRows: 1,
    headerColumns: 0,
    footerRows: 0,
    titleInOutline: false,
  };
}

export function tableSize(t: TableObject): { width: number; height: number } {
  return {
    width: t.columns.reduce((a, b) => a + b, 0),
    height: t.rows.reduce((a, r) => a + r.height, 0),
  };
}

// ---------- Сетка с объединёнными ячейками
// В строке таблицы ячейки, закрытые объединённой соседкой, пропущены (как в mk-model):
// ячейки встают в свободные клетки по порядку. Правки строк и столбцов идут по сетке.

/** Клетка сетки: своя ячейка (левый верхний угол объединения) или закрыта ячейкой из (`by`). */
export type GridSlot = { cell: TableCell } | { by: [number, number] };

export function toGrid(t: TableObject): GridSlot[][] {
  const rows = t.rows.length;
  const cols = t.columns.length;
  const g: (GridSlot | null)[][] = t.rows.map(() => new Array<GridSlot | null>(cols).fill(null));
  t.rows.forEach((r, row) => {
    let col = 0;
    for (const cell of r.cells) {
      while (col < cols && g[row][col]) col++;
      if (col >= cols) break;
      const colEnd = Math.min(cols, col + Math.max(1, cell.colSpan));
      const rowEnd = Math.min(rows, row + Math.max(1, cell.rowSpan));
      for (let rr = row; rr < rowEnd; rr++)
        for (let cc = col; cc < colEnd; cc++) g[rr][cc] = rr === row && cc === col ? { cell: { ...cell, colSpan: colEnd - col, rowSpan: rowEnd - row } } : { by: [row, col] };
      col = colEnd;
    }
  });
  // Клетки, на которые в строке не хватило ячеек, — пустые ячейки.
  return g.map((row) => row.map((slot) => slot ?? { cell: emptyCellLike() }));
}

export function fromGrid(t: TableObject, g: GridSlot[][], columns = t.columns, heights = t.rows.map((r) => r.height)): TableObject {
  return {
    ...t,
    columns,
    rows: g.map((row, r) => ({ height: heights[r], cells: row.flatMap((slot) => ("cell" in slot ? [slot.cell] : [])) })),
  };
}

/** Ячейка, которой принадлежит клетка сетки. */
export function ownerCell(g: GridSlot[][], row: number, col: number): TableCell | undefined {
  const slot = g[row]?.[col];
  if (!slot) return undefined;
  if ("cell" in slot) return slot.cell;
  const o = g[slot.by[0]][slot.by[1]];
  return "cell" in o ? o.cell : undefined;
}

export function insertRow(t: TableObject, index: number): TableObject {
  const g = toGrid(t);
  const likeRow = Math.min(index, t.rows.length - 1);
  g.forEach((row, r) =>
    row.forEach((slot, c) => {
      if ("cell" in slot && r < index && index < r + slot.cell.rowSpan) row[c] = { cell: { ...slot.cell, rowSpan: slot.cell.rowSpan + 1 } };
    }),
  );
  const added: GridSlot[] = t.columns.map((_, c) => {
    const at = g[index]?.[c];
    return at && "by" in at && at.by[0] < index ? { by: at.by } : { cell: emptyCellLike(ownerCell(g, likeRow, c)) };
  });
  const heights = t.rows.map((r) => r.height);
  heights.splice(index, 0, t.rows[likeRow]?.height ?? 60);
  return shiftTableFormulas(fromGrid(t, [...g.slice(0, index), added, ...g.slice(index)], t.columns, heights), { kind: "insertRow", at: index });
}

export function deleteRow(t: TableObject, index: number): TableObject {
  if (t.rows.length <= 1) return t;
  let headerRows = index < t.headerRows ? t.headerRows - 1 : t.headerRows;
  let footerRows = index >= t.rows.length - t.footerRows ? t.footerRows - 1 : t.footerRows;
  // Удалили последнюю строку тела — как Keynote (замер 02.12), строк заголовков становится меньше
  // и тело снова есть; итоги — если заголовков уже нет. То же в модели (`delete_row`).
  while (headerRows + footerRows >= t.rows.length - 1 && headerRows + footerRows > 0) {
    if (headerRows > 0) headerRows--;
    else footerRows--;
  }
  const g = toGrid(t);
  g.forEach((row, r) =>
    row.forEach((slot, c) => {
      if (!("cell" in slot) || slot.cell.rowSpan < 2 || index < r || index >= r + slot.cell.rowSpan) return;
      const cell = { ...slot.cell, rowSpan: slot.cell.rowSpan - 1 };
      // Удаляют первую строку объединённой — ячейка встаёт на строку ниже.
      if (r === index) g[r + 1][c] = { cell };
      else row[c] = { cell };
    }),
  );
  const heights = t.rows.map((r) => r.height).filter((_, i) => i !== index);
  return shiftTableFormulas({ ...fromGrid(t, g.filter((_, i) => i !== index), t.columns, heights), headerRows, footerRows }, { kind: "deleteRow", at: index });
}

export function insertColumn(t: TableObject, index: number): TableObject {
  const likeIndex = Math.min(index, t.columns.length - 1);
  const width = t.columns[likeIndex] ?? 200;
  const g = toGrid(t);
  const next = g.map((row, r) => {
    const spanned = [...row];
    row.forEach((slot, c) => {
      if ("cell" in slot && c < index && index < c + slot.cell.colSpan) spanned[c] = { cell: { ...slot.cell, colSpan: slot.cell.colSpan + 1 } };
    });
    const at = row[index];
    const added: GridSlot = at && "by" in at && at.by[1] < index ? { by: at.by } : { cell: emptyCellLike(ownerCell(g, r, likeIndex)) };
    return [...spanned.slice(0, index), added, ...spanned.slice(index)];
  });
  return shiftTableFormulas(fromGrid(t, next, [...t.columns.slice(0, index), width, ...t.columns.slice(index)]), { kind: "insertColumn", at: index });
}

export function deleteColumn(t: TableObject, index: number): TableObject {
  if (t.columns.length <= 1) return t;
  const g = toGrid(t);
  const next = g.map((row) => {
    const out = [...row];
    row.forEach((slot, c) => {
      if (!("cell" in slot) || slot.cell.colSpan < 2 || index < c || index >= c + slot.cell.colSpan) return;
      const cell = { ...slot.cell, colSpan: slot.cell.colSpan - 1 };
      // Удаляют первый столбец объединённой — ячейка встаёт на столбец правее.
      if (c === index) out[c + 1] = { cell };
      else out[c] = { cell };
    });
    return out.filter((_, c) => c !== index);
  });
  return shiftTableFormulas(
    { ...fromGrid(t, next, t.columns.filter((_, i) => i !== index)), headerColumns: index < t.headerColumns ? t.headerColumns - 1 : t.headerColumns },
    { kind: "deleteColumn", at: index },
  );
}

/** Ячейка под точкой (координаты от левого верхнего угла таблицы). */
export function cellAt(
  t: TableObject,
  p: Point,
): { row: number; col: number } | null {
  if (p.x < 0 || p.y < 0) return null;
  let x = 0;
  let col = -1;
  for (let i = 0; i < t.columns.length; i++) {
    if (p.x < x + t.columns[i]) {
      col = i;
      break;
    }
    x += t.columns[i];
  }
  let y = 0;
  let row = -1;
  for (let i = 0; i < t.rows.length; i++) {
    if (p.y < y + t.rows[i].height) {
      row = i;
      break;
    }
    y += t.rows[i].height;
  }
  return row < 0 || col < 0 ? null : { row, col };
}

export function cellRect(t: TableObject, row: number, col: number): Rect {
  const x = t.columns.slice(0, col).reduce((a, b) => a + b, 0);
  const y = t.rows.slice(0, row).reduce((a, r) => a + r.height, 0);
  return { x, y, width: t.columns[col], height: t.rows[row].height };
}

/** Ячейка, начинающаяся в клетке (`row`, `col`), и её прямоугольник с учётом объединения. */
export function cellAtGrid(t: TableObject, row: number, col: number): { cell: TableCell; rect: Rect } | null {
  const slot = toGrid(t)[row]?.[col];
  if (!slot || !("cell" in slot)) return null;
  const a = cellRect(t, row, col);
  const b = cellRect(t, row + slot.cell.rowSpan - 1, col + slot.cell.colSpan - 1);
  return { cell: slot.cell, rect: { x: a.x, y: a.y, width: b.x + b.width - a.x, height: b.y + b.height - a.y } };
}

/** Растянуть колонки и строки пропорционально под новый размер рамки. */
export function scaleTable(
  t: TableObject,
  width: number,
  height: number,
): TableObject {
  const s = tableSize(t);
  const kx = s.width > 0 ? width / s.width : 1;
  const ky = s.height > 0 ? height / s.height : 1;
  const r = (n: number) => Math.round(n * 100) / 100;
  return {
    ...t,
    columns: t.columns.map((c) => r(c * kx)),
    rows: t.rows.map((row) => ({ ...row, height: r(row.height * ky) })),
  };
}

/** Правка ячейки, которой принадлежит клетка сетки (`row`, `col`). */
export function updateCell(
  t: TableObject,
  row: number,
  col: number,
  f: (c: TableCell) => TableCell,
): TableObject {
  const index = cellIndexAt(t, row, col);
  if (index === null) return t;
  return {
    ...t,
    rows: t.rows.map((r, ri) =>
      ri !== row
        ? r
        : { ...r, cells: r.cells.map((c, ci) => (ci === index ? f(c) : c)) },
    ),
  };
}

/** Номер в массиве строки `row` ячейки, начинающейся в клетке (`row`, `col`); клетка закрыта соседкой — null. */
export function cellIndexAt(t: TableObject, row: number, col: number): number | null {
  const g = toGrid(t)[row];
  if (!g || !g[col] || !("cell" in g[col])) return null;
  let index = 0;
  for (let c = 0; c < col; c++) if ("cell" in g[c]) index++;
  return index < (t.rows[row]?.cells.length ?? 0) ? index : null;
}

export function setCellText(
  t: TableObject,
  row: number,
  col: number,
  text: string,
): TableObject {
  return updateCell(t, row, col, (c) => ({
    ...c,
    text: {
      ...c.text,
      body: {
        paragraphs: text
          .split("\n")
          .map((line, i) => ({
            runs: [
              {
                text: line,
                style: c.text.body.paragraphs[i]?.runs[0]?.style ?? {},
              },
            ],
            style: c.text.body.paragraphs[i]?.style ?? {},
            level: 0,
          })),
      },
    },
  }));
}

export function cellPlainText(c: TableCell): string {
  return c.text.body.paragraphs
    .map((p) => p.runs.map((r) => r.text).join(""))
    .join("\n");
}
