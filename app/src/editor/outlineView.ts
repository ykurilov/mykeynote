// «Вид › Структура» из документа (в историю отмены не встаёт).
import { useDocument } from "../core/store";
import { switchViewFocusingRibbon } from "./lightTableView";
import { outlineOn, withOutline, type OutlinePatch } from "./logic/outline";

export const useOutlineOn = (): boolean => useDocument((s) => outlineOn(s.documentPresentation?.view));

export function saveOutline(patch: OutlinePatch): Promise<unknown> {
  const doc = useDocument.getState();
  const current = doc.documentPresentation?.view;
  if (!current) return Promise.resolve(null);
  const next = withOutline(current, patch);
  if (JSON.stringify(next) === JSON.stringify(current)) return Promise.resolve(null);
  return doc.execute({ type: "setView", view: next });
}

/** «Вид › Структура». */
export const showOutline = (): Promise<void> => switchViewFocusingRibbon((view) => withOutline(view, { on: true }), () => saveOutline({ on: true }));
