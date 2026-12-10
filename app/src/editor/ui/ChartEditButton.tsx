// Кнопка «Редактировать» под выбранной диаграммой, как у Keynote: открывает окно данных.
// Замер s21: синяя кнопка по центру под диаграммой, ниже подписей категорий; у круговой и кольцевой подписей
// под рамкой нет — кнопка в 18 px под ней (замер s47).
import type { SlideObject } from "../../bindings/SlideObject";
import { isRoundChart } from "../logic/chart";
import { toggleChartData } from "./inspector/ChartDataWindow";

/** Сколько места под рамкой занимают подписи категорий (пт слайда) и зазор до кнопки (px экрана). */
const LABELS_BELOW = 64;
const GAP_PX = 14;
const ROUND_GAP_PX = 18;

export function ChartEditButton({ object, scale }: { object: SlideObject; scale: number }) {
  if (object.content.type !== "chart" || object.locked) return null;
  const f = object.frame;
  const round = isRoundChart(object.content.kind);
  const top = round ? (f.y + f.height) * scale + ROUND_GAP_PX : (f.y + f.height + LABELS_BELOW) * scale + GAP_PX;
  return (
    <button
      type="button"
      className="chart-edit-pill"
      style={{ left: (f.x + f.width / 2) * scale, top }}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={() => toggleChartData(true)}
    >
      Редактировать
    </button>
  );
}
