// «Формат → Изображение»: «Маскировать фигурой» и «Сбросить маску», как в Keynote.
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";
import type { SlideObject } from "../../bindings/SlideObject";

/** Фигуры подменю «Маскировать фигурой» в порядке Keynote; `id` — хвост id пункта меню. */
export const MASK_SHAPES: { id: string; label: string; geometry: ShapeGeometry }[] = [
  { id: "rectangle", label: "Прямоугольник", geometry: { type: "rectangle" } },
  { id: "roundedRectangle", label: "Закругленный прямоугольник", geometry: { type: "roundedRectangle", cornerRadius: 15 } },
  { id: "ellipse", label: "Овал", geometry: { type: "ellipse" } },
  { id: "triangle", label: "Треугольник", geometry: { type: "triangle" } },
  { id: "rightTriangle", label: "Прямоугольный треугольник", geometry: { type: "rightTriangle" } },
  { id: "arrow", label: "Стрелка", geometry: { type: "arrow" } },
  { id: "doubleArrow", label: "Двойная стрелка", geometry: { type: "doubleArrow" } },
  { id: "diamond", label: "Ромб", geometry: { type: "diamond" } },
  { id: "quoteBubble", label: "Облачко с цитатой", geometry: { type: "quoteBubble" } },
  { id: "callout", label: "Прямоугольный комментарий", geometry: { type: "callout" } },
  { id: "star", label: "Звезда", geometry: { type: "star", points: 5, innerRatio: 0.38 } },
  { id: "polygon", label: "Многоугольник", geometry: { type: "polygon", sides: 5 } },
];

/** Картинка с маской этой фигуры; прямоугольник — обычная маска (без фигуры). */
export function withMaskShape(o: SlideObject, geometry: ShapeGeometry): SlideObject {
  if (o.content.type !== "image") return o;
  const { maskShape: _, ...rest } = o.content;
  const content = geometry.type === "rectangle" ? rest : { ...rest, maskShape: geometry };
  return o.content.crop || o.content.maskShape ? { ...o, content } : centeredMask({ ...o, content });
}

/** Сторона новой маски на целой картинке: замер Keynote 14 — 100×100 пт посередине и на картинке 400×300, и на 1600×1000 (k29, k31). */
const NEW_MASK_SIDE = 100;

/** Целая картинка: маска — квадрат посередине (не больше меньшей стороны), картинка на месте. */
function centeredMask(o: SlideObject): SlideObject {
  if (o.content.type !== "image") return o;
  const { x, y, width: w, height: h } = o.frame;
  const side = Math.min(NEW_MASK_SIDE, w, h);
  const dx = (w - side) / 2;
  const dy = (h - side) / 2;
  return {
    ...o,
    frame: { ...o.frame, x: x + dx, y: y + dy, width: side, height: side },
    content: { ...o.content, crop: { left: dx / w, right: dx / w, top: dy / h, bottom: dy / h } },
  };
}

/** «Сбросить маску»: картинка снова целиком, на прежнем месте, без фигуры-маски. */
export function withoutMask(o: SlideObject): SlideObject {
  if (o.content.type !== "image") return o;
  const { maskShape: _m, crop, ...rest } = o.content;
  if (!crop) return { ...o, content: rest };
  const width = o.frame.width / Math.max(0.01, 1 - crop.left - crop.right);
  const height = o.frame.height / Math.max(0.01, 1 - crop.top - crop.bottom);
  const frame = { ...o.frame, x: o.frame.x - crop.left * width, y: o.frame.y - crop.top * height, width, height };
  return { ...o, frame, content: rest };
}
