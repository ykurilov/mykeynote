// Формат → Серии (выбрана диаграмма): как у Keynote, «Метки значений» — числа
// у столбцов и точек со своим форматом и «Местом» (замер s43), «Линии тренда» и «Погрешности». Правки — выбранной
// на холсте серии, без выбранной — всем сериям; «Тип серии» — только у выбранной, как у Keynote.
// У рассеивания, как у Keynote (замер s32): «Метки значений» — флажки «Показать названия серий данных» и «Значения: Y»,
// «Символы данных», «Соедин. линии», «Погрешности оси X» и «оси Y». У пузырьковой — «Метки пузырьков»
// («Значения: Размер»), «Данные пузырька» (площадь или диаметр, отрицательные пузыри), тренд и погрешности X и Y.
// Круговую и кольцевую правит вкладка «Сегменты». Замер s27: «Метки значений» — список «Тип данных»,
// ниже расположение; разделы «Линии тренда» («Тип тренда») и «Погрешности».
import type { ReactNode } from "react";
import type { SeriesKind } from "../../../bindings/SeriesKind";
import type { SeriesAxis } from "../../../bindings/SeriesAxis";
import type { BubbleSize } from "../../../bindings/BubbleSize";
import type { ErrorAmount } from "../../../bindings/ErrorAmount";
import type { ErrorBars } from "../../../bindings/ErrorBars";
import type { ErrorOptions } from "../../../bindings/ErrorOptions";
import type { ChartSeries } from "../../../bindings/ChartSeries";
import type { ConnectLine } from "../../../bindings/ConnectLine";
import type { DataSymbol } from "../../../bindings/DataSymbol";
import type { LabelNumber } from "../../../bindings/LabelNumber";
import type { NumberFormat } from "../../../bindings/NumberFormat";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { TrendLine } from "../../../bindings/TrendLine";
import type { TrendOptions } from "../../../bindings/TrendOptions";
import type { ValueLabelPosition } from "../../../bindings/ValueLabelPosition";
import { seal } from "../../actions";
import { chartLook, isRoundChart, withChartLook, seriesAxisOf, seriesKindOf, seriesField, seriesLabels, withSeriesField, withSeriesLabels, type SeriesPick } from "../../logic/chart";
import { useEditor } from "../../editorState";
import { Checkbox, NumberField, Row, Section, Select } from "../controls";
import { TextField } from "./ChartAxesTab";
import { commitChart } from "./ChartTab";

const TRENDS: { value: TrendLine | "none"; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "linear", label: "Линейная" },
  { value: "logarithmic", label: "Логарифмическая" },
  { value: "polynomial", label: "Полиномиальные" },
  { value: "power", label: "Степенные" },
  { value: "exponential", label: "Экспоненциальные" },
  { value: "movingAverage", label: "Скользящие средние" },
];

/** «Использовать» у погрешностей, как у Keynote (замер s29). */
const ERROR_AMOUNTS: { value: ErrorAmount; label: string }[] = [
  { value: "fixed", label: "Общее значение" },
  { value: "percent", label: "Проценты" },
  { value: "standardDeviation", label: "Стандартное отклон." },
  { value: "standardError", label: "Стандартная ошибка" },
];

const ERROR_BARS: { value: ErrorBars | "none"; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "both", label: "Положительные и отрицательные" },
  { value: "positive", label: "Только положительные" },
  { value: "negative", label: "Только отрицательные" },
];

const SERIES_KINDS: { value: SeriesKind; label: string }[] = [
  { value: "column", label: "Столбец" },
  { value: "line", label: "Линия" },
  { value: "area", label: "Площадь" },
];

/** «Тип символа», как у Keynote (замер s32). */
const SYMBOLS: { value: DataSymbol; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "circle", label: "Кружок" },
  { value: "triangle", label: "Треугольник" },
  { value: "triangleDown", label: "Треугольник вниз" },
  { value: "square", label: "Квадрат" },
  { value: "diamond", label: "Ромб" },
  { value: "cross", label: "X" },
  { value: "plus", label: "Плюс" },
];

/** Лицо списка «Тип символа»: у Keynote в кнопке значок символа, не название (пары s47); «Нет» — текстом. */
function symbolFace(symbol: DataSymbol | "mixed" | undefined) {
  const shape: Partial<Record<DataSymbol, ReactNode>> = {
    circle: <circle cx="5" cy="5" r="4" />,
    triangle: <path d="M5 1 9 9H1Z" />,
    triangleDown: <path d="M5 9 1 1h8Z" />,
    square: <rect x="1" y="1" width="8" height="8" />,
    diamond: <path d="M5 .5 9.5 5 5 9.5.5 5Z" />,
    cross: <path d="m1.5 1.5 7 7m0-7-7 7" />,
    plus: <path d="M5 1v8M1 5h8" />,
  };
  const body = symbol && symbol !== "mixed" ? shape[symbol] : undefined;
  return body ? (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" stroke="currentColor" strokeWidth="1">
      {body}
    </svg>
  ) : undefined;
}

/** У линейной и площадной Keynote нет «x» и «+» (замер s46). */
const LINE_SYMBOLS = SYMBOLS.filter((s) => s.value !== "cross" && s.value !== "plus");

const CONNECTS: { value: ConnectLine | "none"; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "straight", label: "Прямая" },
  { value: "curved", label: "Кривая" },
];

/** «Соединит. линии» линейной: без «Нет», по умолчанию «Прямая». */
const LINE_CONNECTS = CONNECTS.filter((c): c is { value: ConnectLine; label: string } => c.value !== "none");

/** «Тип данных» меток рассеивания и пузырьков, когда «Значения» включены. */
const LABEL_FORMATS: { value: NumberFormat | "custom"; label: string; disabled?: boolean }[] = [
  { value: "number", label: "Число" },
  { value: "currency", label: "Валюта" },
  { value: "percent", label: "Процентная" },
  { value: "fraction", label: "Дробь" },
  { value: "scientific", label: "Научное" },
  { value: "custom", label: "Создать пользовательский формат…", disabled: true },
];

/** «Представлять значения размеров, используя:» пузырьковой. */
const BUBBLE_SIZES: { value: BubbleSize; label: string }[] = [
  { value: "area", label: "Область пузырька" },
  { value: "diameter", label: "Диаметр пузырька" },
];

const SERIES_AXES: { value: SeriesAxis; label: string }[] = [
  { value: "primary", label: "Y1" },
  { value: "secondary", label: "Y2" },
];

export function ChartSeriesTab({ object }: { object: SlideObject }) {
  if (object.content.type !== "chart") return null;
  const { type: _t, ...chart } = object.content;
  const round = isRoundChart(chart.kind);
  const pick = useEditor((s) => s.selectedSeries);
  const selected = pick && pick.object === object.id && pick.index < chart.series.length ? pick.index : null;
  const which: SeriesPick = selected === null ? "all" : [selected];
  const first = chart.series[selected ?? 0];
  const xy = chart.kind === "scatter" || chart.kind === "bubble";
  /** Правка выбранной серии, без выбранной — всех. */
  const each = (f: (s: ChartSeries) => ChartSeries) => ({ ...chart, series: chart.series.map((s, i) => (selected === null || i === selected ? f(s) : s)) });
  const labels = seriesLabels(chart, which);
  const commit = (next: typeof chart, label: string) => void commitChart(object.id, next, label).then(() => seal());
  const format = seriesField(chart, which, "labelFormat");
  const trend = seriesField(chart, which, "trend");
  const errorBars = seriesField(chart, which, "errorBars");
  // Настройки тренда — по выбранной (или первой) серии; правка уходит выбранной или всем.
  const trendOptions: TrendOptions = { order: 2, period: 2, equation: false, rSquared: false, ...first?.trendOptions };
  const setTrend = (patch: Partial<TrendOptions>, label: string) => commit(each((s) => ({ ...s, trendOptions: { ...trendOptions, ...s.trendOptions, ...patch } })), label);
  const named = trendOptions.name !== undefined;
  const errorOptions: ErrorOptions = { amountFrom: "fixed", amount: 10, autofit: true, ...first?.errorOptions };
  const setErrors = (patch: Partial<ErrorOptions>, label: string) => commit(each((s) => ({ ...s, errorOptions: { ...errorOptions, ...s.errorOptions, ...patch } })), label);
  const xErrorBars = seriesField(chart, which, "xErrorBars");
  const xErrorOptions: ErrorOptions = { amountFrom: "fixed", amount: 10, ...first?.xErrorOptions };
  const setXErrors = (patch: Partial<ErrorOptions>) => commit(each((s) => ({ ...s, xErrorOptions: { ...xErrorOptions, ...s.xErrorOptions, ...patch } })), "Погрешности оси X");
  const symbol = seriesField(chart, which, "symbol");
  const symbolSize = seriesField(chart, which, "symbolSize");
  const connect = seriesField(chart, which, "connect");
  const nameLabels = seriesField(chart, which, "nameLabels");
  // «Символы данных» линейной и площадной; «Размер» без символа неактивен.
  const lined = chart.kind === "line" || chart.kind === "area" || chart.kind === "stackedArea";
  const noSymbol = symbol === undefined || symbol === "none";
  const bubbles = chart.kind === "bubble";
  const look = chartLook(chart);
  // Число меток — по выбранной (или первой) серии, как у Keynote; правка уходит выбранной или всем.
  const number: Required<Omit<LabelNumber, "decimals">> & Pick<LabelNumber, "decimals"> = { ...LABEL_NUMBER, ...first?.labelNumber };
  const setNumber = (patch: Partial<LabelNumber>, label: string) => commit(each((s) => ({ ...s, labelNumber: { ...LABEL_NUMBER, ...s.labelNumber, ...patch } })), label);
  const signed = format === "number" || format === "currency" || format === "percent" || format === undefined;

  return (
    <>
      {xy ? (
        <Section className="chart-series__section" title={bubbles ? "Метки пузырьков" : "Метки значений"} collapsible>
          <Checkbox checked={nameLabels === true} onChange={(on) => commit(withSeriesField(chart, which, "nameLabels", on || undefined), "Названия серий")}>
            Показать названия серий данных
          </Checkbox>
          <Checkbox
            checked={!!labels}
            onChange={(on) => commit(withSeriesLabels(chart, which, on ? (bubbles ? "center" : "outside") : undefined), bubbles ? "Метки пузырьков" : "Метки значений")}
          >
            {bubbles ? "Значения: Размер" : "Значения: Y"}
          </Checkbox>
          {labels ? (
            <Select<NumberFormat | "custom">
              label="Тип данных меток"
              width="100%"
              value={format === "mixed" ? "mixed" : (format ?? "number")}
              options={LABEL_FORMATS}
              onChange={(v) => v !== "custom" && commit(withSeriesField(chart, which, "labelFormat", v === "number" ? undefined : v), "Тип данных меток")}
            />
          ) : null}
        </Section>
      ) : null}
      {bubbles ? (
        <Section className="chart-series__section" title="Данные пузырька" collapsible>
          <p className="chart-series__caption">Представлять значения размеров, используя:</p>
          <Select<BubbleSize>
            label="Представлять значения размеров"
            width="100%"
            value={look.bubbleSize ?? "area"}
            options={BUBBLE_SIZES}
            onChange={(bubbleSize) => commit(withChartLook(chart, { bubbleSize }), "Данные пузырька")}
          />
          <Checkbox checked={!!look.negativeBubbles} onChange={(negativeBubbles) => commit(withChartLook(chart, { negativeBubbles }), "Отрицательные пузырьки")}>
            Показывать отрицательные пузырьки
          </Checkbox>
        </Section>
      ) : null}
      {!round && !xy ? (
        <Section className="chart-series__section" title="Метки значений" collapsible>
          <Select<NumberFormat | "none" | "custom">
            label="Метки значений"
            width="100%"
            value={labels === "mixed" || format === "mixed" ? "mixed" : labels ? (format ?? "number") : "none"}
            options={[
              { value: "none", label: "Нет" },
              { value: "number", label: "Число" },
              { value: "currency", label: "Валюта" },
              { value: "percent", label: "Процентная" },
              { value: "fraction", label: "Дробь" },
              { value: "scientific", label: "Научное" },
              { value: "custom", label: "Создать пользовательский формат…", disabled: true },
            ]}
            onChange={(v) => {
              if (v === "custom") return;
              if (v === "none") return commit(withSeriesLabels(chart, which, undefined), "Метки значений");
              // Keynote включает метки «Сверху»: белые цифры внутри у конца столбца.
              const on = withSeriesLabels(chart, which, labels && labels !== "mixed" ? labels : "inside");
              commit(withSeriesField(on, which, "labelFormat", v === "number" ? undefined : v), "Метки значений");
            }}
          />
          {labels && format !== "fraction" ? (
            // Как у Keynote (замер s43): «Десятичные знаки» с «Авто» и вид минуса, ниже «Разделитель тысяч».
            <div className="chart-axis__decimals">
              <span className="chart-axis__decimals-label">Десятичные знаки:</span>
              <NumberField label="Десятичные знаки меток" value={number.decimals ?? "mixed"} autoText="Авто" mixedHint={0} min={0} max={10} width={52} onCommit={(decimals) => setNumber({ decimals }, "Десятичные знаки меток")} onClear={() => setNumber({ decimals: undefined }, "Десятичные знаки меток")} />
              {signed ? (
                <Select<"minus" | "parens">
                  label="Стиль отрицательных чисел меток"
                  width={60}
                  value={number.negativeParens ? "parens" : "minus"}
                  options={[
                    { value: "minus", label: "-100" },
                    { value: "parens", label: "(100)" },
                  ]}
                  onChange={(k) => setNumber({ negativeParens: k === "parens" }, "Стиль отрицательных чисел меток")}
                />
              ) : null}
            </div>
          ) : null}
          {labels && signed ? (
            <div className="chart-axis__thousands">
              <Checkbox checked={number.thousands} onChange={(thousands) => setNumber({ thousands }, "Разделитель тысяч меток")}>
                Разделитель тысяч
              </Checkbox>
            </div>
          ) : null}
        </Section>
      ) : null}
      {!round && !xy && labels ? (
        <>
          <Section className="chart-axis__affix-section">
            <div className="chart-axis__affix">
              <label className="chart-axis__cell">
                <span>Префикс</span>
                <TextField label="Префикс меток" value={number.prefix} onCommit={(prefix) => setNumber({ prefix }, "Префикс меток")} />
              </label>
              <label className="chart-axis__cell">
                <span>Суффикс</span>
                <TextField label="Суффикс меток" value={number.suffix} onCommit={(suffix) => setNumber({ suffix }, "Суффикс меток")} />
              </label>
            </div>
          </Section>
          <Section className="chart-series__place">
            <Row label="Место:">
              <Select<ValueLabelPosition>
                label="Место меток"
                width={120}
                value={labels}
                options={[
                  { value: "bottom", label: "Снизу" },
                  { value: "center", label: "По середине" },
                  { value: "inside", label: "Сверху" },
                  { value: "outside", label: "Снаружи" },
                ]}
                onChange={(v) => commit(withSeriesLabels(chart, which, v), "Место меток")}
              />
            </Row>
            <Checkbox checked={number.autofit} onChange={(autofit) => setNumber({ autofit }, "Автоподбор меток")}>
              Автоподбор
            </Checkbox>
          </Section>
        </>
      ) : null}
      {(chart.kind === "mixed" || chart.kind === "twoAxis") && selected !== null ? (
        <Section className="chart-series__section" title="Тип серии" collapsible>
          <Row label={chart.series[selected].name || `${selected + 1}`}>
            <Select<SeriesKind>
              label="Тип серии"
              width={chart.kind === "twoAxis" ? 84 : 120}
              value={seriesKindOf(chart, selected)}
              options={SERIES_KINDS}
              onChange={(kind) => commit(each((x) => ({ ...x, kind })), "Тип серии")}
            />
            {chart.kind === "twoAxis" ? (
              <Select<SeriesAxis> label="Ось" width={52} value={seriesAxisOf(chart, selected)} options={SERIES_AXES} onChange={(axis) => commit(each((x) => ({ ...x, axis })), "Ось серии")} />
            ) : null}
          </Row>
        </Section>
      ) : null}
      {lined ? (
        <>
          {/* Линейная и площадная (замер s42): «Символы данных» не сворачиваются, по умолчанию «Нет»; «Размер» — только при символе. */}
          <Section className="chart-series__section chart-series__symbols" title="Символы данных">
            <div className="insp-line insp-line--ends">
              <Select<DataSymbol> label="Тип символа" width={68} value={symbol === "mixed" ? "mixed" : (symbol ?? "none")} options={LINE_SYMBOLS} face={symbolFace(symbol === "mixed" ? "mixed" : symbol)} onChange={(v) => commit(withSeriesField(chart, which, "symbol", v === "none" ? undefined : v), "Символы данных")} />
              <span className="chart-series__size">
                <span>Размер:</span>
                <NumberField
                  label="Размер символа"
                  value={symbolSize === "mixed" || symbolSize === undefined ? "mixed" : symbolSize}
                  autoText="Авто"
                  mixedHint={1}
                  min={1}
                  max={100}
                  width={66}
                  disabled={noSymbol}
                  onCommit={(v) => commit(withSeriesField(chart, which, "symbolSize", v), "Размер символов")}
                  onClear={() => commit(withSeriesField(chart, which, "symbolSize", undefined), "Размер символов")}
                />
              </span>
            </div>
          </Section>
          {chart.kind === "line" ? (
            <Section className="chart-series__section chart-series__connect">
              <div className="insp-line insp-line--ends">
                <span className="chart-series__connect-label">Соединит. линии</span>
                <Select<ConnectLine> label="Соединит. линии" width={118} value={connect === "mixed" ? "mixed" : (connect ?? "straight")} options={LINE_CONNECTS} onChange={(v) => commit(withSeriesField(chart, which, "connect", v === "straight" ? undefined : v), "Соединит. линии")} />
              </div>
            </Section>
          ) : null}
        </>
      ) : null}
      {chart.kind === "scatter" ? (
        <>
          <Section className="chart-series__section" title="Символы данных" collapsible>
            <Row label="Тип символа">
              <Select<DataSymbol> label="Тип символа" width={68} value={symbol === "mixed" ? "mixed" : (symbol ?? "circle")} options={SYMBOLS} face={symbolFace(symbol === "mixed" ? "mixed" : (symbol ?? "circle"))} onChange={(v) => commit(withSeriesField(chart, which, "symbol", v === "circle" ? undefined : v), "Символы данных")} />
              <NumberField
                label="Размер символа"
                value={symbolSize === "mixed" || symbolSize === undefined ? "mixed" : symbolSize}
                autoText="Авто"
                mixedHint={1}
                min={1}
                max={100}
                width={52}
                onCommit={(v) => commit(withSeriesField(chart, which, "symbolSize", v), "Размер символов")}
                onClear={() => commit(withSeriesField(chart, which, "symbolSize", undefined), "Размер символов")}
              />
            </Row>
          </Section>
          <Section className="chart-series__section" title="Соедин. линии" collapsible>
            <Select<ConnectLine | "none"> label="Соедин. линии" width={120} value={connect === "mixed" ? "mixed" : (connect ?? "none")} options={CONNECTS} onChange={(v) => commit(withSeriesField(chart, which, "connect", v === "none" ? undefined : v), "Соедин. линии")} />
          </Section>
        </>
      ) : null}

      {!round ? (
        <>
          <Section className="chart-series__section" title="Линии тренда" collapsible>
            <Select<TrendLine | "none">
              label="Тип тренда"
              width="100%"
              value={trend === "mixed" ? "mixed" : (trend ?? "none")}
              options={TRENDS}
              onChange={(v) => commit(withSeriesField(chart, which, "trend", v === "none" ? undefined : v), "Линии тренда")}
            />
            {trend && trend !== "mixed" ? (
              <div className="chart-trend">
                <div className="chart-trend__name">
                  <Checkbox checked={named} onChange={(on) => setTrend({ name: on ? (chart.series[0]?.name ?? "") : undefined }, "Название линии тренда")}>
                    Название:
                  </Checkbox>
                  <TextField label="Название линии тренда" value={trendOptions.name ?? ""} onCommit={(name) => setTrend({ name }, "Название линии тренда")} />
                </div>
                {trend === "polynomial" ? (
                  <Row label="Порядок:">
                    <NumberField label="Порядок" value={trendOptions.order ?? 2} min={2} max={6} width={68} onCommit={(order) => setTrend({ order }, "Порядок линии тренда")} />
                  </Row>
                ) : null}
                {trend === "movingAverage" ? (
                  <Row label="Период:">
                    <NumberField label="Период" value={trendOptions.period ?? 2} min={2} max={100} width={68} onCommit={(period) => setTrend({ period }, "Период линии тренда")} />
                  </Row>
                ) : (
                  <>
                    <Checkbox checked={!!trendOptions.equation} onChange={(equation) => setTrend({ equation }, "Уравнение линии тренда")}>
                      Показывать уравнение
                    </Checkbox>
                    <Checkbox checked={!!trendOptions.rSquared} onChange={(rSquared) => setTrend({ rSquared }, "Значение R²")}>
                      Показывать значение R²
                    </Checkbox>
                  </>
                )}
              </div>
            ) : null}
          </Section>
          {xy ? (
            <Section className="chart-series__section" title="Погрешности оси X" collapsible>
              <Select<ErrorBars | "none">
                label="Погрешности оси X"
                width="100%"
                value={xErrorBars === "mixed" ? "mixed" : (xErrorBars ?? "none")}
                options={ERROR_BARS}
                onChange={(v) => commit(withSeriesField(chart, which, "xErrorBars", v === "none" ? undefined : v), "Погрешности оси X")}
              />
              {xErrorBars && xErrorBars !== "mixed" ? (
                <div className="chart-errors">
                  <Row label="Использовать:">
                    <Select<ErrorAmount> label="Использовать по X" width={157} value={xErrorOptions.amountFrom ?? "fixed"} options={ERROR_AMOUNTS} onChange={(amountFrom) => setXErrors({ amountFrom })} />
                  </Row>
                  <Row label="Диапазон:">
                    <NumberField label="Диапазон по X" value={xErrorOptions.amount ?? 10} min={0} width={52} stepper={false} onCommit={(amount) => setXErrors({ amount })} />
                  </Row>
                </div>
              ) : null}
            </Section>
          ) : null}
          <Section className="chart-series__section" title={xy ? "Погрешности оси Y" : "Погрешности"} collapsible>
            <Select<ErrorBars | "none">
              label={xy ? "Погрешности оси Y" : "Погрешности"}
              width="100%"
              value={errorBars === "mixed" ? "mixed" : (errorBars ?? "none")}
              options={ERROR_BARS}
              onChange={(v) => commit(withSeriesField(chart, which, "errorBars", v === "none" ? undefined : v), "Погрешности")}
            />
            {errorBars && errorBars !== "mixed" ? (
              <div className="chart-errors">
                <Row label="Использовать:">
                  <Select<ErrorAmount> label="Использовать" width={157} value={errorOptions.amountFrom ?? "fixed"} options={ERROR_AMOUNTS} onChange={(amountFrom) => setErrors({ amountFrom }, "Погрешности")} />
                </Row>
                <Row label="Диапазон:">
                  <NumberField label="Диапазон" value={errorOptions.amount ?? 10} min={0} width={52} stepper={false} onCommit={(amount) => setErrors({ amount }, "Погрешности")} />
                </Row>
                <Checkbox checked={errorOptions.autofit !== false} onChange={(autofit) => setErrors({ autofit }, "Погрешности")}>
                  Автоподбор
                </Checkbox>
              </div>
            ) : null}
          </Section>
        </>
      ) : null}
    </>
  );
}

/** Число меток значений по умолчанию, как у Keynote: «Авто», разделитель тысяч и автоподбор включены. */
const LABEL_NUMBER = { thousands: true, negativeParens: false, prefix: "", suffix: "", autofit: true };
