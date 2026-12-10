// Выбранная таблица и выбранные в ней ячейки — для команд таблицы, буфера и значков ячеек.
import type { SlideObject } from "../bindings/SlideObject";
import type { TableObject } from "../bindings/TableObject";
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { findObject } from "./logic/arrange";
import { selectionRange } from "./logic/cellSelection";
import { wholeTable, type CellRange } from "./logic/tableLook";

export type Target = { slide: string; object: SlideObject; table: TableObject; range: CellRange; cells: boolean };

/** Выбранная таблица и выбранные в ней ячейки (нет выбора ячеек — вся таблица). */
export function tableTarget(): Target | null {
  const s = useEditor.getState();
  const { presentation, currentSlide } = useDocument.getState();
  const slide = presentation?.slides.find((x) => x.id === currentSlide);
  const id = s.activeCell?.object ?? (s.editing?.kind === "cell" ? s.editing.object : s.selectedObjects.length === 1 ? s.selectedObjects[0] : null);
  const o = slide && id ? findObject(slide.objects, id) : undefined;
  if (!slide || !o || o.content.type !== "table" || o.locked) return null;
  const { type: _t, ...table } = o.content;
  const sel = s.activeCell?.object === o.id ? s.activeCell : s.editing?.kind === "cell" && s.editing.object === o.id ? { object: o.id, row: s.editing.row, col: s.editing.col } : null;
  return { slide: slide.id, object: o, table, range: sel ? selectionRange(table, sel) : wholeTable(table), cells: !!sel };
}
