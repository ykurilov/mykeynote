// Ячейки таблицы и буфер обмена, как в Keynote: выбранные ячейки копируются
// текстом (табуляция между ячейками, перевод строки между строками; ячейка с
// переводом строки, табуляцией или кавычкой — в кавычках) и самими ячейками;
// вставка в выбранную ячейку раскладывает данные вправо и вниз, таблица растёт.
import type { TableCell } from "../../bindings/TableCell";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TableObject } from "../../bindings/TableObject";
import type { TableStyle } from "../../bindings/TableStyle";
import type { TextContent } from "../../bindings/TextContent";
import type { Size } from "../../bindings/Size";
import { newTableObject, plainText } from "./objects";
import { cellPlainText, insertColumn, insertRow, setCellText, toGrid, updateCell } from "./table";
import type { CellRange } from "./tableLook";
import { unmergeCells } from "./tableMerge";

/** Разобрать текст таблицы; без единой табуляции вне кавычек — не таблица. */
export function parseTableText(text: string): string[][] | null {
  const rows: string[][] = [[]];
  let cell = "";
  let tabs = 0;
  let i = 0;
  const s = text.replace(/\r\n?/g, "\n");
  while (i < s.length) {
    const ch = s[i];
    if (ch === '"' && cell === "") {
      // Ячейка в кавычках: до закрывающей, "" — кавычка.
      let j = i + 1;
      let quoted = "";
      while (j < s.length) {
        if (s[j] === '"' && s[j + 1] === '"') {
          quoted += '"';
          j += 2;
        } else if (s[j] === '"') break;
        else quoted += s[j++];
      }
      if (j < s.length && (j + 1 === s.length || s[j + 1] === "\t" || s[j + 1] === "\n")) {
        cell = quoted;
        i = j + 1;
        continue;
      }
    }
    if (ch === "\t") {
      rows[rows.length - 1].push(cell);
      cell = "";
      tabs++;
    } else if (ch === "\n") {
      rows[rows.length - 1].push(cell);
      cell = "";
      rows.push([]);
    } else cell += ch;
    i++;
  }
  rows[rows.length - 1].push(cell);
  if (rows.length > 1 && rows[rows.length - 1].length === 1 && rows[rows.length - 1][0] === "") rows.pop();
  if (!tabs) return null;
  const width = Math.max(...rows.map((r) => r.length));
  return rows.map((r) => [...r, ...new Array<string>(width - r.length).fill("")]);
}

const quote = (s: string) => (/[\t\n"]/.test(s) ? `"${s.replace(/"/g, '""')}"` : s);

/** Текст выбранных ячеек; клетки, закрытые объединённой ячейкой, — пустые. Ячейка с
 *  формулой даёт свой результат из `values` (значения ячеек по сетке), как в Keynote. */
export function tableTextOfRange(t: TableObject, r: CellRange, values?: string[][] | null): string {
  const g = toGrid(t);
  const lines: string[] = [];
  for (let row = r.row; row <= r.rowEnd; row++) {
    const cells: string[] = [];
    for (let col = r.col; col <= r.colEnd; col++) {
      const slot = g[row][col];
      const raw = "cell" in slot ? cellPlainText(slot.cell) : "";
      cells.push(quote(raw.startsWith("=") ? (values?.[row]?.[col] ?? raw) : raw));
    }
    lines.push(cells.join("\t"));
  }
  return lines.join("\n");
}

/** Клетка скопированных данных: текст, ячейка со своим видом или `null` — клетка,
 *  закрытая объединённой ячейкой из тех же данных (её место занимает объединение). */
export type ClipSlot = string | TableCell | null;

/** Копия выбранных ячеек: объединённые — целиком (`colSpan`/`rowSpan` по выбору), закрытые ими
 *  клетки — `null`; клетка, чья объединённая ячейка вне выбора, — пустая ячейка её вида. */
export function cellsOfRange(t: TableObject, r: CellRange): (TableCell | null)[][] {
  const g = toGrid(t);
  const out: (TableCell | null)[][] = [];
  const inside = ([row, col]: [number, number]) => row >= r.row && row <= r.rowEnd && col >= r.col && col <= r.colEnd;
  for (let row = r.row; row <= r.rowEnd; row++) {
    const cells: (TableCell | null)[] = [];
    for (let col = r.col; col <= r.colEnd; col++) {
      const slot = g[row][col];
      if ("cell" in slot) {
        const { cell } = slot;
        cells.push(structuredClone({ ...cell, colSpan: Math.min(Math.max(1, cell.colSpan), r.colEnd - col + 1), rowSpan: Math.min(Math.max(1, cell.rowSpan), r.rowEnd - row + 1) }));
        continue;
      }
      if (inside(slot.by)) {
        cells.push(null);
        continue;
      }
      const own = (g[slot.by[0]][slot.by[1]] as { cell: TableCell }).cell;
      const copy = structuredClone({ ...own, colSpan: 1, rowSpan: 1 });
      copy.text.body = { paragraphs: [{ runs: [{ text: "", style: own.text.body.paragraphs[0]?.runs[0]?.style ?? {} }], style: {}, level: 0 }] };
      cells.push(copy);
    }
    out.push(cells);
  }
  return out;
}

/** Данные без клеток, закрытых объединённой ячейкой, по краям: они не растят таблицу. */
export function withoutCoveredEdges<T>(data: (T | null)[][]): (T | null)[][] {
  const filled = (line: (T | null)[]) => line.reduce((n, v, i) => (v === null ? n : i + 1), 0);
  const width = Math.max(0, ...data.map(filled));
  const rows = data.map((line) => line.slice(0, width));
  while (rows.length > 1 && rows[rows.length - 1].every((v) => v === null)) rows.pop();
  return rows;
}

/** Вставить с клетки `at`: строки текста (вид ячеек сохраняется) или ячейки со своим видом.
 *  Как в Keynote, объединённая ячейка ложится одной обычной ячейкой со своим текстом;
 *  `null` — клетка не трогается. */
export function pasteCells(t: TableObject, at: { row: number; col: number }, clip: ClipSlot[][]): TableObject {
  const data = withoutCoveredEdges(clip);
  const rows = data.length;
  const cols = Math.max(0, ...data.map((r) => r.length));
  if (!rows || !cols) return t;
  let next = t;
  while (next.rows.length < at.row + rows) next = insertRow(next, next.rows.length - next.footerRows);
  while (next.columns.length < at.col + cols) next = insertColumn(next, next.columns.length);
  next = unmergeCells(next, { row: at.row, col: at.col, rowEnd: at.row + rows - 1, colEnd: at.col + cols - 1 });
  data.forEach((line, r) =>
    line.forEach((v, c) => {
      const [row, col] = [at.row + r, at.col + c];
      if (v === null) return;
      if (typeof v === "string") next = setCellText(next, row, col, v);
      else next = updateCell(next, row, col, () => structuredClone({ ...v, colSpan: 1, rowSpan: 1 }));
    }),
  );
  return next;
}

/** «Вставить в текущем стиле»: от скопированных ячеек остаётся только текст, оформление
 *  берётся у ячеек, куда вставляют. */
export function plainCells(data: ClipSlot[][]): (string | null)[][] {
  return withoutCoveredEdges(data.map((line) => line.map((v) => (v === null ? null : typeof v === "string" ? v : cellPlainText(v)))));
}

/** Новая таблица по центру слайда из данных буфера: столько строк и столбцов, сколько в данных. */
export function newTableFromData(data: ClipSlot[][], slide: Size, style?: TableStyle): SlideObject {
  const rows = Math.max(1, data.length);
  const cols = Math.max(1, ...data.map((r) => r.length));
  const blank = newTableObject(rows, cols, slide, style);
  if (blank.content.type !== "table") return blank;
  const { type: _t, ...table } = blank.content;
  const filled = pasteCells(table, { row: 0, col: 0 }, data);
  return { ...blank, content: { type: "table", ...filled } };
}

/** «Преобразовать в текст»: тот же объект (id, место, ширина) становится текстовым
 *  блоком — ячейки строки через табуляцию, строка таблицы — абзац; вид текста — как у первой ячейки тела. */
export function tableAsText(o: SlideObject): SlideObject {
  if (o.content.type !== "table") return o;
  const { type: _t, ...t } = o.content;
  const g = toGrid(t);
  const body = t.rows[Math.min(t.headerRows, t.rows.length - 1)]?.cells[0] ?? t.rows[0]?.cells[0];
  const para = body?.text.body.paragraphs[0];
  const lines = g.map((row) => row.map((slot) => ("cell" in slot ? cellPlainText(slot.cell).replace(/\s*\n\s*/g, " ") : "")).join("\t"));
  const text = plainText("textBox", lines.join("\n"));
  text.autofit = "growHeight";
  for (const p of text.body.paragraphs) {
    p.style = { ...(para?.style ?? {}) };
    p.runs = p.runs.map((r) => ({ ...r, style: { ...(para?.runs[0]?.style ?? {}) } }));
  }
  return { ...o, content: { type: "text", text, fill: { type: "none" } } };
}

/** «Преобразовать в текст» с рамкой по высоте текста, как у текстового блока. */
export async function tableAsTextFitted(o: SlideObject, measure: (text: TextContent, width: number) => Promise<number>): Promise<SlideObject> {
  const out = tableAsText(o);
  if (out.content.type !== "text") return out;
  const ins = out.content.text.insets;
  const h = await measure(out.content.text, Math.max(1, out.frame.width - ins.left - ins.right));
  return { ...out, frame: { ...out.frame, height: Math.max(20, Math.ceil(h + ins.top + ins.bottom)) } };
}
