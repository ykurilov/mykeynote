// Закрепление строки и столбца ссылки, как флажки «Сохранить строку» и «Сохранить столбец»
// в меню таблетки Keynote: знак $ перед номером строки или буквами столбца. Закреплённая
// часть не едет при вставке строк и столбцов и при автозаполнении.

import { formulaParts } from "./formulaField";

export interface RefPins {
  row: boolean;
  col: boolean;
}

export type RefEnd = "start" | "end";

const ADDRESS = /^(\$?)([A-Za-z]{1,3})(\$?)(\d+)$/;

/** Ссылка «Имя::A1:B2» — имя таблицы и края адреса. */
function split(text: string): { prefix: string; ends: string[] } {
  const cut = text.lastIndexOf("::");
  const prefix = cut < 0 ? "" : text.slice(0, cut + 2);
  return { prefix, ends: text.slice(prefix.length).split(":") };
}

function pinsOf(address: string): RefPins {
  const m = ADDRESS.exec(address);
  return { col: !!m?.[1], row: !!m?.[3] };
}

/** Что закреплено у начала ссылки и, у диапазона, у конца. */
export function refPins(text: string): { start: RefPins; end?: RefPins } {
  const { ends } = split(text);
  return ends.length > 1 ? { start: pinsOf(ends[0]), end: pinsOf(ends[1]) } : { start: pinsOf(ends[0]) };
}

/** Ссылка с закреплённой (или снятой) строкой или столбцом у одного края. */
export function setRefPin(text: string, end: RefEnd, part: keyof RefPins, on: boolean): string {
  const { prefix, ends } = split(text);
  const i = end === "end" && ends.length > 1 ? 1 : 0;
  const m = ADDRESS.exec(ends[i]);
  if (!m) return text;
  const pin = on ? "$" : "";
  ends[i] = part === "col" ? `${pin}${m[2]}${m[3]}${m[4]}` : `${m[1]}${m[2]}${pin}${m[4]}`;
  return prefix + ends.join(":");
}

/** Формула, где у ссылки (таблетки) с номером `index` закреплён или снят край. */
export function pinInFormula(
  body: string,
  names: string[],
  index: number,
  end: RefEnd,
  part: keyof RefPins,
  on: boolean,
): string {
  let at = 0;
  let n = 0;
  for (const p of formulaParts(body, names)) {
    if (p.kind === "ref" && n++ === index) {
      return body.slice(0, at) + setRefPin(body.slice(at, at + p.text.length), end, part, on) + body.slice(at + p.text.length);
    }
    at += p.text.length;
  }
  return body;
}
