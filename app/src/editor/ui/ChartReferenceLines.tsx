// Базовые линии выбранной диаграммы на холсте, как у Keynote: щелчок по линии выделяет её, Delete удаляет.
// Место линии — то же, что у отрисовки: область построения — вся рамка, ось значений снизу вверх (у полос — слева направо).
import { useEffect } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { seal, updateObjects } from "../actions";
import { useEditor } from "../editorState";
import { isHorizontalChart, referenceLineFraction, withReferenceLines } from "../logic/chart";

/** Толщина полосы для щелчка, px экрана. */
const HIT_PX = 10;

export function ChartReferenceLines({ object, scale }: { object: SlideObject; scale: number }) {
  const picked = useEditor((s) => s.selectedReferenceLine);
  useEffect(() => {
    // Щелчок мимо линии (кроме инспектора и его меню/палитр) снимает с неё выделение, как у Keynote.
    const away = (e: PointerEvent) => {
      if (!(e.target instanceof Element && e.target.closest(".chart-ref-hit, .inspector, .popover, .picture-menu")) && useEditor.getState().selectedReferenceLine)
        useEditor.setState({ selectedReferenceLine: null });
    };
    document.addEventListener("pointerdown", away, true);
    return () => {
      document.removeEventListener("pointerdown", away, true);
      useEditor.setState({ selectedReferenceLine: null });
    };
  }, [object.id]);
  if (object.content.type !== "chart" || object.locked) return null;
  const { type: _t, ...chart } = object.content;
  const f = object.frame;
  const horizontal = isHorizontalChart(chart.kind);
  const select = (index: number) => useEditor.setState({ selectedReferenceLine: { object: object.id, index } });
  return (
    <>
      {(chart.axes?.value.referenceLines ?? []).map((line, index) => {
        const at = referenceLineFraction(chart, line);
        if (at === null) return null;
        const selected = picked?.object === object.id && picked.index === index;
        const style = horizontal
          ? { left: (f.x + f.width * at) * scale - HIT_PX / 2, top: f.y * scale, width: HIT_PX, height: f.height * scale }
          : { left: f.x * scale, top: (f.y + f.height * (1 - at)) * scale - HIT_PX / 2, width: f.width * scale, height: HIT_PX };
        return (
          <div
            key={index}
            className={`chart-ref-hit${horizontal ? " chart-ref-hit--vertical" : ""}${selected ? " chart-ref-hit--selected" : ""}`}
            style={style}
            role="button"
            aria-label={`Базовая линия «${line.name}»`}
            aria-pressed={selected}
            onPointerDown={(e) => {
              e.stopPropagation();
              select(index);
            }}
            onClick={() => select(index)}
          >
            {selected ? (
              <>
                <span className="chart-ref-hit__handle chart-ref-hit__handle--start" aria-hidden />
                <span className="chart-ref-hit__handle chart-ref-hit__handle--end" aria-hidden />
              </>
            ) : null}
          </div>
        );
      })}
    </>
  );
}

/** Delete при выделенной базовой линии: убрать её одним шагом отмены. Нет выделенной — false. */
export async function deleteSelectedReferenceLine(): Promise<boolean> {
  const { selectedReferenceLine: ref, selectedObjects } = useEditor.getState();
  if (!ref || selectedObjects.length !== 1 || selectedObjects[0] !== ref.object) return false;
  useEditor.setState({ selectedReferenceLine: null });
  await updateObjects(
    (o) => {
      if (o.id !== ref.object || o.content.type !== "chart") return o;
      const { type: _t, ...chart } = o.content;
      const lines = (chart.axes?.value.referenceLines ?? []).filter((_, i) => i !== ref.index);
      return { ...o, content: { type: "chart", ...withReferenceLines(chart, lines) } };
    },
    { ids: [ref.object], label: "удаление базовой линии" },
  );
  seal();
  return true;
}
