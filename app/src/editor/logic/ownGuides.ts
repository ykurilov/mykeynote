// Свои направляющие слайда, как в Keynote 14.5 (кадры k99): их тянут из линеек, переносят за линию,
// утащенную за край слайда убирают. Здесь — ярлычок при перетаскивании и новый список после него.
import type { GuideAxis } from "../../bindings/GuideAxis";
import type { SlideGuide } from "../../bindings/SlideGuide";
import { formatLength, type RulerUnits } from "./rulerUnits";

interface SlideSize {
  width: number;
  height: number;
}

/** Длина слайда поперёк направляющей: у вертикальной — ширина, у горизонтальной — высота. */
export function guideSpan(axis: GuideAxis, size: SlideSize): number {
  return axis === "vertical" ? size.width : size.height;
}

/** «y: 280 пт  25,95 %»: место в единицах линейки и доля слайда до сотых (k99). */
export function guideTipText(axis: GuideAxis, position: number, size: SlideSize, units: RulerUnits): string {
  const share = ((position / guideSpan(axis, size)) * 100).toFixed(2).replace(".", ",");
  return `${axis === "vertical" ? "x" : "y"}: ${formatLength(position, units)}  ${share} %`;
}

/** Направляющая остаётся, пока она на слайде, края включительно. */
export function guideOnSlide(axis: GuideAxis, position: number, size: SlideSize): boolean {
  return position >= 0 && position <= guideSpan(axis, size);
}

/** Перетаскивание: новая (без `index`) или своя под номером `index`. */
export interface GuideDrop {
  index?: number;
  axis: GuideAxis;
  position: number;
}

/** Список после перетаскивания; `null` — ничего не изменилось (новую не донесли до слайда, свою не сдвинули). */
export function placeGuide(list: SlideGuide[], drop: GuideDrop, size: SlideSize): SlideGuide[] | null {
  const kept = guideOnSlide(drop.axis, drop.position, size);
  if (drop.index === undefined) return kept ? [...list, { axis: drop.axis, position: drop.position }] : null;
  if (!kept) return list.filter((_, i) => i !== drop.index);
  if (list[drop.index]?.position === drop.position) return null;
  return list.map((g, i) => (i === drop.index ? { ...g, position: drop.position } : g));
}
