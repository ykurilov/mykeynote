// Масштаб холста хранится в документе (вид окна), как у Keynote:
// 1 — точка слайда на точку экрана; нет записи — «По размеру окна».
import type { ViewSettings } from "../../bindings/ViewSettings";

export type Zoom = "fit" | number;

export function zoomOf(view: ViewSettings | undefined): Zoom {
  return view?.zoom ?? "fit";
}

/** Вид с другим масштабом; лента слайдов та же. */
export function withZoom(view: ViewSettings, zoom: Zoom): ViewSettings {
  const { zoom: _old, ...rest } = view;
  return zoom === "fit" ? rest : { ...rest, zoom };
}
