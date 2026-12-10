// Формат → Сегменты (выбрана круговая или кольцевая), как у Keynote (замер s47, s48): «Метки» — имя доли и значение,
// «Формат данных значений» («Процентная» — доля от суммы), «Параметры меток» — расстояние меток от центра,
// у Keynote 30–200 % (замер s56), под ним «Линии выноски» к меткам, вынесенным за край, «Позиция сегмента» — сдвиг долей от центра и угол поворота.
// Цвета долей у Keynote — в «Цветах диаграммы», не на этой вкладке.
import type { LabelNumber } from "../../../bindings/LabelNumber";
import type { LeaderKind } from "../../../bindings/LeaderKind";
import type { NumberFormat } from "../../../bindings/NumberFormat";
import type { PieSegments } from "../../../bindings/PieSegments";
import type { SlideObject } from "../../../bindings/SlideObject";
import { seal } from "../../actions";
import { pieSegments, withPieSegments } from "../../logic/chart";
import { Checkbox, ColorWell, NumberField, Row, Section, Select, Slider } from "../controls";
import { AngleKnob } from "./AngleKnob";
import { TextField } from "./ChartAxesTab";
import { commitChart } from "./ChartTab";
import { PictureSelect } from "./PictureSelect";
import { dashOptions, lineEndOptions } from "./linePictures";

const FORMATS: { value: NumberFormat | "custom"; label: string; disabled?: boolean }[] = [
  { value: "number", label: "Число" },
  { value: "currency", label: "Валюта" },
  { value: "percent", label: "Процентная" },
  { value: "fraction", label: "Дробь" },
  { value: "scientific", label: "Научное" },
  { value: "custom", label: "Создать пользовательский формат…", disabled: true },
];

/** Вид линии выноски, как список Keynote. */
const LEADER_KINDS: { value: LeaderKind; label: string }[] = [
  { value: "straight", label: "Прямая" },
  { value: "angled", label: "Косая" },
];

/** «Тип линии» выноски у Keynote (s52): сплошная, средние тире, закругленные тире. */
const LEADER_DASHES = dashOptions.filter((o) => o.value === "solid" || o.value === "dash" || o.value === "roundDot");

export function ChartSegmentsTab({ object }: { object: SlideObject }) {
  if (object.content.type !== "chart") return null;
  const { type: _t, ...chart } = object.content;
  const seg = pieSegments(chart);
  const set = (patch: Partial<PieSegments>, label: string, key?: string) =>
    void commitChart(object.id, withPieSegments(chart, patch), label, key && `${key}:${object.id}`).then(() => seal());
  const setLeader = (patch: Partial<PieSegments["leader"]>, label: string) => set({ leader: { ...seg.leader, ...patch } }, label);
  const setLeaderStroke = (patch: Partial<PieSegments["leader"]["stroke"]>, label: string) => setLeader({ stroke: { ...seg.leader.stroke, ...patch } }, label);
  const setNumber = (patch: Partial<LabelNumber>, label: string) => set({ number: { ...seg.number, ...patch } }, label);
  const signed = seg.format === "number" || seg.format === "currency" || seg.format === "percent";
  // Ползунок пишет одной правкой: промежуточные значения сливаются по ключу.
  const slide = (field: "labelDistance" | "explode", label: string) => (v: number, final: boolean) => {
    const next = withPieSegments(chart, { [field]: v });
    void commitChart(object.id, next, label, `${field}:${object.id}`).then(() => {
      if (final) seal();
    });
  };

  return (
    <>
      <Section className="chart-series__section" title="Метки">
        <div className="insp-checks">
          <Checkbox checked={seg.names} onChange={(names) => set({ names }, "Названия точек данных")}>
            Названия точек данных
          </Checkbox>
          <Checkbox checked={seg.values} onChange={(values) => set({ values }, "Значения")}>
            Значения
          </Checkbox>
        </div>
      </Section>
      <Section className="chart-series__section" title="Формат данных значений" collapsible>
        <Select<NumberFormat | "custom">
          label="Формат данных значений"
          width="100%"
          value={seg.format}
          options={FORMATS}
          onChange={(v) => v !== "custom" && set({ format: v }, "Формат данных значений")}
        />
        {seg.format !== "fraction" ? (
          <div className="chart-axis__decimals">
            <span className="chart-axis__decimals-label">Десятичные знаки:</span>
            <NumberField
              label="Десятичные знаки значений"
              value={seg.number.decimals ?? "mixed"}
              autoText="Авто"
              mixedHint={0}
              min={0}
              max={10}
              width={52}
              onCommit={(decimals) => setNumber({ decimals }, "Десятичные знаки значений")}
              onClear={() => setNumber({ decimals: undefined }, "Десятичные знаки значений")}
            />
            {signed ? (
              <Select<"minus" | "parens">
                label="Стиль отрицательных чисел значений"
                width={60}
                value={seg.number.negativeParens ? "parens" : "minus"}
                options={[
                  { value: "minus", label: "-100" },
                  { value: "parens", label: "(100)" },
                ]}
                onChange={(k) => setNumber({ negativeParens: k === "parens" }, "Стиль отрицательных чисел значений")}
              />
            ) : null}
          </div>
        ) : null}
        {signed ? (
          <div className="chart-axis__thousands">
            <Checkbox checked={seg.number.thousands !== false} onChange={(thousands) => setNumber({ thousands }, "Разделитель тысяч значений")}>
              Разделитель тысяч
            </Checkbox>
          </div>
        ) : null}
      </Section>
      <Section className="chart-axis__affix-section">
        <div className="chart-axis__affix">
          <label className="chart-axis__cell">
            <span>Префикс</span>
            <TextField label="Префикс значений" value={seg.number.prefix ?? ""} onCommit={(prefix) => setNumber({ prefix }, "Префикс значений")} />
          </label>
          <label className="chart-axis__cell">
            <span>Суффикс</span>
            <TextField label="Суффикс значений" value={seg.number.suffix ?? ""} onCommit={(suffix) => setNumber({ suffix }, "Суффикс значений")} />
          </label>
        </div>
      </Section>
      <Section className="chart-series__section chart-segments__labels" title="Параметры меток" collapsible>
        <p className="chart-series__caption">Расстояние от центра:</p>
        <div className="insp-line insp-line--spread insp-line--center">
          <Slider label="Расстояние меток от центра" min={30} max={200} value={seg.labelDistance} onChange={slide("labelDistance", "Расстояние меток от центра")} />
          <NumberField label="Расстояние меток от центра" value={seg.labelDistance} min={30} max={200} suffix="%" width={68} onCommit={(labelDistance) => set({ labelDistance }, "Расстояние меток от центра")} />
        </div>
        <div className="insp-line insp-line--center chart-segments__leader">
          <Checkbox checked={seg.leader.show} onChange={(show) => setLeader({ show }, "Линии выноски")}>
            Линии выноски
          </Checkbox>
          <Select<LeaderKind>
            label="Вид линий выноски"
            width={79}
            value={seg.leader.kind}
            options={LEADER_KINDS}
            onChange={(kind) => setLeader({ kind }, "Линии выноски")}
          />
        </div>
        <div className="insp-line chart-segments__stroke">
          <PictureSelect label="Вид линии выноски" width={68} value={seg.leader.stroke.dash} options={LEADER_DASHES} onChange={(dash) => setLeaderStroke({ dash }, "Линии выноски")} />
          <ColorWell label="Цвет линии выноски" value={seg.leader.stroke.color} onChange={(color) => setLeaderStroke({ color }, "Линии выноски")} />
          <NumberField label="Толщина линии выноски" value={seg.leader.stroke.width} min={0.5} max={100} suffix="пт" width={68} onCommit={(width) => setLeaderStroke({ width }, "Линии выноски")} />
        </div>
        <Row label="Концы:">
          <PictureSelect label="Начало линии выноски" width={74} value={seg.leader.start} options={lineEndOptions("start")} onChange={(start) => setLeader({ start }, "Линии выноски")} />
          <PictureSelect label="Конец линии выноски" width={74} value={seg.leader.end} options={lineEndOptions("end")} onChange={(end) => setLeader({ end }, "Линии выноски")} />
        </Row>
      </Section>
      <Section className="chart-series__section chart-segments__position" title="Позиция сегмента" collapsible>
        <p className="chart-series__caption">Расстояние от центра:</p>
        <div className="insp-line insp-line--spread insp-line--center">
          <Slider label="Расстояние сегментов от центра" min={0} max={100} value={seg.explode} onChange={slide("explode", "Расстояние сегментов от центра")} />
          <NumberField label="Расстояние сегментов от центра" value={seg.explode} min={0} max={100} suffix="%" width={68} onCommit={(explode) => set({ explode }, "Расстояние сегментов от центра")} />
        </div>
        <Row label="Угол поворота:">
          {/* У Keynote (s48) ручка 20 пт по центру строки, при 0° точка справа; поворот против часовой, как и доли. */}
          <AngleKnob label="Угол поворота" angle={seg.rotation} onChange={(rotation) => set({ rotation }, "Угол поворота")} />
          <NumberField label="Угол поворота" value={seg.rotation} min={0} max={359} suffix="°" width={68} onCommit={(rotation) => set({ rotation: ((rotation % 360) + 360) % 360 }, "Угол поворота")} />
        </Row>
      </Section>
    </>
  );
}
