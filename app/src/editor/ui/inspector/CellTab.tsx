// Формат → Ячейка (выбрана таблица): формат данных, заливка, рамка ячеек и
// «Выделение по условию…». Правки идут на выбранную ячейку, а если ячейка не
// выбрана — на все ячейки таблицы.
import { useEffect, useState } from "react";
import type { CellFormat } from "../../../bindings/CellFormat";
import type { DateStyle } from "../../../bindings/DateStyle";
import type { DurationStyle } from "../../../bindings/DurationStyle";
import type { DurationUnit } from "../../../bindings/DurationUnit";
import type { Fill } from "../../../bindings/Fill";
import type { HighlightRule } from "../../../bindings/HighlightRule";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { Stroke } from "../../../bindings/Stroke";
import type { TableObject } from "../../../bindings/TableObject";
import type { TimeStyle } from "../../../bindings/TimeStyle";
import { useDocument } from "../../../core/store";
import { RUBLE, documentCurrency, useDocumentCurrency } from "../../documentCurrency";
import { editorApi } from "../../editorApi";
import { useEditor } from "../../editorState";
import { type CustomFormat, documentCustomFormats, newCustomFormat } from "../../logic/customFormat";
import {
  BORDER_PLACES,
  BORDER_STYLES,
  type BorderPlace,
  type CellRange,
  CONDITIONS,
  type ConditionKind,
  DATE_STYLES,
  DURATION_STYLES,
  DURATION_UNITS,
  FORMAT_KINDS,
  type FormatKind,
  FRACTIONS,
  TIME_STYLES,
  bordersShown,
  cellsIn,
  commonOf,
  conditionOf,
  currencyOptions,
  formatKind,
  formatOf,
  newRule,
  rulesOf,
  setBorders,
  setRules,
  updateCells,
  wholeTable,
} from "../../logic/tableLook";
import { Checkbox, ColorWell, NumberField, Row, Section, Select } from "../controls";
import { commitTable } from "./TableTab";
import { FillControl, PreviewWell, fillCss, useSelection } from "./common";
import "./table-cell.css";
import { useActiveCell } from "./activeCell";
import { CustomFormatSheet } from "./CustomFormatSheet";

type Table = TableObject;

/** Ячейки, к которым относятся правки: выбранная ячейка, иначе вся таблица. */
function useCellTarget(object: SlideObject) {
  const { slide } = useSelection();
  const active = useActiveCell(object);
  if (object.content.type !== "table" || !slide) return null;
  const { type: _t, ...table } = object.content;
  const range: CellRange = active ? { row: active.row, col: active.col, rowEnd: active.row, colEnd: active.col } : wholeTable(table);
  const apply = (next: Table, label: string) => void commitTable(slide.id, object, next, label);
  return { table, range, apply };
}

const setRulesOpen = (cellRulesOpen: boolean) => useEditor.getState().set({ cellRulesOpen });

export function CellTab({ object }: { object: SlideObject }) {
  const target = useCellTarget(object);
  if (!target) return null;
  const { table, range, apply } = target;
  const cells = cellsIn(table, range).map((p) => p.cell);

  const format = commonOf(cells, (c) => c.format);
  const fill = commonOf(cells, (c) => c.fill);
  return (
    <>
      <Section className="cell-section--format" title="Формат данных">
        <FormatControls format={format} sample={cells[0] ? rawCellText(cells[0]) : ""} apply={(f, label) => apply(updateCells(table, range, (c) => ({ ...c, format: f(c.format) })), label)} />
      </Section>

      <Section
        className="insp-section--look insp-section--fill cell-section--fill"
        title="Заливка"
        collapsible
        startCollapsed
        openWhen={fill !== "mixed" && fill.type !== "none"}
        aside={fill === "mixed" ? <PreviewWell kind="mixed" /> : fill.type === "none" ? <PreviewWell kind="none" /> : <PreviewWell kind="value" background={fillCss(fill)} />}
      >
        <FillControl
          label="Заливка ячейки"
          fill={fill === "mixed" ? ({ type: "mixed" } as unknown as Fill) : fill}
          onChange={(f) => apply(updateCells(table, range, (c) => ({ ...c, fill: f })), "Заливка ячейки")}
        />
      </Section>

      <BorderSection table={table} range={range} apply={apply} />

      <Section className="cell-section--rules">
        <div className="cell-rules-button">
          <button className="push-btn cell-rules-open" onClick={() => setRulesOpen(true)}>
            Выделение по условию…
          </button>
        </div>
      </Section>
    </>
  );
}

// ---------- Формат данных

/** Текст ячейки, как введён. */
function rawCellText(c: TableObject["rows"][number]["cells"][number]): string {
  return c.text.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n");
}

const CUSTOM_NEW = "customNew";

function FormatControls({
  format,
  sample,
  apply,
}: {
  format: CellFormat | undefined | "mixed";
  sample: string;
  apply: (f: (prev: CellFormat | undefined) => CellFormat | undefined, label: string) => void;
}) {
  const kind: FormatKind | "mixed" = format === "mixed" ? "mixed" : formatKind(format);
  const set = (patch: Partial<CellFormat>) => apply((prev) => (prev ? ({ ...prev, ...patch } as CellFormat) : prev), "Формат данных");
  const f = format === "mixed" ? undefined : format;
  const currency = useDocumentCurrency();
  const presentation = useDocument((s) => s.presentation);
  const [sheet, setSheet] = useState<CustomFormat | null>(null);
  const customs = documentCustomFormats(presentation);
  if (f?.type === "custom" && !customs.some((c) => c.name === f.name)) customs.unshift(f);
  // Список Keynote: обычные форматы, пользовательские форматы документа и «Создать пользовательский формат…».
  const options = [
    ...FORMAT_KINDS,
    ...customs.map((c) => ({ value: `custom:${c.name}`, label: c.name })),
    { value: CUSTOM_NEW, label: "Создать пользовательский формат…" },
  ];
  // «Валюта» — только с валютой региона документа: пока ядро не ответило, ждём его ответа.
  const chooseKind = (v: string) => {
    if (v === CUSTOM_NEW) return setSheet(newCustomFormat("number"));
    if (v.startsWith("custom:")) {
      const c = customs.find((x) => `custom:${x.name}` === v);
      return c && apply(() => c, "Формат данных");
    }
    const go = (c: { symbol: string; digits: number }) => apply((prev) => formatOf(v as FormatKind, prev, c), "Формат данных");
    if (currency || v !== "currency") go(currency ?? RUBLE);
    else void documentCurrency(useDocument.getState().presentation?.locale).then(go);
  };
  const decimals = f && "decimals" in f ? f.decimals : undefined;
  const hasDecimals = f && (f.type === "number" || f.type === "currency" || f.type === "percent" || f.type === "scientific" || f.type === "slider" || f.type === "stepper");
  return (
    <>
      <div className="insp-line">
        <Select<string> label="Формат данных" width="100%" value={f?.type === "custom" ? `custom:${f.name}` : kind} options={options} onChange={chooseKind} />
      </div>
      {f?.type === "custom" ? <CustomFormatSummary format={f} sample={sample} onEdit={() => setSheet(f)} /> : null}
      {sheet ? (
        <CustomFormatSheet
          initial={sheet}
          currency={currency?.symbol ?? RUBLE.symbol}
          onClose={() => setSheet(null)}
          onOk={(next) => {
            setSheet(null);
            apply(() => next, "Пользовательский формат");
          }}
        />
      ) : null}
      {f?.type === "currency" ? (
        <div className="insp-line">
          <Select label="Валюта" width="100%" value={f.symbol} options={currencyOptions(currency ?? { symbol: f.symbol, code: f.symbol })} placeholder={f.symbol} onChange={(v) => set({ symbol: v })} />
        </div>
      ) : null}
      {f?.type === "fraction" ? (
        <div className="insp-line">
          <Select label="Точность" width="100%" value={String(f.denominator)} options={[...FRACTIONS]} onChange={(v) => set({ denominator: Number(v) })} />
        </div>
      ) : null}
      {f && (f.type === "slider" || f.type === "stepper") ? (
        <div className="cell-format-range">
          <Row label="Минимум">
            <NumberField label="Минимум" value={f.min} max={f.max - f.step} width={70} onCommit={(n) => set({ min: n })} />
          </Row>
          <Row label="Максимум">
            <NumberField label="Максимум" value={f.max} min={f.min + f.step} width={70} onCommit={(n) => set({ max: n })} />
          </Row>
          <Row label="Приращение">
            <NumberField label="Приращение" value={f.step} min={0.01} max={f.max - f.min} width={70} onCommit={(n) => set({ step: n })} />
          </Row>
        </div>
      ) : null}
      {f?.type === "popupMenu" ? <MenuItems items={f.items} startBlank={f.startBlank} set={set} /> : null}
      {f?.type === "dateTime" ? (
        <>
          <div className="insp-line">
            <Select<DateStyle> label="Дата" width="100%" value={f.date} options={DATE_STYLES} onChange={(v) => set({ date: v })} />
          </div>
          <div className="insp-line">
            <Select<TimeStyle> label="Время" width="100%" value={f.time} options={TIME_STYLES} onChange={(v) => set({ time: v })} />
          </div>
        </>
      ) : null}
      {f?.type === "duration" ? <DurationControls format={f} set={set} /> : null}
      {hasDecimals ? (
        <div className="cell-format-row">
          <span className="insp-row__label">Десятичные</span>
          {f.type === "number" || f.type === "percent" || f.type === "slider" || f.type === "stepper" ? (
            <Select
              label="Десятичные: авто"
              width={70}
              value={decimals === undefined ? "auto" : "fixed"}
              options={[
                { value: "auto", label: "Авто" },
                { value: "fixed", label: "Число" },
              ]}
              onChange={(v) => set({ decimals: v === "auto" ? undefined : 2 } as Partial<CellFormat>)}
            />
          ) : null}
          <NumberField label="Десятичные" value={decimals ?? 0} disabled={decimals === undefined} min={0} max={10} width={52} onCommit={(n) => set({ decimals: Math.round(n) } as Partial<CellFormat>)} />
        </div>
      ) : null}
      {f && (f.type === "number" || f.type === "currency") ? (
        <div className="insp-line">
          <Checkbox checked={f.thousands} onChange={(v) => set({ thousands: v })}>
            Разделитель тысяч
          </Checkbox>
        </div>
      ) : null}
    </>
  );
}

type MenuFormat = Extract<CellFormat, { type: "popupMenu" }>;
type DurationFormat = Extract<CellFormat, { type: "duration" }>;

/** Пункты всплывающего меню: правка, удаление, «+», и с чего начинается пустая ячейка. */
function MenuItems({ items, startBlank, set }: { items: string[]; startBlank: boolean; set: (patch: Partial<MenuFormat>) => void }) {
  const put = (next: string[]) => set({ items: next });
  return (
    <div className="cell-menu">
      <ul className="cell-menu__items" aria-label="Пункты меню">
        {items.map((item, i) => (
          <li key={`${i}:${item}`} className="cell-menu__item">
            <input
              className="text-input"
              aria-label={`Пункт ${i + 1}`}
              defaultValue={item}
              onKeyDown={(e) => {
                e.stopPropagation();
                if (e.key === "Enter") (e.target as HTMLInputElement).blur();
              }}
              onBlur={(e) => e.target.value !== item && put(items.map((x, j) => (j === i ? e.target.value : x)))}
            />
            <button className="cell-rule__remove" aria-label={`Удалить пункт ${i + 1}`} title="Удалить пункт" disabled={items.length <= 1} onClick={() => put(items.filter((_, j) => j !== i))}>
              −
            </button>
          </li>
        ))}
      </ul>
      <button className="cell-rule__remove cell-menu__add" aria-label="Добавить пункт" title="Добавить пункт" onClick={() => put([...items, `Пункт ${items.length + 1}`])}>
        +
      </button>
      <div className="insp-line">
        <Select
          label="Начать с"
          width="100%"
          value={startBlank ? "blank" : "first"}
          options={[
            { value: "first", label: "Начать с первого пункта" },
            { value: "blank", label: "Начать с пустого" },
          ]}
          onChange={(v) => set({ startBlank: v === "blank" })}
        />
      </div>
    </div>
  );
}

/** Длительность: вид и единицы — по значению или свой диапазон. */
function DurationControls({ format, set }: { format: DurationFormat; set: (patch: Partial<DurationFormat>) => void }) {
  const custom = format.largest !== undefined || format.smallest !== undefined;
  return (
    <>
      <div className="insp-line">
        <Select<DurationStyle> label="Стиль" width="100%" value={format.style} options={DURATION_STYLES} onChange={(v) => set({ style: v })} />
      </div>
      <div className="insp-line">
        <Select
          label="Единицы"
          width="100%"
          value={custom ? "custom" : "auto"}
          options={[
            { value: "auto", label: "Автоединицы" },
            { value: "custom", label: "Свой диапазон" },
          ]}
          onChange={(v) => set(v === "auto" ? { largest: undefined, smallest: undefined } : { largest: "hours", smallest: "seconds" })}
        />
      </div>
      {custom ? (
        <div className="cell-format-row">
          <Select<DurationUnit> label="Крупные единицы" width={100} value={format.largest ?? "weeks"} options={DURATION_UNITS} onChange={(v) => set({ largest: v })} />
          <span className="cell-rule__and">–</span>
          <Select<DurationUnit> label="Мелкие единицы" width={100} value={format.smallest ?? "seconds"} options={DURATION_UNITS} onChange={(v) => set({ smallest: v })} />
        </div>
      ) : null}
    </>
  );
}

// ---------- Рамка

function BorderSection({ table, range, apply }: { table: Table; range: CellRange; apply: (t: Table, label: string) => void }) {
  const [place, setPlace] = useState<BorderPlace>("all");
  const shown = bordersShown(table, range, place);
  // Своей линии нет — поля показывают линию сетки таблицы (или «нет»).
  const grid: Stroke = table.border ?? { color: "#000000", width: 0, dash: "solid" };
  const current: Stroke = shown && shown !== "mixed" ? shown : grid;
  const lineKind = current.width === 0 ? "none" : current.dash;
  const put = (stroke: Stroke | undefined, label = "Рамка ячеек") => apply(setBorders(table, range, place, stroke), label);
  const withWidth = (s: Stroke): Stroke => (s.width > 0 ? s : { ...s, width: 0.5 });
  return (
    <Section className="cell-section--border" title="Рамка">
      <div className="cell-border">
        <div className="cell-border__places" role="radiogroup" aria-label="Какие границы">
          {BORDER_PLACES.map((p) => (
            <button
              key={p.value}
              role="radio"
              aria-checked={p.value === place}
              aria-label={p.label}
              title={p.label}
              className={`cell-border__place ${p.value === place ? "cell-border__place--on" : ""}`}
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => setPlace(p.value)}
            >
              {placeIcon(p.value)}
            </button>
          ))}
        </div>
        <div className="cell-border__controls">
          <Select
            kind="pulldown"
            label="Стили границ"
            width="100%"
            value={"" as string}
            placeholder="Стили границ"
            options={BORDER_STYLES.map((s, i) => ({ value: String(i), label: s.label }))}
            onChange={(v) => put(BORDER_STYLES[Number(v)].stroke(current.width > 0 ? current.color : "#000000"), "Стиль границ")}
          />
          <span className="cell-border__line">
            <Select
              label="Линия границы"
              width="100%"
              value={shown === "mixed" ? "mixed" : lineKind}
              options={[
                { value: "none", label: "Нет" },
                { value: "solid", label: "Сплошная" },
                { value: "dash", label: "Штрихи" },
                { value: "dot", label: "Точки" },
              ]}
              onChange={(v) => put(v === "none" ? { ...current, width: 0 } : withWidth({ ...current, dash: v as Stroke["dash"] }))}
            />
            {lineKind !== "none" && shown !== "mixed" ? <span className={`cell-border__sample cell-border__sample--${lineKind}`} aria-hidden /> : null}
          </span>
          <div className="cell-border__row">
            <ColorWell label="Цвет границы" value={shown === "mixed" ? "mixed" : current.color} onChange={(c) => put(withWidth({ ...current, color: c }))} />
            <NumberField label="Толщина границы" value={shown === "mixed" ? "mixed" : current.width} min={0} max={20} step={0.5} suffix="пт" width={62} onCommit={(w) => put({ ...current, width: w })} />
          </div>
        </div>
      </div>
    </Section>
  );
}

/** Значок места рамки: серая сетка 2×2, чёрным — линии, которые меняются. */
function placeIcon(p: BorderPlace) {
  const lines: Record<BorderPlace, string> = {
    all: "M1.5 1.5h15v15h-15zM9 1.5v15M1.5 9h15",
    inner: "M9 1.5v15M1.5 9h15",
    outer: "M1.5 1.5h15v15h-15z",
    left: "M1.5 1.5v15",
    innerVertical: "M9 1.5v15",
    right: "M16.5 1.5v15",
    top: "M1.5 1.5h15",
    innerHorizontal: "M1.5 9h15",
    bottom: "M1.5 16.5h15",
  };
  return (
    <svg width="18" height="18" viewBox="0 0 18 18" fill="none">
      <path d="M1.5 1.5h15v15h-15zM9 1.5v15M1.5 9h15" stroke="currentColor" strokeOpacity="0.3" />
      <path d={lines[p]} stroke="currentColor" strokeWidth="1.2" />
    </svg>
  );
}

// ---------- Выделение по условию

/** Готовые стили выделения, как в меню Keynote; «Свой» — свои цвета. */
const RULE_LOOKS: { label: string; look: Pick<HighlightRule, "fill" | "textColor" | "bold" | "italic"> }[] = [
  { label: "Красный текст", look: { textColor: "#d70015", bold: false, italic: false } },
  { label: "Зелёный текст", look: { textColor: "#248a3d", bold: false, italic: false } },
  { label: "Синий текст", look: { textColor: "#0040dd", bold: false, italic: false } },
  { label: "Красная заливка", look: { fill: "#ffd5d2", textColor: "#9b0f0f", bold: false, italic: false } },
  { label: "Жёлтая заливка", look: { fill: "#fff2b3", textColor: "#6b5300", bold: false, italic: false } },
  { label: "Зелёная заливка", look: { fill: "#d4f5dc", textColor: "#1c6b30", bold: false, italic: false } },
  { label: "Синяя заливка", look: { fill: "#d6e6ff", textColor: "#0a3a8c", bold: false, italic: false } },
  { label: "Жирный", look: { bold: true, italic: false } },
  { label: "Курсив", look: { bold: false, italic: true } },
];

const lookIndex = (r: HighlightRule) =>
  RULE_LOOKS.findIndex((l) => (l.look.fill ?? null) === (r.fill ?? null) && (l.look.textColor ?? null) === (r.textColor ?? null) && l.look.bold === r.bold && l.look.italic === r.italic);

/** «Формат › Выделение по условию…»: как у Keynote, панель занимает весь инспектор вместо вкладок. */
export function CellRulesPanel({ object }: { object: SlideObject }) {
  const target = useCellTarget(object);
  if (!target) return null;
  return <HighlightRules {...target} onDone={() => setRulesOpen(false)} />;
}

function HighlightRules({ table, range, apply, onDone }: { table: Table; range: CellRange; apply: (t: Table, label: string) => void; onDone: () => void }) {
  const found = rulesOf(table, range);
  const rules = found === "mixed" ? [] : found;
  const save = (next: HighlightRule[]) => apply(setRules(table, range, next), "Выделение по условию");
  const change = (i: number, patch: Partial<HighlightRule>) => save(rules.map((r, j) => (j === i ? { ...r, ...patch } : r)));
  return (
    <>
      <Section className="cell-rules-head">
        <div className="cell-rules-actions">
          <button className="push-btn cell-rules-add" onClick={() => save([...rules, newRule()])}>
            Добавить правило
          </button>
          <button className="push-btn cell-rules-done" onClick={onDone}>
            Готово
          </button>
        </div>
      </Section>
      {found === "mixed" ? <p className="cell-rules-note">У выбранных ячеек разные правила. Новое правило заменит их.</p> : null}
      {!rules.length && found !== "mixed" ? <p className="cell-rules-hint">Автоматически выделять ячейки в соответствии с указанными правилами.</p> : null}
      {rules.map((rule, i) => (
        <Section key={i} className="cell-rule">
          <div className="insp-line insp-line--ends">
            <span className="cell-rule__title">Правило {i + 1}</span>
            <button className="cell-rule__remove" aria-label={`Удалить правило ${i + 1}`} title="Удалить правило" onClick={() => save(rules.filter((_, j) => j !== i))}>
              ×
            </button>
          </div>
          <div className="insp-line">
            <Select<ConditionKind>
              label={`Условие правила ${i + 1}`}
              width="100%"
              value={rule.condition.type}
              options={CONDITIONS}
              onChange={(v) => change(i, { condition: conditionOf(v, rule.condition) })}
            />
          </div>
          <ConditionArgs rule={rule} index={i} change={change} />
          <div className="insp-line insp-line--ends">
            <Select
              label={`Стиль правила ${i + 1}`}
              width={150}
              value={String(lookIndex(rule))}
              placeholder="Свой стиль"
              options={RULE_LOOKS.map((l, j) => ({ value: String(j), label: l.label }))}
              onChange={(v) => change(i, { fill: undefined, textColor: undefined, ...RULE_LOOKS[Number(v)].look })}
            />
          </div>
          <div className="cell-rule__look">
            <Checkbox checked={!!rule.fill} onChange={(v) => change(i, { fill: v ? (rule.fill ?? "#fff2b3") : undefined })}>
              Заливка
            </Checkbox>
            <ColorWell label={`Заливка правила ${i + 1}`} value={rule.fill ?? "#ffffff"} onChange={(c) => change(i, { fill: c })} />
            <Checkbox checked={!!rule.textColor} onChange={(v) => change(i, { textColor: v ? (rule.textColor ?? "#d70015") : undefined })}>
              Текст
            </Checkbox>
            <ColorWell label={`Цвет текста правила ${i + 1}`} value={rule.textColor ?? "#000000"} onChange={(c) => change(i, { textColor: c })} />
          </div>
          <div className="cell-rule__look">
            <Checkbox checked={rule.bold} onChange={(v) => change(i, { bold: v })}>
              Жирный
            </Checkbox>
            <Checkbox checked={rule.italic} onChange={(v) => change(i, { italic: v })}>
              Курсив
            </Checkbox>
          </div>
        </Section>
      ))}
    </>
  );
}

function ConditionArgs({ rule, index, change }: { rule: HighlightRule; index: number; change: (i: number, patch: Partial<HighlightRule>) => void }) {
  const c = rule.condition;
  const set = (patch: object) => change(index, { condition: { ...c, ...patch } as HighlightRule["condition"] });
  if ("value" in c)
    return (
      <div className="insp-line">
        <NumberField label={`Значение правила ${index + 1}`} value={c.value} width={100} onCommit={(v) => set({ value: v })} />
      </div>
    );
  if ("from" in c)
    return (
      <div className="insp-line cell-rule__range">
        <NumberField label={`От (правило ${index + 1})`} value={c.from} width={80} onCommit={(v) => set({ from: v })} />
        <span className="cell-rule__and">и</span>
        <NumberField label={`До (правило ${index + 1})`} value={c.to} width={80} onCommit={(v) => set({ to: v })} />
      </div>
    );
  if ("text" in c)
    return (
      <div className="insp-line">
        <input
          className="text-input"
          aria-label={`Текст правила ${index + 1}`}
          defaultValue={c.text}
          key={`${index}:${c.type}:${c.text}`}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Enter") (e.target as HTMLInputElement).blur();
          }}
          onBlur={(e) => e.target.value !== c.text && set({ text: e.target.value })}
        />
      </div>
    );
  return null;
}

/** Под списком у пользовательского формата: «Выборка» — как выглядит значение ячейки, и кнопка правки. */
function CustomFormatSummary({ format, sample, onEdit }: { format: CustomFormat; sample: string; onEdit: () => void }) {
  const doc = useDocument((s) => s.doc);
  const [shown, setShown] = useState("");
  useEffect(() => {
    let live = true;
    void editorApi
      .formatPreview(format, sample, doc ?? undefined)
      .then((v) => live && setShown(v))
      .catch(() => live && setShown(sample));
    return () => {
      live = false;
    };
  }, [format, sample, doc]);
  return (
    <div className="cell-custom-format">
      <div className="cell-custom-format__sample">Выборка: {shown}</div>
      <button className="push-btn cell-custom-format__edit" onClick={onEdit}>
        Править польз. формат…
      </button>
    </div>
  );
}
