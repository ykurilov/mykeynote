// Шрифт выделения так, как его показывает системная панель шрифтов.
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { commonCharValue } from "./textStyle";

/** Шрифт выделения для панели; пустое поле — в выделении разное. */
export type FontFace = { fontFamily?: string; fontSize?: number; fontWeight?: number; italic?: boolean };

export function selectionFace(theme: Theme, text: TextContent): FontFace {
  const one = <T>(v: T | "mixed") => (v === "mixed" ? undefined : v);
  const weight = one(commonCharValue(theme, text, "fontWeight"));
  const bold = one(commonCharValue(theme, text, "bold"));
  return {
    fontFamily: one(commonCharValue(theme, text, "fontFamily")),
    fontSize: one(commonCharValue(theme, text, "fontSize")),
    fontWeight: typeof weight === "number" ? weight : bold === undefined ? undefined : bold ? 700 : 400,
    italic: one(commonCharValue(theme, text, "italic")),
  };
}
