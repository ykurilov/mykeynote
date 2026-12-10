// Ярлычок при перетаскивании объекта, как в Keynote (замер k74, k75): тёмная плашка у курсора
// с левым верхним углом объекта в пунктах слайда. Левый край — на 16 точек экрана правее курсора,
// верхний — на 46 выше, где бы объект ни схватили. `cursor` — точка в координатах сцены (точки экрана).
import type { Point } from "../logic/geometry";
import { formatLength, type RulerUnits } from "../logic/rulerUnits";

const TIP_RIGHT_OF_CURSOR = 16;
const TIP_ABOVE_CURSOR = 46;
/** При изменении размера ярлычок у Keynote на 2 точки ниже (замер k78). */
const RESIZE_TIP_ABOVE_CURSOR = 44;

function Tip({ cursor, text, above = TIP_ABOVE_CURSOR }: { cursor: Point; text: string; above?: number }) {
  return (
    <div className="move-tip" style={{ left: `${cursor.x + TIP_RIGHT_OF_CURSOR}px`, top: `${cursor.y - above}px` }}>
      {text}
    </div>
  );
}

/** Длины — в единицах линейки из настроек (замер k87). */
export function MoveTip({ cursor, position, units = "points" }: { cursor: Point; position: Point; units?: RulerUnits }) {
  return <Tip cursor={cursor} text={`x: ${formatLength(position.x, units)}  y: ${formatLength(position.y, units)}`} />;
}

/** При изменении размера (замер k78) — тот же ярлычок на тех же отступах, с шириной и высотой объекта. */
export function ResizeTip({ cursor, size, units = "points" }: { cursor: Point; size: { width: number; height: number }; units?: RulerUnits }) {
  return <Tip cursor={cursor} above={RESIZE_TIP_ABOVE_CURSOR} text={`шир.: ${formatLength(size.width, units)};    выс.: ${formatLength(size.height, units)}`} />;
}
