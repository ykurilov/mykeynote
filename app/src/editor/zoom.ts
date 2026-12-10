// Масштаб холста окна: берётся из документа (вид окна), меняется меню
// «Масштаб», кнопкой панели и клавишами ⌘> ⌘< ⌘0 ⌥⌘0, как у Keynote.
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { ZOOM_STEPS, zoomStep } from "./logic/viewport";
import { withZoom, zoomOf, type Zoom } from "./logic/zoomView";

export { ZOOM_STEPS };

export function useZoom(): Zoom {
  return zoomOf(useDocument((s) => s.documentPresentation?.view));
}

/** Записать масштаб в документ (в историю отмены не встаёт). */
export function setZoom(zoom: Zoom): Promise<unknown> {
  const doc = useDocument.getState();
  const view = doc.documentPresentation?.view;
  if (!view || zoomOf(view) === zoom) return Promise.resolve(null);
  return doc.execute({ type: "setView", view: withZoom(view, zoom) });
}

/** ⌘> / ⌘<: следующий шаг списка от масштаба, с которым слайд показан сейчас. */
export function stepZoom(dir: 1 | -1): Promise<unknown> {
  return setZoom(zoomStep(useEditor.getState().viewZoom, dir));
}
