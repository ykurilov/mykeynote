// Формат → Базовая линия (выбрана базовая линия на диаграмме), 1:1 по замеру Keynote 14.5:
// раздел вида линии («Показать название:», «Показать значение:»), раздел «Обводка»
// (тип линии, цвет, толщина — по умолчанию чёрная 1,75 пт), флажок «Тень».
import type { ReferenceLine } from "../../../bindings/ReferenceLine";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { Stroke } from "../../../bindings/Stroke";
import { seal } from "../../actions";
import { chartAxes, REFERENCE_KINDS, referenceValue, withReferenceLines } from "../../logic/chart";
import { Checkbox, ColorWell, NumberField, Section } from "../controls";
import { TextField } from "./ChartAxesTab";
import { commitChart } from "./ChartTab";
import { PictureSelect } from "./PictureSelect";
import { dashOptions } from "./linePictures";

/** Вид базовой линии по умолчанию в Keynote 14.5: чёрная сплошная 1,75 пт. */
export const DEFAULT_REF_LINE_STROKE: Stroke = { color: "#000000", width: 1.75, dash: "solid" };

/** «Тип линии» базовой линии, как у линий диаграммы Keynote: сплошная, средние и закругленные тире. */
const REF_LINE_DASHES = dashOptions.filter((o) => o.value === "solid" || o.value === "dash" || o.value === "roundDot");

export function ChartRefLineTab({ object, index }: { object: SlideObject; index: number }) {
  if (object.content.type !== "chart") return null;
  const { type: _t, ...chart } = object.content;
  const lines = chartAxes(chart).value.referenceLines ?? [];
  const line = lines[index];
  if (!line) return null;

  const stroke: Stroke = line.stroke ?? DEFAULT_REF_LINE_STROKE;
  const dashList = REF_LINE_DASHES.some((o) => o.value === stroke.dash)
    ? REF_LINE_DASHES
    : [...REF_LINE_DASHES, ...dashOptions.filter((o) => o.value === stroke.dash)];
  const kindLabel = REFERENCE_KINDS.find((k) => k.value === line.kind)?.label ?? line.name;
  const at = referenceValue(chart, line);

  const patch = (p: Partial<ReferenceLine>, label: string, coalesceKey?: string) => {
    const next = lines.map((x, k) => (k === index ? { ...x, ...p } : x));
    const req = commitChart(object.id, withReferenceLines(chart, next), label, coalesceKey);
    if (!coalesceKey) void req.then(() => seal());
  };
  const setStroke = (p: Partial<Stroke>, label: string, coalesceKey?: string) =>
    patch({ stroke: { ...stroke, ...p } }, label, coalesceKey);

  return (
    <>
      <Section title={kindLabel} className="chart-ref-tab__head">
        <div className="chart-ref__row">
          <Checkbox checked={line.showName} onChange={(showName) => patch({ showName }, "Показать название")}>
            Показать название:
          </Checkbox>
          <TextField label="Название базовой линии" value={line.name} onCommit={(name) => patch({ name }, "Название базовой линии")} />
        </div>
        <div className="chart-ref__row">
          <Checkbox checked={line.showValue} onChange={(showValue) => patch({ showValue }, "Показать значение")}>
            Показать значение:
          </Checkbox>
          {line.kind === "custom" ? (
            <NumberField label="Значение базовой линии" value={line.value} onCommit={(value) => patch({ value }, "Значение базовой линии")} />
          ) : (
            <input
              className="text-input chart-axis__text"
              aria-label="Значение базовой линии"
              disabled
              value={at === null ? "" : String(Math.round(at * 100) / 100).replace(".", ",")}
            />
          )}
        </div>
      </Section>

      <Section title="Обводка" className="chart-ref-tab__stroke">
        <div className="insp-line chart-ref-tab__stroke-row">
          <PictureSelect
            label="Тип линии"
            width={68}
            value={stroke.dash}
            options={dashList}
            onChange={(dash) => setStroke({ dash }, "Тип базовой линии")}
          />
          <ColorWell
            label="Цвет базовой линии"
            value={stroke.color}
            onChange={(color) => setStroke({ color }, "Цвет базовой линии", `refLineColor:${object.id}:${index}`)}
          />
          <NumberField
            label="Толщина базовой линии"
            value={stroke.width}
            suffix="пт"
            min={0.25}
            max={100}
            step={0.25}
            width={68}
            onCommit={(width) => setStroke({ width }, "Толщина базовой линии")}
          />
        </div>
      </Section>

      <Section className="chart-ref-tab__shadow">
        <Checkbox checked={!!line.shadow} onChange={(shadow) => patch({ shadow }, "Тень базовой линии")}>
          Тень
        </Checkbox>
      </Section>
    </>
  );
}
