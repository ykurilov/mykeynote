// Шрифты поля ввода загружены до его показа. Встроенный шрифт (и шрифт, которого нет в системе)
// браузер грузит, только когда текст его попросил; до загрузки поле мерило бы середину строки по
// запасному шрифту, и при первом нажатии клавиши строки встали бы на пиксель иначе.
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { fieldLineQueries, fontStack } from "./paragraphLayout";

/** Шрифты кусков текста — так, как их задаёт поле в CSS. */
export function fieldFonts(content: TextContent, theme: Theme): string[] {
  const fonts = fieldLineQueries(content, theme).map(({ style }) => `${style.italic ? "italic" : "normal"} ${style.fontWeight} 16px ${fontStack(style.fontFamily ?? "")}`);
  return [...new Set(fonts)];
}

/** Загрузить шрифты поля; не загрузился — поле всё равно показывается (по загрузке разложится заново). */
export async function loadFieldFonts(content: TextContent, theme: Theme): Promise<void> {
  if (typeof document === "undefined" || !document.fonts) return;
  const text = `H${content.body.paragraphs.flatMap((p) => p.runs.map((r) => r.text)).join("")}`;
  await Promise.all(fieldFonts(content, theme).map((font) => document.fonts.load(font, text).catch(() => [])));
}
