// «Пользовательский формат» ячейки, как окно Keynote «Создать пользовательский формат…»:
// имя, тип (число или текст) и плашки по порядку — целое, десятичные знаки, разряд,
// валюта, пробел, текст ячейки и свой текст. Показ значения считает ядро.
import type { CellFormat } from "../../bindings/CellFormat";
import type { CustomKind } from "../../bindings/CustomKind";
import type { CustomToken } from "../../bindings/CustomToken";
import type { Presentation } from "../../bindings/Presentation";
import type { ScaleUnit } from "../../bindings/ScaleUnit";

export type CustomFormat = Extract<CellFormat, { type: "custom" }>;

export const CUSTOM_DEFAULT_NAME = "Пользовательский формат";

export const CUSTOM_KINDS: { value: CustomKind; label: string }[] = [
  { value: "number", label: "Число" },
  { value: "text", label: "Текст" },
];

export const SCALE_UNITS: { value: ScaleUnit; label: string }[] = [
  { value: "thousands", label: "Тысячи (K)" },
  { value: "millions", label: "Миллионы (M)" },
  { value: "billions", label: "Миллиарды (B)" },
  { value: "trillions", label: "Триллионы (T)" },
];

const SCALE_LETTER: Record<ScaleUnit, string> = { thousands: "K", millions: "M", billions: "B", trillions: "T" };
const NBSP = " ";

export function newCustomFormat(kind: CustomKind, name = CUSTOM_DEFAULT_NAME): CustomFormat {
  return { type: "custom", name, kind, tokens: kind === "number" ? [{ type: "integer", thousands: true, digits: 1 }] : [{ type: "cellText" }] };
}

/** Знаки числа по языку документа: разделитель тысяч и десятичный знак. */
export type NumberMarks = { group: string; decimal: string };
export const RUSSIAN_MARKS: NumberMarks = { group: NBSP, decimal: "," };

/** Знаки из образца «1 234,0» (число 1234 с разделителем тысяч и одним знаком после запятой). */
export function marksOf(sample: string): NumberMarks {
  const m = /^1(\D?)234(\D)0$/u.exec(sample);
  return m ? { group: m[1] || NBSP, decimal: m[2] } : RUSSIAN_MARKS;
}

/** Что написано на плашке. */
export function tokenLabel(t: CustomToken, marks: NumberMarks = RUSSIAN_MARKS): string {
  switch (t.type) {
    case "integer": {
      const core = t.digits > 1 ? "0".repeat(t.digits) : "#";
      return t.thousands ? `#${marks.group}${core.padStart(3, "#").slice(-3)}` : core;
    }
    case "decimals":
      return marks.decimal + (t.zeros ? "0" : "#").repeat(Math.max(1, t.places));
    case "scale":
      return SCALE_LETTER[t.unit];
    case "currency":
      return t.symbol;
    case "space":
      return "–";
    case "cellText":
      return "Текст";
    case "literal":
      return t.text;
  }
}

/** Плашки под полем, которые можно добавить, — по типу формата. */
export function tokenPalette(kind: CustomKind, currency: string): { label: string; token: CustomToken }[] {
  if (kind === "text")
    return [
      { label: "Текст", token: { type: "cellText" } },
      { label: "Пробел", token: { type: "space" } },
    ];
  return [
    { label: "Целое", token: { type: "integer", thousands: true, digits: 1 } },
    { label: "Десятичные знаки", token: { type: "decimals", places: 2, zeros: false } },
    { label: "Разряд", token: { type: "scale", unit: "thousands" } },
    { label: "Валюта", token: { type: "currency", symbol: currency } },
    { label: "Пробел", token: { type: "space" } },
  ];
}

const SINGLE: CustomToken["type"][] = ["integer", "decimals", "scale", "cellText"];

/** Добавить плашку в конец; целое, десятичные, разряд и текст — по одной, десятичные — сразу после целого. */
export function addToken(tokens: CustomToken[], t: CustomToken): CustomToken[] {
  if (SINGLE.includes(t.type) && tokens.some((x) => x.type === t.type)) return tokens;
  const int = tokens.findIndex((x) => x.type === "integer");
  if (t.type === "decimals" && int >= 0) return [...tokens.slice(0, int + 1), t, ...tokens.slice(int + 1)];
  return [...tokens, t];
}

export function removeToken(tokens: CustomToken[], i: number): CustomToken[] {
  return tokens.filter((_, j) => j !== i);
}

export function updateToken(tokens: CustomToken[], i: number, t: CustomToken): CustomToken[] {
  return tokens.map((x, j) => (j === i ? t : x));
}

/** Свой текст из поля: дописывается к последней текстовой плашке или становится новой. */
export function appendLiteral(tokens: CustomToken[], text: string): CustomToken[] {
  if (!text) return tokens;
  const last = tokens.at(-1);
  if (last?.type === "literal") return [...tokens.slice(0, -1), { type: "literal", text: last.text + text }];
  return [...tokens, { type: "literal", text }];
}

/** Пользовательские форматы, которые уже есть в ячейках документа, — для списка «Формат данных». */
export function documentCustomFormats(p: Presentation | null | undefined): CustomFormat[] {
  const seen = new Map<string, CustomFormat>();
  for (const slide of p?.slides ?? [])
    for (const o of slide.objects)
      if (o.content.type === "table")
        for (const row of o.content.rows)
          for (const c of row.cells) if (c.format?.type === "custom" && !seen.has(c.format.name)) seen.set(c.format.name, c.format);
  return [...seen.values()];
}
