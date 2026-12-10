// Формат → Оси (выбрана диаграмма), порядок разделов по замеру Keynote (s22):
// «Значен. (Y)» / «Категор. (X)»; «Параметры оси» (Имя оси, Линия оси); у оси значений —
// «Шкала оси» (Макс., Мин. — поля без стрелок; Главные деления; Второстепенные — серые без неосновных линий) и «Метки значений» (Число, знаки, разделитель,
// префикс, суффикс); раскрытые «Основные» и «Неосновные линии сетки» (s42). Пустые «Макс.», «Мин.» — «Авто».
// Замеры s25 и s27: «Тип данных», «Стиль отрицательных чисел», «Угол метки», «Тип линии»
// сетки с цветом, толщиной и «Тенью», «Деления», у оси категорий — список «Метки категорий».
// Замер s28: «Базовые линии» — меню «Добавить базовую линию», у каждой «Показать название:» и «Показать значение:».
import { useState, type ReactNode } from "react";
import type { AxisScale } from "../../../bindings/AxisScale";
import type { CategoryLabels } from "../../../bindings/CategoryLabels";
import type { GridLine } from "../../../bindings/GridLine";
import type { LabelAngle } from "../../../bindings/LabelAngle";
import type { LineStyle } from "../../../bindings/LineStyle";
import type { NumberFormat } from "../../../bindings/NumberFormat";
import type { ReferenceKind } from "../../../bindings/ReferenceKind";
import type { ReferenceLine } from "../../../bindings/ReferenceLine";
import type { TickMarks } from "../../../bindings/TickMarks";
import type { SlideObject } from "../../../bindings/SlideObject";
import { seal } from "../../actions";
import { autoValueRange, chartAxes, isRoundChart, REFERENCE_KINDS, referenceValue, withChartAxes, withReferenceLines } from "../../logic/chart";
import { Checkbox, ColorWell, NumberField, Row, Section, Segmented, Select } from "../controls";
import { commitChart } from "./ChartTab";

type Axis = "value" | "category";

/** Текстовое поле, которое пишет по Enter и потере фокуса. */
export function TextField({ label, value, placeholder, onCommit }: { label: string; value: string; placeholder?: string; onCommit: (v: string) => void }) {
  return (
    <input
      key={value}
      className="text-input chart-axis__text"
      aria-label={label}
      defaultValue={value}
      placeholder={placeholder}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") (e.target as HTMLInputElement).blur();
      }}
      onBlur={(e) => e.target.value !== value && onCommit(e.target.value)}
    />
  );
}

const ANGLES: { value: LabelAngle | "custom"; label: string; disabled?: boolean }[] = [
  { value: "leftVertical", label: "Слева по вертикали" },
  { value: "leftDiagonal", label: "Слева по диагонали" },
  { value: "horizontal", label: "По горизонтали" },
  { value: "rightDiagonal", label: "Справа по диагонали" },
  { value: "rightVertical", label: "Справа по вертикали" },
  { value: "custom", label: "Пользовательский", disabled: true },
];

const TICKS: { value: TickMarks; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "inside", label: "Внутри" },
  { value: "center", label: "По центру" },
  { value: "outside", label: "Снаружи" },
];

/** Серый цвет сетки по умолчанию — для образца цвета, пока свой не выбран. */
const GRID_GREY = "#c7c7cc";

/** Образец линии на кнопке «Тип линии», как у Keynote. */
function LineFace({ style }: { style: LineStyle }) {
  const dash = style === "dash" ? "6 3" : style === "roundDash" ? "0.1 4" : undefined;
  return (
    <svg width="34" height="6" viewBox="0 0 34 6" aria-hidden>
      <line x1="2" y1="3" x2="32" y2="3" stroke="currentColor" strokeWidth="2" strokeDasharray={dash} strokeLinecap={style === "roundDash" ? "round" : "butt"} />
    </svg>
  );
}

/** «Тип линии» сетки — короткая кнопка с образцом («Нет» — сетка выключена), у включённой справа цвет и толщина;
 *  «Тень» — отдельной строкой под чертой, как у Keynote. */
function GridControls({ on, grid, onChange }: { on: boolean; grid: GridLine; onChange: (on: boolean, grid: GridLine, label: string) => void }) {
  return (
    <>
      <div className="chart-axis__grid">
        <Select<LineStyle | "none">
          label="Тип линии"
          width={64}
          value={on ? grid.style : "none"}
          face={on ? <LineFace style={grid.style} /> : undefined}
          options={[
            { value: "none", label: "Нет" },
            { value: "solid", label: "Сплошная обводка" },
            { value: "dash", label: "Обводка из средних тире" },
            { value: "roundDash", label: "Обводка из закругленных тире" },
          ]}
          onChange={(k) => (k === "none" ? onChange(false, grid, "Линии сетки") : onChange(true, { ...grid, style: k }, "Линии сетки"))}
        />
        {on ? (
          <>
            <ColorWell label="Цвет линий сетки" value={grid.color ?? GRID_GREY} onChange={(color) => onChange(true, { ...grid, color }, "Цвет линий сетки")} />
            <NumberField label="Толщина линий сетки" value={grid.width} suffix="пт" min={0.25} max={20} step={0.5} width={52} onCommit={(width) => onChange(true, { ...grid, width }, "Толщина линий сетки")} />
          </>
        ) : null}
      </div>
      {on ? (
        <div className="chart-axis__shadow">
          <Checkbox checked={grid.shadow} onChange={(shadow) => onChange(true, { ...grid, shadow }, "Тень линий сетки")}>
            Тень
          </Checkbox>
        </div>
      ) : null}
    </>
  );
}

export function ChartAxesTab({ object }: { object: SlideObject }) {
  const [axis, setAxis] = useState<Axis>("value");
  if (object.content.type !== "chart") return null;
  const { type: _t, ...chart } = object.content;
  if (isRoundChart(chart.kind)) return <p className="insp-empty">У круговой диаграммы нет осей</p>;
  const axes = chartAxes(chart);
  const auto = autoValueRange(chart);
  const v = axes.value;
  const c = axes.category;
  const set = (patch: Parameters<typeof withChartAxes>[1], label: string) => void commitChart(object.id, withChartAxes(chart, patch), label).then(() => seal());
  const lines = v.referenceLines ?? [];
  const signed = v.numberFormat === "number" || v.numberFormat === "currency" || v.numberFormat === "percent";
  const setLines = (next: ReferenceLine[], label: string) => void commitChart(object.id, withReferenceLines(chart, next), label).then(() => seal());
  const titleDefault = axis === "value" ? "Название значений" : "Название категорий";
  const titleOf = axis === "value" ? v.title : c.title;
  const setTitle = (title: string | undefined) => set(axis === "value" ? { value: { title } } : { category: { title } }, "Название оси");

  const angleSelect = (value: LabelAngle, onChange: (a: LabelAngle) => void) => (
    <Row label="Угол метки">
      <Select<LabelAngle | "custom"> label="Угол метки" width={150} value={value} options={ANGLES} onChange={(a) => a !== "custom" && onChange(a)} />
    </Row>
  );

  const both = (label: string, control: ReactNode) => (
    <label className="chart-axis__cell">
      <span>{label}</span>
      {control}
    </label>
  );

  return (
    <>
      <Section className="chart-axes__switch">
        <Segmented<Axis>
          label="Ось"
          plain
          value={axis}
          options={[
            { value: "value", label: "Значен. (Y)" },
            { value: "category", label: "Категор. (X)" },
          ]}
          onChange={setAxis}
        />
      </Section>

      <Section title="Параметры оси">
        <div className="chart-axis__pair">
          <Checkbox checked={titleOf !== undefined} onChange={(on) => setTitle(on ? titleDefault : undefined)}>
            Имя оси
          </Checkbox>
          <Checkbox checked={axis === "value" ? v.axisLine : c.axisLine} onChange={(axisLine) => set(axis === "value" ? { value: { axisLine } } : { category: { axisLine } }, "Линия оси")}>
            Линия оси
          </Checkbox>
        </div>
        {axis === "category" ? (
          <Checkbox checked={c.seriesNames} onChange={(seriesNames) => set({ category: { seriesNames } }, "Названия серий")}>
            Названия серий
          </Checkbox>
        ) : null}
        {titleOf !== undefined ? <TextField label="Текст названия оси" value={titleOf} placeholder={titleDefault} onCommit={(t) => setTitle(t || titleDefault)} /> : null}
      </Section>

      {axis === "value" ? (
        <>
          <Section
            title="Шкала оси"
            className="chart-axis__scale-section"
            collapsible
            aside={
              <Select<AxisScale>
                label="Шкала оси"
                width={120}
                value={v.scale}
                options={[
                  { value: "linear", label: "Линейная" },
                  { value: "logarithmic", label: "Логарифмическая" },
                ]}
                onChange={(scale) => set({ value: { scale } }, "Шкала оси")}
              />
            }
          >
            <div className="chart-axis__scale">
              <span className="chart-axis__head">Масштаб</span>
              <span className="chart-axis__head">Деления</span>
              {both(
                "Макс.:",
                <NumberField label="Максимум оси" value={v.max ?? "mixed"} autoText="Авто" mixedHint={auto.max} width={36} stepper={false} onCommit={(max) => max > auto.min && set({ value: { max } }, "Масштаб оси")} onClear={() => set({ value: { max: undefined } }, "Масштаб оси")} />,
              )}
              {both(
                "Главные:",
                <NumberField label="Основные шаги" value={v.steps ?? auto.steps} min={1} max={50} width={42} onCommit={(steps) => set({ value: { steps } }, "Масштаб оси")} />,
              )}
              {both(
                "Мин.:",
                <NumberField label="Минимум оси" value={v.min ?? "mixed"} autoText="Авто" mixedHint={auto.min} width={36} stepper={false} onCommit={(min) => min < auto.max && set({ value: { min } }, "Масштаб оси")} onClear={() => set({ value: { min: undefined } }, "Масштаб оси")} />,
              )}
              {both(
                "Второстепенные:",
                <NumberField label="Второстепенные деления" value={v.minorSteps} min={1} max={10} width={42} disabled={!v.minorGridlines} onCommit={(minorSteps) => set({ value: { minorSteps } }, "Масштаб оси")} />,
              )}
            </div>
          </Section>

          <Section title="Метки значений" className="chart-axis__labels" collapsible>
            <Select<NumberFormat | "none" | "custom">
              label="Метки значений"
              width="100%"
              value={v.labels ? v.numberFormat : "none"}
              options={[
                { value: "none", label: "Нет" },
                { value: "number", label: "Число" },
                { value: "currency", label: "Валюта" },
                { value: "percent", label: "Процентная" },
                { value: "fraction", label: "Дробь" },
                { value: "scientific", label: "Научное" },
                { value: "custom", label: "Создать пользовательский формат…", disabled: true },
              ]}
              onChange={(k) => k !== "custom" && set({ value: k === "none" ? { labels: false } : { labels: true, numberFormat: k } }, "Метки значений")}
            />
            {v.labels ? (
              <>
                {v.numberFormat !== "fraction" ? (
                  // Одной строкой, как у Keynote: подпись в две строки справа, «Авто» со стрелками, «-100».
                  <div className="chart-axis__decimals">
                    <span className="chart-axis__decimals-label">Десятичные знаки:</span>
                    <NumberField label="Десятичные знаки" value={v.decimals ?? "mixed"} autoText="Авто" mixedHint={0} min={0} max={10} width={52} onCommit={(d) => set({ value: { decimals: d } }, "Формат значений")} onClear={() => set({ value: { decimals: undefined } }, "Формат значений")} />
                    {signed ? (
                      <Select<"minus" | "parens">
                        label="Стиль отрицательных чисел"
                        width={60}
                        value={v.negativeParens ? "parens" : "minus"}
                        options={[
                          { value: "minus", label: "-100" },
                          { value: "parens", label: "(100)" },
                        ]}
                        onChange={(k) => set({ value: { negativeParens: k === "parens" } }, "Стиль отрицательных чисел")}
                      />
                    ) : null}
                  </div>
                ) : null}
                {signed ? (
                  <div className="chart-axis__thousands">
                    <Checkbox checked={v.thousands} onChange={(thousands) => set({ value: { thousands } }, "Разделитель тысяч")}>
                      Разделитель тысяч
                    </Checkbox>
                  </div>
                ) : null}
              </>
            ) : null}
          </Section>

          {v.labels ? (
            <Section className="chart-axis__affix-section">
              <div className="chart-axis__affix">
                {both("Префикс", <TextField label="Префикс" value={v.prefix} onCommit={(prefix) => set({ value: { prefix } }, "Префикс")} />)}
                {both("Суффикс", <TextField label="Суффикс" value={v.suffix} onCommit={(suffix) => set({ value: { suffix } }, "Суффикс")} />)}
              </div>
            </Section>
          ) : null}

          <Section className="chart-axis__min">
            <Checkbox checked={v.showMin} onChange={(showMin) => set({ value: { showMin } }, "Минимальное значение")}>
              Показывать минимальное значение
            </Checkbox>
          </Section>

          <Section className="chart-axis__angle">{angleSelect(v.labelAngle, (labelAngle) => set({ value: { labelAngle } }, "Угол метки"))}</Section>
        </>
      ) : (
        <Section title="Метки категорий" collapsible>
          <Select<CategoryLabels | "none" | "custom">
            label="Метки категорий"
            width="100%"
            value={c.labels ? c.labelMode : "none"}
            options={[
              { value: "none", label: "Нет" },
              { value: "auto", label: "Автоподбор меток категорий" },
              { value: "all", label: "Показать все метки категорий" },
              { value: "custom", label: "Интервалы пользовательских категорий", disabled: true },
              { value: "last", label: "Показать последнюю категорию" },
            ]}
            onChange={(k) => k !== "custom" && set({ category: k === "none" ? { labels: false } : { labels: true, labelMode: k } }, "Метки категорий")}
          />
        </Section>
      )}
      {axis === "category" ? <Section className="chart-axis__angle">{angleSelect(c.labelAngle, (labelAngle) => set({ category: { labelAngle } }, "Угол метки"))}</Section> : null}

      {axis === "value" ? (
        <Section title="Базовые линии" className="chart-refs" collapsible>
          <Select<ReferenceKind>
            label="Добавить базовую линию"
            kind="pulldown"
            width="100%"
            value={"" as ReferenceKind}
            placeholder="Добавить базовую линию"
            options={REFERENCE_KINDS.filter((k) => k.value === "custom" || !lines.some((l) => l.kind === k.value))}
            onChange={(kind) => {
              const line: ReferenceLine = { kind, name: REFERENCE_KINDS.find((k) => k.value === kind)!.label, showName: true, showValue: false, value: 0 };
              if (kind === "custom") line.value = Math.round((referenceValue(chart, { ...line, kind: "average" }) ?? 0) * 100) / 100;
              setLines([...lines, line], "Базовая линия");
            }}
          />
          {lines.map((l, i) => {
            const patch = (p: Partial<ReferenceLine>, label: string) => setLines(lines.map((x, k) => (k === i ? { ...x, ...p } : x)), label);
            const at = referenceValue(chart, l);
            return (
              <div className="chart-ref" key={i}>
                <div className="chart-ref__title">{REFERENCE_KINDS.find((k) => k.value === l.kind)!.label}</div>
                <div className="chart-ref__row">
                  <Checkbox checked={l.showName} onChange={(showName) => patch({ showName }, "Показать название")}>
                    Показать название:
                  </Checkbox>
                  <TextField label="Название базовой линии" value={l.name} onCommit={(name) => patch({ name }, "Название базовой линии")} />
                </div>
                <div className="chart-ref__row">
                  <Checkbox checked={l.showValue} onChange={(showValue) => patch({ showValue }, "Показать значение")}>
                    Показать значение:
                  </Checkbox>
                  {l.kind === "custom" ? (
                    <NumberField label="Значение базовой линии" value={l.value} onCommit={(value) => patch({ value }, "Значение базовой линии")} />
                  ) : (
                    <input className="text-input chart-axis__text" aria-label="Значение базовой линии" disabled value={at === null ? "" : String(Math.round(at * 100) / 100).replace(".", ",")} />
                  )}
                </div>
              </div>
            );
          })}
        </Section>
      ) : null}

      <Section title={axis === "value" ? "Основные линии сетки" : "Линии сетки"} className="chart-axis__major" collapsible>
        {axis === "value" ? (
          <GridControls on={v.gridlines} grid={v.grid} onChange={(gridlines, grid, label) => set({ value: { gridlines, grid } }, label)} />
        ) : (
          <GridControls on={c.gridlines} grid={c.grid} onChange={(gridlines, grid, label) => set({ category: { gridlines, grid } }, label)} />
        )}
      </Section>

      {axis === "value" ? (
        <Section title="Неосновные линии сетки" className="chart-axis__minor" collapsible>
          <GridControls on={v.minorGridlines} grid={v.minorGrid} onChange={(minorGridlines, minorGrid, label) => set({ value: { minorGridlines, minorGrid } }, label)} />
        </Section>
      ) : null}

      {/* «Деления [Нет]» Keynote показывает строкой без заголовка раздела у обеих осей (s22, s42). */}
      <Section className="chart-axis__ticks">
        <Row label="Деления">
          {axis === "value" ? (
            <Select<TickMarks> label="Деления" width={120} value={v.ticks} options={TICKS} onChange={(ticks) => set({ value: { ticks } }, "Деления")} />
          ) : (
            <Select<TickMarks> label="Деления" width={120} value={c.ticks} options={TICKS} onChange={(ticks) => set({ category: { ticks } }, "Деления")} />
          )}
        </Row>
      </Section>
    </>
  );
}
