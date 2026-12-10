// Середина видимой части слайда в точках слайда: куда Keynote ставит новый текстовый блок,
// когда слайд крупнее окна. Слайд виден целиком — это его середина.
import type { Point } from "../logic/geometry";
import type { Size } from "../../bindings/Size";

export function visibleSlideCentre(slide: Size, root: ParentNode = document): Point | undefined {
  const host = root.querySelector<HTMLElement>("main.canvas");
  const stage = host?.querySelector<HTMLElement>(".stage");
  if (!host || !stage) return undefined;
  const view = host.getBoundingClientRect();
  const s = stage.getBoundingClientRect();
  if (!s.width || !s.height) return undefined;
  const left = Math.max(view.left, s.left);
  const right = Math.min(view.right, s.right);
  const top = Math.max(view.top, s.top);
  const bottom = Math.min(view.bottom, s.bottom);
  if (right <= left || bottom <= top) return undefined;
  const k = slide.width / s.width;
  return { x: Math.round(((left + right) / 2 - s.left) * k), y: Math.round(((top + bottom) / 2 - s.top) * k) };
}
