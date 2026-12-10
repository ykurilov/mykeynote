// Команды «Формат › Таблица» и меню выбранных ячеек, как в Keynote: строки и
// столбцы рядом с выбором, удаление выбранных, объединение, выравнивание размеров.
// Работают по выбранным ячейкам; без выбора ячеек — по всей таблице, где это имеет смысл.
import { message } from "@tauri-apps/plugin-dialog";
import type { TableCell } from "../bindings/TableCell";
import type { TableObject } from "../bindings/TableObject";
import { currentSlide, execute, measureCellText, measureText, seal } from "./actions";
import { useEditor } from "./editorState";
import { findObject } from "./logic/arrange";
import { cellPlainText, deleteColumn, deleteRow, insertColumn, insertRow, tableSize } from "./logic/table";
import { cellsIn, commonOf, setHeaderCount, updateCells, type CellRange, type HeaderPart } from "./logic/tableLook";
import { selectInTable, type TableSelectKind } from "./logic/tableSelect";
import { cellsOfRange, type ClipSlot, parseTableText, pasteCells, plainCells, tableAsTextFitted, tableTextOfRange, withoutCoveredEdges } from "./logic/tableClipboard";
import { canMerge, canUnmerge, mergeCells, unmergeCells } from "./logic/tableMerge";
import { distributeColumns, distributeRows } from "./logic/tableResize";
import { fitColumnWidths, fitRowHeights, growRowsToText } from "./logic/tableFit";
import { addHeaderRowAbove, addHeaderRowBelow, canAddHeaderRowAbove, canAddHeaderRowBelow, canConvertToHeaderRow, convertToHeaderRow, keepTableHeight } from "./logic/tableHeaderRows";
import type { RulerAxis, RulerMenuState } from "./logic/rulerMenu";
import { canSortRows, sortRows } from "./logic/tableSort";
import { moveColumns, moveRows } from "./logic/tableMove";
import { extractLines, insertLinesInto } from "./logic/tableExtract";
import { newObjectId } from "./logic/objects";
import type { Point } from "./logic/geometry";
import { autofill, type AutofillDirection } from "./logic/tableAutofill";
import { tableMenuLabel, type TableMenuCommand } from "./logic/tableMenu";
import { cachedTableValues } from "./tableValues";
import { editorApi } from "./editorApi";
import { useDocument } from "../core/store";
import { withTitle } from "./logic/objectLabels";
import { tableTarget, type Target } from "./tableTarget";

export { tableTarget };

async function commit(t: Target, changed: TableObject, label: string, select?: CellRange | null) {
  // Как в Keynote, текст не вылезает из ячеек: строки дорастают (после объединения, вставки).
  const next = await growRowsToText(changed, (x, w) => measureCellText(x, w).catch(() => 0));
  // Пока шёл замер, таблицу могли поменять (агент, отмена): старой копией её не затираем.
  // Сравнение по содержимому: тот же слайд, заново пришедший из Rust, — не изменение.
  const now = findObject(currentSlide()?.objects ?? [], t.object.id);
  if (!now || !sameContent(now, t.object)) return;
  const size = tableSize(next);
  const object = { ...t.object, frame: { ...t.object.frame, width: size.width, height: size.height }, content: { type: "table" as const, ...next } };
  await execute({ type: "batch", label, commands: [{ type: "updateObjects", slide: t.slide, objects: [object] }] });
  await seal();
  if (select !== undefined)
    useEditor.setState({ editing: null, activeCell: select ? { object: t.object.id, row: select.row, col: select.col, toRow: select.rowEnd, toCol: select.colEnd } : null });
}

/** Значения ячеек для сортировки: формулы сортируются по результату, как в Keynote. */
async function valuesForSort(t: Target): Promise<string[][] | null> {
  if (!t.table.rows.some((r) => r.cells.some((c) => cellPlainText(c).startsWith("=")))) return null;
  const ready = cachedTableValues(t.table);
  if (ready) return ready;
  const doc = useDocument.getState().doc ?? undefined;
  return editorApi.tableValues(t.table, doc, t.object.id).then((v) => v.values, () => null);
}

/** Одинаковые данные, порядок ключей не важен. */
function sameContent(a: unknown, b: unknown): boolean {
  if (a === b) return true;
  if (typeof a !== "object" || typeof b !== "object" || a === null || b === null || Array.isArray(a) !== Array.isArray(b)) return false;
  const ka = Object.keys(a).filter((k) => (a as Record<string, unknown>)[k] !== undefined);
  const kb = Object.keys(b).filter((k) => (b as Record<string, unknown>)[k] !== undefined);
  return ka.length === kb.length && ka.every((k) => sameContent((a as Record<string, unknown>)[k], (b as Record<string, unknown>)[k]));
}

const times = <T>(n: number, f: (x: T) => T, x: T): T => (n > 0 ? times(n - 1, f, f(x)) : x);
const span = (a: number, b: number) => Array.from({ length: b - a + 1 }, (_, i) => a + i);

export type TableCommand = TableMenuCommand;

/** Жёлтую точку выбранных ячеек протянули на `count` строк вниз или столбцов вправо:
 *  ячейки дальше заполняются по ряду, выбранными остаются исходные и заполненные. */
export async function autofillCells(dir: AutofillDirection, count: number): Promise<void> {
  const t = tableTarget();
  if (!t || !t.cells || count <= 0) return;
  const n = dir === "down" ? Math.min(count, t.table.rows.length - 1 - t.range.rowEnd) : Math.min(count, t.table.columns.length - 1 - t.range.colEnd);
  if (n <= 0) return;
  const changed = autofill(t.table, t.range, dir, count);
  // Ячейки на месте, а заполнять было что, — значит, на пути объединённые ячейки.
  if (changed === t.table) {
    await message("Автозаполнение не работает, когда на пути объединённые ячейки. Разъедините их и повторите.", { title: "MyKeynote", kind: "info" });
    return;
  }
  const area = dir === "down" ? { ...t.range, rowEnd: t.range.rowEnd + n } : { ...t.range, colEnd: t.range.colEnd + n };
  await commit(t, changed, "Автозаполнение", area);
}

/** Можно ли выполнить команду сейчас (для серых пунктов меню). */
export function canRunTableCommand(cmd: TableCommand, t = tableTarget()): boolean {
  if (!t) return false;
  switch (cmd) {
    case "merge":
      return t.cells && canMerge(t.table, t.range);
    case "unmerge":
      return t.cells && canUnmerge(t.table, t.range);
    case "deleteRows":
      return t.cells && t.range.rowEnd - t.range.row + 1 < t.table.rows.length;
    case "deleteColumns":
      return t.cells && t.range.colEnd - t.range.col + 1 < t.table.columns.length;
    case "distributeRows":
      return t.range.rowEnd > t.range.row;
    case "distributeColumns":
      return t.range.colEnd > t.range.col;
    case "sortAscending":
    case "sortDescending":
      return t.cells && canSortRows(t.table);
    case "toText":
      return true;
    default:
      return t.cells;
  }
}

export async function runTableCommand(cmd: TableCommand, sortCol?: number): Promise<void> {
  const t = tableTarget();
  if (!t || !canRunTableCommand(cmd, t)) return;
  const { table, range: r } = t;
  const by = sortCol ?? r.col;
  const label = tableMenuLabel(cmd, table, r, by);
  const [nRows, nCols] = [r.rowEnd - r.row + 1, r.colEnd - r.col + 1];
  switch (cmd) {
    // Как в Keynote: добавляется столько строк (столбцов), сколько выбрано.
    case "addRowAbove":
      return commit(t, times(nRows, (x) => insertRow(x, r.row), table), label, { ...r, rowEnd: r.row + nRows - 1 });
    case "addRowBelow":
      return commit(t, times(nRows, (x) => insertRow(x, r.rowEnd + 1), table), label, { ...r, row: r.rowEnd + 1, rowEnd: r.rowEnd + nRows });
    case "addColumnBefore":
      return commit(t, times(nCols, (x) => insertColumn(x, r.col), table), label, { ...r, colEnd: r.col + nCols - 1 });
    case "addColumnAfter":
      return commit(t, times(nCols, (x) => insertColumn(x, r.colEnd + 1), table), label, { ...r, col: r.colEnd + 1, colEnd: r.colEnd + nCols });
    case "deleteRows": {
      let next = table;
      for (let i = r.rowEnd; i >= r.row; i--) next = deleteRow(next, i);
      return commit(t, next, r.rowEnd > r.row ? "удаление строк" : "удаление строки", null);
    }
    case "deleteColumns": {
      let next = table;
      for (let i = r.colEnd; i >= r.col; i--) next = deleteColumn(next, i);
      return commit(t, next, r.colEnd > r.col ? "удаление столбцов" : "удаление столбца", null);
    }
    case "merge":
      return commit(t, mergeCells(table, r), "объединение ячеек", r);
    case "unmerge":
      return commit(t, unmergeCells(table, r), "разъединение ячеек", r);
    case "distributeRows":
      return commit(t, distributeRows(table, span(r.row, r.rowEnd)), "выравнивание высоты строк");
    case "distributeColumns":
      return commit(t, distributeColumns(table, span(r.col, r.colEnd)), "выравнивание ширины столбцов");
    case "sortAscending":
    case "sortDescending": {
      const values = await valuesForSort(t);
      const descending = cmd === "sortDescending";
      const language = useDocument.getState().presentation?.locale?.language ?? navigator.language;
      return commit(t, sortRows(table, by, descending, values, language), descending ? "сортировку по убыванию" : "сортировку по возрастанию");
    }
    case "toText": {
      const text = await tableAsTextFitted(t.object, (x, w) => measureText(x, w).catch(() => 0));
      await execute({ type: "batch", label: "преобразование в текст", commands: [{ type: "updateObjects", slide: t.slide, objects: [text] }] });
      await seal();
      useEditor.setState({ editing: null, activeCell: null, selectedObjects: [t.object.id] });
      return;
    }
  }
}

/** Протяжка номера строки (буквы столбца): выбранные строки (столбцы) встают перед `to`
 *  (номер до переноса) и остаются выбранными. */
export async function moveSelectedLines(axis: RulerAxis, to: number): Promise<void> {
  const t = tableTarget();
  if (!t) return;
  const { table, range: r } = t;
  const [from, count] = axis === "rows" ? [r.row, r.rowEnd - r.row + 1] : [r.col, r.colEnd - r.col + 1];
  const next = axis === "rows" ? moveRows(table, from, count, to) : moveColumns(table, from, count, to);
  if (!next) return;
  const at = to > from ? to - count : to;
  const label = axis === "rows" ? (count > 1 ? "перемещение строк" : "перемещение строки") : count > 1 ? "перемещение столбцов" : "перемещение столбца";
  return commit(t, next, label, axis === "rows" ? { ...r, row: at, rowEnd: at + count - 1 } : { ...r, col: at, colEnd: at + count - 1 });
}

/** Выбранные строки (столбцы), вытянутые за таблицу, — новая таблица с левым верхним углом в `at`
 *  (точки слайда), как в Keynote: строки уходят из таблицы, новая таблица выбрана. Один шаг отмены.
 *  Таблица в группе, все строки или разрез объединённой ячейки — ничего не делает. */
export async function extractSelectedLines(axis: RulerAxis, at: Point, into?: { object: string; at: number }): Promise<void> {
  const t = tableTarget();
  if (!t || !(currentSlide()?.objects ?? []).some((o) => o.id === t.object.id)) return;
  const { table, range: r } = t;
  // Повёрнутая таблица старого файла — без линеек, тянуть строки нечем; не выносим и так.
  if (t.object.frame.rotation !== 0) return;
  const [from, count] = axis === "rows" ? [r.row, r.rowEnd - r.row + 1] : [r.col, r.colEnd - r.col + 1];
  const out = extractLines(table, axis, from, count);
  if (!out) return;
  const restSize = tableSize(out.rest);
  const pieceSize = tableSize(out.piece);
  const rest = { ...t.object, frame: { ...t.object.frame, width: restSize.width, height: restSize.height }, content: { type: "table" as const, ...out.rest } };
  const label = axis === "rows" ? (count > 1 ? "перемещение строк" : "перемещение строки") : count > 1 ? "перемещение столбцов" : "перемещение столбца";
  if (into) {
    // Отпущены на другую таблицу — встают в неё (как в Keynote); одна правка обеих таблиц.
    const host = (currentSlide()?.objects ?? []).find((o) => o.id === into.object);
    if (!host || host.id === t.object.id || host.content.type !== "table" || host.frame.rotation !== 0) return;
    const joined = insertLinesInto(host.content, out.piece, axis, into.at);
    if (!joined) return;
    const size = tableSize(joined);
    const target = { ...host, frame: { ...host.frame, width: size.width, height: size.height }, content: { type: "table" as const, ...joined } };
    // Ядро не приняло (ошибку покажет store) — выбор прежний: строк, которых в таблице нет, не выбираем.
    if (!(await execute({ type: "batch", label, commands: [{ type: "updateObjects", slide: t.slide, objects: [rest, target] }] }))) return;
    await seal();
    const [row, col, toRow, toCol] =
      axis === "rows" ? [into.at, 0, into.at + count - 1, joined.columns.length - 1] : [0, into.at, joined.rows.length - 1, into.at + count - 1];
    useEditor.setState({ editing: null, selectedObjects: [host.id], activeCell: { object: host.id, row, col, toRow, toCol } });
    return;
  }
  const piece = {
    ...t.object,
    id: newObjectId(),
    name: undefined,
    title: undefined,
    caption: undefined,
    placeholder: undefined,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    frame: { x: at.x, y: at.y, width: pieceSize.width, height: pieceSize.height, rotation: 0 },
    content: { type: "table" as const, ...out.piece },
  };
  // Новая таблица — поверх всех, последней: имена «Таблица N» других таблиц (по месту) не меняются.
  const done = await execute({
    type: "batch",
    label,
    commands: [
      { type: "updateObjects", slide: t.slide, objects: [rest] },
      { type: "insertObjects", slide: t.slide, objects: [piece] },
    ],
  });
  if (!done) return;
  await seal();
  useEditor.setState({ editing: null, activeCell: null, selectedObjects: [piece.id] });
}

/** Пункты меню выбранных ячеек в порядке Keynote; подписи — `tableMenuLabel` по выбору. */
export const TABLE_MENU: (TableCommand | "separator")[] = [
  "addRowAbove",
  "addRowBelow",
  "separator",
  "addColumnBefore",
  "addColumnAfter",
  "separator",
  "deleteRows",
  "deleteColumns",
  "separator",
  "sortAscending",
  "sortDescending",
  "separator",
  "merge",
  "unmerge",
];

/** Меню стрелки у буквы столбца и у номера строки: что сейчас можно (для серых пунктов). */
export function rulerMenuState(axis: RulerAxis, t: Target, canPaste: boolean, sortCol?: number): RulerMenuState {
  const { table, range: r } = t;
  const col = sortCol ?? r.col;
  const bodyCells = cellsIn(table, { row: table.headerRows, rowEnd: table.rows.length - table.footerRows - 1, col, colEnd: col });
  return {
    many: axis === "columns" ? r.colEnd > r.col : r.rowEnd > r.row,
    canSort: canSortRows(table) && bodyCells.some((p) => cellPlainText(p.cell).trim() !== ""),
    canRemove: axis === "columns" ? r.colEnd - r.col + 1 < table.columns.length : r.rowEnd - r.row + 1 < table.rows.length,
    canAddHeaderRowAbove: r.rowEnd === r.row && canAddHeaderRowAbove(table, r.row),
    canConvertToHeaderRow: r.rowEnd === r.row && canConvertToHeaderRow(table, r.row),
    canAddHeaderRowBelow: r.rowEnd === r.row && canAddHeaderRowBelow(table, r.row),
    canShowTitle: axis === "rows" && r.row === 0 && !t.object.title,
    canPaste,
    hasContent: cellsIn(table, r).some((p) => cellPlainText(p.cell).trim() !== ""),
    wrap: cellsWrapWords(t),
  };
}

/** Строки заголовков из меню номера строки для выбранной строки; выбор встаёт на новую строку заголовка. */
export async function runHeaderRowCommand(cmd: "addAbove" | "addBelow" | "convert"): Promise<void> {
  const t = tableTarget();
  if (!t) return;
  const row = t.range.row;
  const line = (at: number) => ({ row: at, rowEnd: at, col: 0, colEnd: t.table.columns.length - 1 });
  // Как в Keynote, общая высота таблицы не меняется: новая строка — по одной строке текста.
  const keepHeight = async (next: TableObject, at: number) => {
    const fitted = await fitRowHeights(next, [at], (x, w) => measureCellText(x, w).catch(() => 0));
    return keepTableHeight(next, at, fitted.rows[at].height, tableSize(t.table).height);
  };
  if (cmd === "addAbove" && canAddHeaderRowAbove(t.table, row)) return commit(t, await keepHeight(addHeaderRowAbove(t.table, row), row), "добавление строки заголовков выше", line(row));
  if (cmd === "addBelow" && canAddHeaderRowBelow(t.table, row)) return commit(t, await keepHeight(addHeaderRowBelow(t.table, row), row + 1), "добавление строки заголовков ниже", line(row + 1));
  if (cmd === "convert" && canConvertToHeaderRow(t.table, row)) return commit(t, convertToHeaderRow(t.table, row), "преобразование в строку заголовков", line(row));
}

/** «Показать заголовок таблицы» из меню верхней строки — как флажок «Заголовок» в инспекторе. */
export async function showTableTitle(): Promise<void> {
  const t = tableTarget();
  if (!t || t.object.title) return;
  await execute({ type: "batch", label: "показ заголовка", commands: [{ type: "updateObjects", slide: t.slide, objects: [withTitle(t.object, true)] }] });
}

/** «Подогнать ширину (высоту) под размер содержимого» для выбранных столбцов (строк). */
export async function fitSelectedToContent(axis: RulerAxis): Promise<void> {
  const t = tableTarget();
  if (!t) return;
  const measure = (x: Parameters<typeof measureCellText>[0], w: number) => measureCellText(x, w).catch(() => 0);
  const next = axis === "columns" ? await fitColumnWidths(t.table, span(t.range.col, t.range.colEnd), measure) : await fitRowHeights(t.table, span(t.range.row, t.range.rowEnd), measure);
  return commit(t, next, axis === "columns" ? "подгонку ширины" : "подгонку высоты");
}

/** «Формат › Таблица › Строки (столбцы) заголовков, Строки итогов» — число из подменю. */
export async function setTableHeaderCount(part: HeaderPart, n: number): Promise<void> {
  const t = tableTarget();
  if (!t) return;
  const next = setHeaderCount(t.table, part, n);
  if (next[part] === t.table[part]) return;
  const label = part === "headerRows" ? "Строки заголовков" : part === "headerColumns" ? "Столбцы заголовков" : "Строки итогов";
  return commit(t, next, label, t.cells ? t.range : undefined);
}

/** «Формат › Таблица › Выбрать»: новый выбор ячеек; значения нет — выбор прежний. */
export function selectTableCells(kind: TableSelectKind): void {
  const t = tableTarget();
  if (!t || !t.cells) return;
  const r = selectInTable(t.table, t.range, kind);
  if (r) useEditor.setState({ editing: null, selectedObjects: [t.object.id], activeCell: { object: t.object.id, row: r.row, col: r.col, toRow: r.rowEnd, toCol: r.colEnd } });
}

/** Подпись пункта меню ячеек для текущего выбора. */
export const tableCommandLabel = (cmd: TableCommand, t = tableTarget(), sortCol?: number) => (t ? tableMenuLabel(cmd, t.table, t.range, sortCol) : cmd);

// ---------- Буфер обмена выбранных ячеек

export const CELLS_CLIP_FORMAT = "mykeynote/cells@1";
type CellsClip = { format: typeof CELLS_CLIP_FORMAT; cells: (TableCell | null)[][] };

/** Выбранные ячейки: свой буфер (ячейки с видом) и текст (табуляция и переводы строк). Не выбраны — null. */
export function copyCells(): { own: string; text: string } | null {
  const t = tableTarget();
  if (!t || !t.cells || useEditor.getState().editing) return null;
  const clip: CellsClip = { format: CELLS_CLIP_FORMAT, cells: cellsOfRange(t.table, t.range) };
  return { own: JSON.stringify(clip), text: tableTextOfRange(t.table, t.range, cachedTableValues(t.table)) };
}

/** Ячейки из буфера: свои (с видом) или строки текста. */
export function clipCells(source: string): ClipSlot[][] | null {
  try {
    const v = JSON.parse(source);
    if (v?.format === CELLS_CLIP_FORMAT && Array.isArray(v.cells)) return v.cells as ClipSlot[][];
  } catch {
    // не JSON — текст
  }
  return null;
}

/** Вставка в выбранные ячейки. Нет выбранных ячеек — false (вставка идёт как обычно). */
export async function pasteIntoCells(source: string, matchStyle = false): Promise<boolean> {
  const t = tableTarget();
  if (!t || !t.cells) return false;
  const parsed = clipCells(source) ?? parseTableText(source) ?? [[source.replace(/\r\n?/g, "\n").replace(/\n$/, "")]];
  const data = matchStyle ? plainCells(parsed) : withoutCoveredEdges(parsed);
  const next = pasteCells(t.table, { row: t.range.row, col: t.range.col }, data);
  const rows = data.length;
  const cols = Math.max(...data.map((r) => r.length));
  await commit(t, next, "вставку", { row: t.range.row, col: t.range.col, rowEnd: t.range.row + rows - 1, colEnd: t.range.col + cols - 1 });
  return true;
}

// ---------- Перенос по словам

/** Все выбранные ячейки переносят слова («✓ Переносить по словам» в меню ячеек). */
export const cellsWrapWords = (t: Target) => commonOf(cellsIn(t.table, t.range).map((p) => p.cell), (c) => !c.noWrap) === true;

/** Включить или выключить перенос по словам у выбранных ячеек. */
export async function setCellsWrapWords(on: boolean) {
  const t = tableTarget();
  if (!t) return;
  await commit(t, updateCells(t.table, t.range, (c) => ({ ...c, noWrap: on ? undefined : true })), "Перенос текста в ячейке");
}
