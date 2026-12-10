// Действия с выбранными ячейками таблицы на холсте, как в Keynote:
// щелчок и протяжка по ячейкам выбранной таблицы, стрелки, Return — ввод,
// Delete — стереть текст, Esc — снова выбрана вся таблица.
import { currentSlide, seal, updateObjects } from "./actions";
import { useEditor } from "./editorState";
import { findObject } from "./logic/arrange";
import { withCellNumber } from "./logic/cellControls";
import { updateCells, type CellRange } from "./logic/tableLook";
import type { MediaId } from "../bindings/MediaId";
import { cellOrigin, clearCellsText, selectionRange, stepSelection, type CellSelection } from "./logic/cellSelection";

const ed = () => useEditor.getState();

function selectedTable(sel: CellSelection | null) {
  const slide = currentSlide();
  const o = sel && slide ? findObject(slide.objects, sel.object) : undefined;
  return o?.content.type === "table" ? { object: o, table: o.content } : null;
}

/** Щелчок по ячейке выбранной таблицы; с `extend` (Shift) — до неё от первого угла. */
export function selectCell(object: string, row: number, col: number, extend: boolean) {
  const cur = ed().activeCell;
  const next: CellSelection = extend && cur?.object === object ? { ...cur, toRow: row, toCol: col } : { object, row, col };
  useEditor.setState({ selectedObjects: [object], activeCell: next, editing: null, focus: "canvas" });
}

/** Протяжка: второй угол выбора дотянули до ячейки. */
export function dragCellsTo(row: number, col: number) {
  const cur = ed().activeCell;
  if (!cur || ((cur.toRow ?? cur.row) === row && (cur.toCol ?? cur.col) === col)) return;
  useEditor.setState({ activeCell: { ...cur, toRow: row, toCol: col } });
}

/** Стрелка по выбранным ячейкам. Возвращает false, если ячейки не выбраны. */
export function stepCells(dRow: number, dCol: number, extend: boolean): boolean {
  const cur = ed().activeCell;
  const t = selectedTable(cur);
  if (!cur || !t) return false;
  useEditor.setState({ activeCell: stepSelection(t.table, cur, dRow, dCol, extend) });
  return true;
}

/** Return: ввод текста в ячейке, где начат выбор. */
export function editActiveCell(): boolean {
  const cur = ed().activeCell;
  const t = selectedTable(cur);
  if (!cur || !t) return false;
  const at = cellOrigin(t.table, cur.row, cur.col);
  useEditor.setState({ editing: { kind: "cell", object: cur.object, row: at.row, col: at.col }, activeCell: null });
  return true;
}

/** «=» у выбранной ячейки: редактор формулы, как в Keynote. */
export function startCellFormula(): boolean {
  const cur = ed().activeCell;
  const t = selectedTable(cur);
  if (!cur || !t) return false;
  const at = cellOrigin(t.table, cur.row, cur.col);
  useEditor.setState({ editing: { kind: "cell", object: cur.object, row: at.row, col: at.col, formula: true }, activeCell: null });
  return true;
}

/** Ввод в ячейке закончен (Esc) — ячейка остаётся выбранной, как в Keynote.
 *  Если ввод уже снял щелчок по холсту, выбор решает этот щелчок. */
export function cellEditingDone(object: string, row: number, col: number) {
  const e = ed().editing;
  if (e?.kind !== "cell" || e.object !== object || e.row !== row || e.col !== col) return;
  useEditor.setState({ editing: null, activeCell: { object, row, col } });
}

/** Esc: как в Keynote, снимает выбор ячеек вместе с таблицей. */
export function leaveCells(): boolean {
  if (!ed().activeCell) return false;
  useEditor.setState({ activeCell: null, selectedObjects: [] });
  return true;
}

/** Delete: стереть текст выбранных ячеек (таблица остаётся). */
export async function clearSelectedCells(label = "удаление"): Promise<boolean> {
  const cur = ed().activeCell;
  const t = selectedTable(cur);
  if (!cur || !t) return false;
  const range = selectionRange(t.table, cur);
  const { type: _t, ...table } = t.table;
  await updateObjects((o) => ({ ...o, content: { type: "table", ...clearCellsText(table, range) } }), { ids: [cur.object], label });
  await seal();
  return true;
}

let numberSeq = 0;

/** Ползунок или стрелка степпера в ячейке: новое число в выбранную ячейку.
 *  Протяжка ползунка — один шаг отмены: промежуточные значения сливаются, `final` закрывает шаг. */
export async function setActiveCellNumber(value: number, final: boolean): Promise<boolean> {
  const cur = ed().activeCell;
  const t = selectedTable(cur);
  if (!cur || !t) return false;
  const range = selectionRange(t.table, cur);
  const { type: _t, ...table } = t.table;
  await updateObjects((o) => ({ ...o, content: { type: "table", ...withCellNumber(table, range, value) } }), {
    ids: [cur.object],
    label: "изменение значения ячейки",
    coalesceKey: `cell-number:${cur.object}:${numberSeq}`,
  });
  if (final) {
    numberSeq++;
    await seal();
  }
  return true;
}

/** Картинку вставили или бросили на выбранные ячейки: как в Keynote, она становится
 *  их заливкой «Вместить» (замер Keynote 01.12). Ячейки не выбраны — false, картинка идёт на слайд. */
export async function fillSelectedCellsWithImage(media: MediaId): Promise<boolean> {
  const cur = ed().activeCell;
  const t = selectedTable(cur);
  if (!cur || !t) return false;
  await fillCellsWithImage(cur.object, selectionRange(t.table, cur), media);
  useEditor.setState({ selectedObjects: [cur.object], activeCell: cur, editing: null });
  return true;
}

/** Картинка — заливкой «Вместить» ячеек `range` таблицы `object`. Одна правка. */
export async function fillCellsWithImage(object: string, range: CellRange, media: MediaId): Promise<void> {
  const fill = { type: "image" as const, media, fit: "contain" as const };
  await updateObjects(
    (o) => {
      if (o.content.type !== "table") return o;
      const { type: _t, ...table } = o.content;
      return { ...o, content: { type: "table", ...updateCells(table, range, (c) => ({ ...c, fill })) } };
    },
    { ids: [object], label: "Заливка ячейки" },
  );
  await seal();
}
