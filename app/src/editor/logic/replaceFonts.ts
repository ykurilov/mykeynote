// Окно «Заменить шрифты…»: подписи начертаний и список замен для ядра.
import type { FontFace } from "../../bindings/FontFace";
import type { FontReplacement } from "../../bindings/FontReplacement";
import type { UsedFont } from "../../bindings/UsedFont";

/** Строка окна: начертание документа и чем его заменить. */
export type FontRow = { from: UsedFont; to: UsedFont };

const WEIGHT_NAMES: Record<number, string> = {
  100: "Thin",
  200: "Extra Light",
  300: "Light",
  400: "Regular",
  500: "Medium",
  600: "Semibold",
  700: "Bold",
  800: "Extra Bold",
  900: "Black",
};

/** Ближайшее начертание семейства по насыщенности и наклону. */
export function nearestFace(faces: FontFace[], weight: number, italic: boolean): FontFace | undefined {
  const same = faces.filter((f) => f.italic === italic);
  const pool = same.length ? same : faces;
  return [...pool].sort((a, b) => Math.abs(a.weight - weight) - Math.abs(b.weight - weight))[0];
}

/** Название начертания: из системы, а если семейства нет — по насыщенности. */
export function faceName(font: UsedFont, faces: FontFace[]): string {
  const exact = faces.find((f) => f.weight === font.weight && f.italic === font.italic);
  if (exact) return exact.name;
  const base = WEIGHT_NAMES[Math.round(font.weight / 100) * 100] ?? String(font.weight);
  return font.italic ? (base === "Regular" ? "Italic" : `${base} Italic`) : base;
}

const same = (a: UsedFont, b: UsedFont) => a.family === b.family && a.weight === b.weight && a.italic === b.italic;

/** Замены для ядра: только строки, где выбрано другое начертание. */
export function replacements(rows: FontRow[]): FontReplacement[] {
  return rows.filter((r) => !same(r.from, r.to)).map(({ from, to }) => ({ from, to }));
}
