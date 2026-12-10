// Правки «Стилей абзацев» и «Стилей символов», как во всплывающих окнах Keynote и в операциях агента
// (crates/agent/src/edit/paragraph_styles.rs): выбрать стиль, «Обновить» / «Заново определить
// из выбранного», «Очистить замену», «+», «Переименовать стиль», «Удалить стиль…».
// Ссылки на старое имя переносит ядро по `renames` команд setParagraphStyles и setCharStyles.
import type { CharStyle } from "../../bindings/CharStyle";
import type { ListStyleRename } from "../../bindings/ListStyleRename";
import type { NamedCharStyle } from "../../bindings/NamedCharStyle";
import type { NamedParagraphStyle } from "../../bindings/NamedParagraphStyle";
import type { Paragraph } from "../../bindings/Paragraph";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { Presentation } from "../../bindings/Presentation";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import type { TextStyle } from "../../bindings/TextStyle";
import { listPart, withoutListPart } from "./listStyles";
import { placeholderTemplates } from "./placeholderTemplates";
import { paragraphStyleNameOf, resolveCharStyle, resolveParagraphStyle, roleStyleName, namedParagraphStyle } from "./textStyle";

export type ParagraphStylesChange = { styles: NamedParagraphStyle[]; renames: ListStyleRename[] };
export type CharStylesChange = { styles: NamedCharStyle[]; renames: ListStyleRename[] };

export function paragraphStylesOf(theme: Theme): NamedParagraphStyle[] {
  return theme.paragraphStyles ?? [];
}

/** Поля списка и имя стиля списка: их стиль абзаца не задаёт (ParagraphStyle::list_only). */
function listOnly(style: ParagraphStyle): ParagraphStyle {
  return { ...listPart(style), ...(style.listStyle != null ? { listStyle: style.listStyle } : {}) };
}

const defined = <T extends object>(o: T): Partial<T> =>
  Object.fromEntries(Object.entries(o).filter(([, v]) => v !== undefined && v !== null)) as Partial<T>;

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b);

/** Вид образца макета у заполнителя: шрифт и абзац объекта-образца. Keynote считает его стилем, а не правкой. */
export type PlaceholderTextBase = Pick<TextContent, "charStyle" | "paragraphStyle">;

/** Образец заполнителя `objectId` на слайде — заполнитель того же вида и номера в макете слайда. */
export function placeholderTextBase(theme: Theme, slide: Slide, objectId: string): PlaceholderTextBase | undefined {
  const o = slide.objects.find((x) => x.id === objectId);
  if (!o?.placeholder) return undefined;
  const nth = slide.objects.filter((x) => x.placeholder === o.placeholder).indexOf(o);
  const layout = theme.layouts.find((l) => l.id === slide.layout);
  const t = placeholderTemplates(theme, layout, o.placeholder)[nth];
  return t?.content.type === "text" ? { charStyle: t.content.text.charStyle, paragraphStyle: withoutListPart(t.content.text.paragraphStyle) } : undefined;
}

/** Расходится ли абзац со своим стилем абзаца («*»), как TextStyleCascade::paragraph_style_modified:
 *  свой шрифт или абзац у объекта, абзаца или кусков. Стиль символов и поля списка «*» не ставят. У заполнителя
 *  — поверх образца макета `base`. */
export function paragraphModified(theme: Theme, content: TextContent, para: Paragraph, base?: PlaceholderTextBase): boolean {
  const over = { ...defined(content.paragraphStyle), ...defined(para.style) };
  const clean: ParagraphStyle = { ...listOnly(over), ...(over.styleName != null ? { styleName: over.styleName } : {}) };
  const pure: TextContent = { ...content, charStyle: base?.charStyle ?? {}, paragraphStyle: base ? withoutListPart(base.paragraphStyle) : {} };
  if (!same(resolveParagraphStyle(theme, content, para.style), resolveParagraphStyle(theme, pure, clean))) return true;
  const plain = resolveCharStyle(theme, pure, {}, clean);
  return para.runs.some((r) => !same(resolveCharStyle(theme, content, r.style, para.style), plain));
}

export type ParagraphStyleShown = { name: string; modified: boolean };

/** Стиль абзаца выбранных абзацев (у текста без выбора — всех): имя и «*»; разные имена — "mixed".
 *  `bases[i]` — образец макета для `texts[i]`, если это заполнитель. */
export function shownParagraphStyle(
  theme: Theme,
  texts: readonly TextContent[],
  only?: readonly number[],
  bases?: readonly (PlaceholderTextBase | undefined)[],
): ParagraphStyleShown | "mixed" | null {
  const shown = texts.flatMap((t, ti) =>
    t.body.paragraphs
      .filter((_, i) => !only || only.includes(i))
      .map((p) => ({ name: paragraphStyleNameOf(theme, t, p.style), modified: paragraphModified(theme, t, p, bases?.[ti]) })),
  );
  if (!shown.length) return null;
  if (shown.some((s) => s.name !== shown[0].name)) return "mixed";
  return { name: shown[0].name, modified: shown.some((s) => s.modified) };
}

/** Абзацы ссылаются на стиль, свои поля шрифта и абзаца снимаются (поля списка остаются), как
 *  use_paragraph_style в агенте. `only` — номера абзацев (выделение в поле ввода), иначе весь текст. */
export function useParagraphStyle(content: TextContent, name: string, only?: readonly number[]): TextContent {
  const all = !only || content.body.paragraphs.every((_, i) => only.includes(i));
  if (all)
    return {
      ...content,
      charStyle: {},
      paragraphStyle: { ...listOnly(content.paragraphStyle), styleName: name },
      body: { paragraphs: content.body.paragraphs.map((p) => ({ ...p, style: listOnly(p.style), runs: p.runs.map((r) => ({ ...r, style: {} })) })) },
    };
  return {
    ...content,
    body: {
      paragraphs: content.body.paragraphs.map((p, i) =>
        only.includes(i) ? { ...p, style: { ...listOnly(p.style), styleName: name }, runs: p.runs.map((r) => ({ ...r, style: {} })) } : p,
      ),
    },
  };
}

/** «Очистить замену»: свои поля шрифта и абзаца снимаются, имена стилей и поля списка остаются. */
export function clearParagraphOverride(content: TextContent, only?: readonly number[]): TextContent {
  const keep = (s: ParagraphStyle): ParagraphStyle => ({ ...listOnly(s), ...(s.styleName != null ? { styleName: s.styleName } : {}) });
  const all = !only || content.body.paragraphs.every((_, i) => only.includes(i));
  return {
    ...content,
    ...(all ? { charStyle: {}, paragraphStyle: keep(content.paragraphStyle) } : {}),
    body: {
      paragraphs: content.body.paragraphs.map((p, i) =>
        all || only.includes(i) ? { ...p, style: keep(p.style), runs: p.runs.map((r) => ({ ...r, style: {} })) } : p,
      ),
    },
  };
}

/** Шрифт и абзац первого выбранного абзаца (без стиля символов и без списка) — новый стиль
 *  или «Заново определить из выбранного», как first_paragraph_look в агенте. */
export function paragraphLookOf(theme: Theme, content: TextContent, only?: readonly number[]): TextStyle {
  const p = content.body.paragraphs.find((_, i) => !only || only.includes(i)) ?? content.body.paragraphs[0];
  const para = p?.style ?? {};
  const name = para.styleName ?? content.paragraphStyle.styleName;
  const base = namedParagraphStyle(theme, name) ?? theme.textStyles[content.role];
  const ts = theme.textStyles.default;
  const charStyle: CharStyle = { ...defined(ts.charStyle), ...defined(base.charStyle), ...defined(content.charStyle), ...defined(p?.runs[0]?.style ?? {}) };
  const all = withoutListPart({ ...defined(ts.paragraphStyle), ...defined(base.paragraphStyle), ...defined(content.paragraphStyle), ...defined(para) });
  const { listStyle: _l, styleName: _n, ...paragraphStyle } = all;
  return { charStyle, paragraphStyle };
}

function checkedName(name: string): string {
  const n = name.trim();
  if (!n) throw new Error("Имя стиля не может быть пустым");
  return n;
}

function insertAfter<T extends { name: string }>(styles: T[], item: T, after?: string): T[] {
  const at = after == null ? -1 : styles.findIndex((s) => s.name === after);
  return at < 0 ? [...styles, item] : [...styles.slice(0, at + 1), item, ...styles.slice(at + 1)];
}

/** Имя нового стиля, которого ещё нет: «<основа> 1», «<основа> 2»… (free_name в агенте). */
export function freeStyleName(taken: (name: string) => boolean, base: string): string {
  for (let i = 1; ; i++) if (!taken(`${base} ${i}`)) return `${base} ${i}`;
}

const paragraphTaken = (theme: Theme) => (n: string) => paragraphStylesOf(theme).some((s) => s.name === n);
const charTaken = (theme: Theme) => (n: string) => theme.charStyles.some((s) => s.name === n);

export const freeParagraphStyleName = (theme: Theme, base: string) => freeStyleName(paragraphTaken(theme), base);
export const freeCharStyleName = (theme: Theme, base: string) => freeStyleName(charTaken(theme), base);

/** «+» Keynote: новый стиль встаёт сразу под стилем, из которого сделан. */
export function addParagraphStyle(theme: Theme, name: string, style: TextStyle, after?: string): NamedParagraphStyle[] {
  const n = checkedName(name);
  if (paragraphTaken(theme)(n)) throw new Error(`Стиль «${n}» уже есть`);
  return insertAfter(paragraphStylesOf(theme), { name: n, style }, after);
}

export function redefineParagraphStyle(theme: Theme, name: string, style: TextStyle): NamedParagraphStyle[] {
  return paragraphStylesOf(theme).map((s) => (s.name === name ? { name, style } : s));
}

export function renameParagraphStyle(theme: Theme, from: string, to: string): ParagraphStylesChange {
  const n = checkedName(to);
  if (n !== from && paragraphTaken(theme)(n)) throw new Error(`Стиль «${n}» уже есть`);
  return { styles: paragraphStylesOf(theme).map((s) => (s.name === from ? { ...s, name: n } : s)), renames: [{ from, to: n }] };
}

/** Без замены — только если стилем никто не пользуется (ядро проверит стили ролей). */
export function deleteParagraphStyle(theme: Theme, name: string, replaceWith: string | null): ParagraphStylesChange {
  const styles = paragraphStylesOf(theme).filter((s) => s.name !== name);
  if (!styles.length) throw new Error(`Стиль «${name}» единственный`);
  if (replaceWith == null) return { styles, renames: [] };
  if (!styles.some((s) => s.name === replaceWith)) throw new Error(`Нет стиля «${replaceWith}» для замены`);
  return { styles, renames: [{ from: name, to: replaceWith }] };
}

/** Своё оформление первого выбранного куска поверх его стиля символов — новый стиль или «Обновить». */
export function charLookOf(theme: Theme, content: TextContent, only?: readonly number[]): CharStyle {
  const p = content.body.paragraphs.find((_, i) => !only || only.includes(i)) ?? content.body.paragraphs[0];
  const run = p?.runs[0];
  const named = run?.charStyleName ? theme.charStyles.find((c) => c.name === run.charStyleName)?.style : undefined;
  return { ...defined(named ?? {}), ...defined(run?.style ?? {}) };
}

export function addCharStyle(theme: Theme, name: string, style: CharStyle, after?: string): NamedCharStyle[] {
  const n = checkedName(name);
  if (charTaken(theme)(n)) throw new Error(`Стиль «${n}» уже есть`);
  return insertAfter(theme.charStyles, { name: n, style }, after);
}

export function redefineCharStyle(theme: Theme, name: string, style: CharStyle): NamedCharStyle[] {
  return theme.charStyles.map((s) => (s.name === name ? { name, style } : s));
}

export function renameCharStyle(theme: Theme, from: string, to: string): CharStylesChange {
  const n = checkedName(to);
  if (n !== from && charTaken(theme)(n)) throw new Error(`Стиль «${n}» уже есть`);
  return { styles: theme.charStyles.map((s) => (s.name === from ? { ...s, name: n } : s)), renames: [{ from, to: n }] };
}

/** Без замены («Нет») стиль снимается с кусков. */
export function deleteCharStyle(theme: Theme, name: string, replaceWith: string | null): CharStylesChange {
  const styles = theme.charStyles.filter((s) => s.name !== name);
  if (replaceWith == null) return { styles, renames: [] };
  if (!styles.some((s) => s.name === replaceWith)) throw new Error(`Нет стиля «${replaceWith}» для замены`);
  return { styles, renames: [{ from: name, to: replaceWith }] };
}

/** Стиль символов кусков выбранных абзацев: имя, "" (нет), "mixed"; «*» — свои поля поверх стиля. */
export function shownCharStyle(texts: readonly TextContent[], only?: readonly number[]): { name: string; modified: boolean } | "mixed" | null {
  const runs = texts.flatMap((t) => t.body.paragraphs.filter((_, i) => !only || only.includes(i)).flatMap((p) => p.runs));
  const used = runs.filter((r, _, all) => r.text.length > 0 || all.length === 1);
  if (!used.length) return null;
  const name = used[0].charStyleName ?? "";
  if (used.some((r) => (r.charStyleName ?? "") !== name)) return "mixed";
  return { name, modified: name !== "" && used.some((r) => Object.values(r.style).some((v) => v != null)) };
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

/** Пользуется ли стилем абзаца документ: ссылки текстов и роли, показанные этим именем
 *  (paragraph_style_used в агенте) — тогда Keynote при удалении спрашивает замену. */
export function paragraphStyleInUse(presentation: Presentation | null, name: string): boolean {
  if (!presentation) return false;
  const { theme } = presentation;
  const objects = [...theme.layouts.flatMap((l) => l.objects), ...presentation.slides.flatMap((s) => s.objects)];
  const texts = objects.flatMap(objectTexts);
  if (texts.some((t) => t.body.paragraphs.some((p) => paragraphStyleNameOf(theme, t, p.style) === name))) return true;
  const roles = ["title", "subtitle", "body", "caption", "textBox"] as const;
  return roles.some((r) => roleStyleName(theme, r) === name) || presentation.slides.some((s) => s.notesBody?.paragraphs.some((p) => p.style.styleName === name) ?? false);
}

export function charStyleInUse(presentation: Presentation | null, name: string): boolean {
  if (!presentation) return false;
  const objects = [...presentation.theme.layouts.flatMap((l) => l.objects), ...presentation.slides.flatMap((s) => s.objects)];
  const runs = [...objects.flatMap(objectTexts).flatMap((t) => t.body.paragraphs), ...presentation.slides.flatMap((s) => s.notesBody?.paragraphs ?? [])].flatMap((p) => p.runs);
  return runs.some((r) => r.charStyleName === name);
}
