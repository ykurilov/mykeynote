// «Вставить › Формула › Сумма…»: формула в выбранные ячейки таблицы или под всей таблицей, одна правка.
import { currentSlide, seal, selectedObjects, updateObjects } from "./actions";
import { useEditor } from "./editorState";
import { findObject } from "./logic/arrange";
import { selectionRange } from "./logic/cellSelection";
import { applyQuickFormula, quickFormulaForWholeTable, type QuickFormula, type QuickFormulaResult } from "./logic/quickFormula";

export { QUICK_FORMULAS, type QuickFormula } from "./logic/quickFormula";

/** Выбранная таблица (ячейки в ней или таблица целиком) и что с ней сделать. */
function target(f: QuickFormula): { id: string; result: QuickFormulaResult } | null {
  const sel = useEditor.getState().activeCell;
  if (sel) {
    const slide = currentSlide();
    const o = slide ? findObject(slide.objects, sel.object) : undefined;
    if (o?.content.type !== "table") return null;
    const result = applyQuickFormula(o.content, selectionRange(o.content, sel), f);
    return result && { id: o.id, result };
  }
  const objects = selectedObjects();
  const [o] = objects;
  if (objects.length !== 1 || o.content.type !== "table") return null;
  const result = quickFormulaForWholeTable(o.content, f);
  return result && { id: o.id, result };
}

/** Ячейки или таблица не выбраны, или считать нечего — false. */
export async function insertQuickFormula(f: QuickFormula): Promise<boolean> {
  const t = target(f);
  if (!t) return false;
  const { table, selection } = t.result;
  await updateObjects((obj) => (obj.id === t.id ? { ...obj, content: { ...table, type: "table" } } : obj), { ids: [t.id], label: "Формула" });
  await seal();
  // Как Keynote: после формулы выбраны ячейки с ней (у всей таблицы — новая строка итогов).
  useEditor.setState({ activeCell: { object: t.id, row: selection.row, col: selection.col, toRow: selection.rowEnd, toCol: selection.colEnd } });
  return true;
}
