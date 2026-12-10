// «Список объектов»: показан ли — из вида документа (в историю отмены не встаёт).
import { useDocument } from "../core/store";

export const useObjectListShown = (): boolean => useDocument((s) => s.documentPresentation?.view?.objectListShown ?? false);

export function saveObjectListShown(shown: boolean): Promise<unknown> {
  const doc = useDocument.getState();
  const current = doc.documentPresentation?.view;
  if (!current || (current.objectListShown ?? false) === shown) return Promise.resolve(null);
  const { objectListShown: _old, ...rest } = current;
  return doc.execute({ type: "setView", view: shown ? { ...rest, objectListShown: true } : rest });
}

export const toggleObjectList = (): Promise<unknown> => saveObjectListShown(!(useDocument.getState().documentPresentation?.view?.objectListShown ?? false));
