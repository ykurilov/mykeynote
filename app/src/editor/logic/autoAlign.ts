// «Автовыровнять», как в mk-model (TextAlign::for_text): число — по правому краю,
// остальное — по левому. Число читается так же, как parse_cell_number.
import type { TextAlign } from "../../bindings/TextAlign";

type CssAlign = Exclude<TextAlign, "auto">;

function isCellNumber(raw: string): boolean {
  const s = raw
    .trim()
    .replace(/[\s  ]/g, "")
    .replace(/%+$/, "")
    .replace("−", "-")
    .replace(/,/g, ".");
  if (!s || !/^[+-]?(\d+\.?\d*|\.\d+)(e[+-]?\d+)?$/i.test(s)) return false;
  return Number.isFinite(Number(s));
}

/** Выравнивание абзаца для поля ввода: «Авто» решается по тексту. */
export function cssAlign(align: TextAlign | undefined, text: string): CssAlign | undefined {
  if (align !== "auto") return align;
  return isCellNumber(text) ? "right" : "left";
}
