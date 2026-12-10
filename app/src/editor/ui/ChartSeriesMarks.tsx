// Выбранная серия диаграммы на холсте, как у Keynote: маркеры на её столбцах и точках.
// Серию выбирает щелчок по выбранной диаграмме (`chartSeriesUnder` в обработчике холста), снимает — любой другой щелчок по холсту.
import { useEffect } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { useEditor } from "../editorState";
import { seriesAt, seriesHits } from "../logic/chartSeriesHits";

/** Серия выбранной диаграммы под точкой слайда или null; у повёрнутой и закреплённой — null. */
export function chartSeriesUnder(object: SlideObject, p: { x: number; y: number }): number | null {
  if (object.content.type !== "chart" || object.locked || object.frame.rotation !== 0) return null;
  const { type: _t, ...chart } = object.content;
  const f = object.frame;
  return seriesAt(chart, (p.x - f.x) / f.width, (p.y - f.y) / f.height, f.width, f.height);
}

export function ChartSeriesMarks({ object, scale }: { object: SlideObject; scale: number }) {
  const picked = useEditor((s) => s.selectedSeries);
  useEffect(() => {
    // Нажатие на холсте снимает выбор серии; обработчик холста тут же выберет новую, если щелчок по серии.
    const away = (e: PointerEvent) => {
      if (e.target instanceof Element && e.target.closest(".canvas") && useEditor.getState().selectedSeries) useEditor.setState({ selectedSeries: null });
    };
    document.addEventListener("pointerdown", away, true);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      useEditor.setState({ selectedSeries: null });
    };
  }, [object.id]);
  if (object.content.type !== "chart" || picked?.object !== object.id) return null;
  const { type: _t, ...chart } = object.content;
  const f = object.frame;
  const name = chart.series[picked.index]?.name ?? "";
  return (
    <div className="chart-series-marks" aria-label={`Выбрана серия «${name}»`}>
      {seriesHits(chart)
        .filter((hit) => hit.series === picked.index)
        .map((hit, i) => {
          const x = hit.shape === "bar" ? hit.x + hit.w / 2 : hit.x;
          const y = hit.shape === "bar" ? hit.y : hit.y;
          return <div key={i} className="chart-series-mark" style={{ left: (f.x + f.width * x) * scale, top: (f.y + f.height * y) * scale }} />;
        })}
    </div>
  );
}
