// Правки «Стилей списков», как во всплывающем окне Keynote и в операциях агента
// (crates/agent/src/edit/list_styles.rs): выбрать стиль, «Обновить» / «Заново определить
// из выбранного», «Очистить замену», «+», «Переименовать стиль», «Удалить стиль…».
// Ссылки абзацев на старое имя переносит ядро по `renames` команды setListStyles.
import type { ListStyleRename } from "../../bindings/ListStyleRename";
import type { NamedListStyle } from "../../bindings/NamedListStyle";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { Presentation } from "../../bindings/Presentation";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { listStyleShown, listStylesOf, withoutListPart, type ListStyleShown } from "./listStyles";
import { resolveParagraphStyle } from "./textStyle";

export type ListStylesChange = { styles: NamedListStyle[]; renames: ListStyleRename[] };

const firstParagraph = (c: TextContent): ParagraphStyle => c.body.paragraphs[0]?.style ?? {};

function withoutName(style: ParagraphStyle): ParagraphStyle {
  const { listStyle: _, ...rest } = style;
  return rest;
}

/** Текст ссылается на стиль: имя у объекта, свои поля списка у объекта и абзацев снимаются. */
export function useListStyle(content: TextContent, name: string): TextContent {
  return {
    ...content,
    paragraphStyle: { ...withoutListPart(content.paragraphStyle), listStyle: name },
    body: { paragraphs: content.body.paragraphs.map((p) => ({ ...p, style: withoutName(withoutListPart(p.style)) })) },
  };
}

/** «Очистить замену»: свои поля списка снимаются, текст снова выглядит, как его стиль. */
export function clearListOverride(content: TextContent): TextContent {
  return {
    ...content,
    paragraphStyle: withoutListPart(content.paragraphStyle),
    body: { paragraphs: content.body.paragraphs.map((p) => ({ ...p, style: withoutListPart(p.style) })) },
  };
}

/** Какой стиль списка показать у текста (по первому абзацу): имя и «*». */
export function shownListStyleOf(theme: Theme, content: TextContent): ListStyleShown | null {
  const resolved = resolveParagraphStyle(theme, content, firstParagraph(content));
  return listStyleShown(theme, resolved.listStyle, resolved);
}

/** Все поля списка первого абзаца — новый стиль или «Заново определить из выбранного». */
export function listFieldsOf(theme: Theme, content: TextContent): ParagraphStyle {
  const r = resolveParagraphStyle(theme, content, firstParagraph(content));
  const out: ParagraphStyle = { bullet: r.bullet, indentPerLevel: r.indentPerLevel, bulletSize: r.bulletSize, bulletShift: r.bulletShift };
  if (r.bulletIndent != null) out.bulletIndent = r.bulletIndent;
  if (r.textIndent != null) out.textIndent = r.textIndent;
  if (r.bulletColor != null) out.bulletColor = r.bulletColor;
  return out;
}

function taken(theme: Theme, name: string): boolean {
  return listStylesOf(theme).some((s) => s.name === name);
}

/** «Нет» у Keynote не переименовать и не удалить: в меню «>» эти пункты серые. */
export const FIXED_LIST_STYLE = "Нет";

function notFixed(name: string) {
  if (name === FIXED_LIST_STYLE) throw new Error(`Стиль «${name}» не переименовать и не удалить`);
}

function checkedName(name: string): string {
  const n = name.trim();
  if (!n) throw new Error("Имя стиля не может быть пустым");
  return n;
}

/** Новый стиль встаёт сразу после `after` (у Keynote «+» ставит его под стилем, из которого он сделан), иначе в конец. */
export function addListStyle(theme: Theme, name: string, style: ParagraphStyle, after?: string): NamedListStyle[] {
  const n = checkedName(name);
  if (taken(theme, n)) throw new Error(`Стиль «${n}» уже есть`);
  const styles = listStylesOf(theme);
  const at = after == null ? -1 : styles.findIndex((s) => s.name === after);
  return at < 0 ? [...styles, { name: n, style }] : [...styles.slice(0, at + 1), { name: n, style }, ...styles.slice(at + 1)];
}

export function redefineListStyle(theme: Theme, name: string, style: ParagraphStyle): NamedListStyle[] {
  return listStylesOf(theme).map((s) => (s.name === name ? { name, style } : s));
}

export function renameListStyle(theme: Theme, from: string, to: string): ListStylesChange {
  notFixed(from);
  const n = checkedName(to);
  if (n !== from && taken(theme, n)) throw new Error(`Стиль «${n}» уже есть`);
  return {
    styles: listStylesOf(theme).map((s) => (s.name === from ? { ...s, name: n } : s)),
    renames: [{ from, to: n }],
  };
}

export function deleteListStyle(theme: Theme, name: string, replaceWith: string): ListStylesChange {
  notFixed(name);
  const styles = listStylesOf(theme).filter((s) => s.name !== name);
  if (!styles.some((s) => s.name === replaceWith)) throw new Error(`Нет стиля «${replaceWith}» для замены`);
  return { styles, renames: [{ from: name, to: replaceWith }] };
}

/** Имя нового стиля, которого ещё нет: «<основа> 1», «<основа> 2»… */
export function freeListStyleName(theme: Theme, base: string): string {
  for (let i = 1; ; i++) if (!taken(theme, `${base} ${i}`)) return `${base} ${i}`;
}

/** Тексты объекта: сам текст, текст фигуры, ячейки таблицы, объекты группы (как texts_mut в ядре). */
function objectTexts(o: SlideObject): TextContent[] {
  const c = o.content;
  switch (c.type) {
    case "text":
      return [c.text];
    case "shape":
      return c.text ? [c.text] : [];
    case "table":
      return c.rows.flatMap((r) => r.cells.map((cell) => cell.text));
    case "group":
      return c.objects.flatMap(objectTexts);
    default:
      return [];
  }
}

/** Пользуются ли стилем абзацы, объекты или стили текста темы — те же места, где ядро переносит ссылки
 *  при переименовании (crates/core/src/list_styles.rs): тогда Keynote при удалении спрашивает замену. */
export function listStyleInUse(presentation: Presentation | null, name: string): boolean {
  if (!presentation) return false;
  const uses = (s: ParagraphStyle | undefined) => s?.listStyle === name;
  const textUses = (t: TextContent) => uses(t.paragraphStyle) || t.body.paragraphs.some((p) => uses(p.style));
  const { theme } = presentation;
  const ts = theme.textStyles;
  if ([ts.default, ts.title, ts.subtitle, ts.body, ts.caption, ts.label, ts.textBox].some((r) => uses(r.paragraphStyle))) return true;
  const objects = [...theme.layouts.flatMap((l) => l.objects), ...presentation.slides.flatMap((s) => s.objects)];
  if (objects.flatMap(objectTexts).some(textUses)) return true;
  return presentation.slides.some((s) => s.notesBody?.paragraphs.some((p) => uses(p.style)) ?? false);
}
