// Лента слайдов в окне: ширина и спрятанность берутся из документа,
// а пока край тянут — из временного значения в состоянии редактора.
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { navigatorView, navigatorWidthOf } from "./logic/navigatorWidth";
import { outlineOn, outlineWidthOf } from "./logic/outline";
import { saveOutline } from "./outlineView";
import type { ViewSettings } from "../bindings/ViewSettings";

/** Ширина левой колонки: ленты миниатюр или, в «Структуре», колонки строк. */
const columnWidthOf = (view: ViewSettings | undefined): number => (outlineOn(view) ? outlineWidthOf(view) : navigatorWidthOf(view));

export function useNavigatorView(): { width: number; hidden: boolean } {
  const view = useDocument((s) => s.documentPresentation?.view);
  const drag = useEditor((s) => s.navigatorDrag);
  return drag ?? { width: columnWidthOf(view), hidden: view?.navigatorHidden ?? false };
}

/** Записать вид ленты в документ (в историю отмены не встаёт). */
export function saveNavigatorView(width: number, hidden: boolean): Promise<unknown> {
  const doc = useDocument.getState();
  const current = doc.documentPresentation?.view;
  if (!current) return Promise.resolve(null);
  if (outlineOn(current)) return saveOutline({ width, navigatorHidden: hidden });
  // Остальной вид (масштаб, заметки, список объектов) остаётся как был.
  const { navigatorWidth: _w, navigatorHidden: _h, ...rest } = current;
  const next = { ...rest, ...navigatorView(width, hidden) };
  if (navigatorWidthOf(current) === navigatorWidthOf(next) && current.navigatorHidden === next.navigatorHidden) return Promise.resolve(null);
  return doc.execute({ type: "setView", view: next });
}

export function currentNavigatorWidth(): number {
  return columnWidthOf(useDocument.getState().documentPresentation?.view);
}
