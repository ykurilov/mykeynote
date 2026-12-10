// Стрелка равного промежутка, как у Keynote (замер k76): жёлтая линия 1 пт от края соседа до края объекта,
// на концах засечки 15 пт и открытые уголки 5 пт длиной, ±3,25 пт. Размеры — в точках экрана, не слайда.
import type { Guide } from "../logic/snapping";
import { crisp } from "./GuideLine";

const TICK = 7.5;
const HEAD_LENGTH = 5;
const HEAD_HALF = 3.25;
/** У Keynote горизонтальная стрелка на 3 точки экрана выше середины общей части объектов (замеры k77, k78). */
const HORIZONTAL_LIFT = 3;
/** Стрелка согласованного размера стоит на 12 точек экрана снаружи объекта — над верхом или слева (замер k82). */
const SIZE_OUTSIDE = 12;

export function SpacingArrow({ guide, scale }: { guide: Guide; scale: number }) {
  // u — вдоль стрелки, v — поперёк; у вертикальной оси меняются местами.
  const vertical = guide.orientation === "vertical";
  const [a, b] = [guide.from, guide.to].map((v) => crisp(v * scale));
  const p = crisp(guide.position * scale) - (guide.size ? SIZE_OUTSIDE : vertical ? 0 : HORIZONTAL_LIFT);
  const at = (u: number, v: number) => (vertical ? `${v} ${u}` : `${u} ${v}`);
  const along = (u: number) => `${vertical ? "V" : "H"}${u}`;
  const across = (v: number) => `${vertical ? "H" : "V"}${v}`;
  const d = [
    `M${at(a, p)}${along(b)}`,
    `M${at(a + 0.5, p - TICK)}${across(p + TICK)}`,
    `M${at(b - 0.5, p - TICK)}${across(p + TICK)}`,
    `M${at(a + 1 + HEAD_LENGTH, p - HEAD_HALF)}L${at(a + 1, p)}L${at(a + 1 + HEAD_LENGTH, p + HEAD_HALF)}`,
    `M${at(b - 1 - HEAD_LENGTH, p - HEAD_HALF)}L${at(b - 1, p)}L${at(b - 1 - HEAD_LENGTH, p + HEAD_HALF)}`,
  ].join("");
  return <path className="spacing-arrow" d={d} />;
}
