// Стиль текста: тот же каскад, что TextStyleCascade в mk-model
// (тема → роль → стиль списка → объект → абзац/кусок), и правки стиля объекта целиком.
import type { TextDirection } from "../../bindings/TextDirection";
import type { CharStyle } from "../../bindings/CharStyle";
import type { TextOutline } from "../../bindings/TextOutline";
import type { TextShadow } from "../../bindings/TextShadow";
import type { ParagraphBorder } from "../../bindings/ParagraphBorder";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { TextContent } from "../../bindings/TextContent";
import type { TextRole } from "../../bindings/TextRole";
import type { TextStyle } from "../../bindings/TextStyle";
import type { Theme } from "../../bindings/Theme";
import { findListStyle, listPart } from "./listStyles";

/** Имя стиля абзаца, которым роль показана в окне «Стили абзацев», как TextRole::style_name в mk-model. */
export const ROLE_STYLE_NAMES: Record<TextRole, string> = {
  title: "Заголовок",
  subtitle: "Подзаголовок",
  body: "Основной текст",
  textBox: "Основной текст",
  caption: "Подпись",
  label: "Надпись",
};

/** Имя стиля абзаца у текста роли без своего стиля (после переименования — своё, Theme::role_style_name). */
export function roleStyleName(theme: Theme, role: TextRole): string {
  return theme.roleStyleNames?.find((r) => r.role === role)?.name ?? ROLE_STYLE_NAMES[role];
}

/** Имя стиля абзаца у абзаца: своё у абзаца или объекта, иначе имя роли (TextStyleCascade::style_name). */
export function paragraphStyleNameOf(theme: Theme, content: TextContent, para?: ParagraphStyle): string {
  return para?.styleName ?? content.paragraphStyle.styleName ?? roleStyleName(theme, content.role);
}

/** Именованный стиль абзаца темы. «Надпись», как у Keynote, в списке не видна: без неё в списке — стиль текста фигуры темы. */
export function namedParagraphStyle(theme: Theme, name: string | undefined): TextStyle | undefined {
  if (!name) return undefined;
  return theme.paragraphStyles?.find((s) => s.name === name)?.style ?? (name === ROLE_STYLE_NAMES.label ? theme.textStyles.shape : undefined);
}

/** Стиль под абзацем: именованный стиль абзаца темы, без имени (или с неизвестным) — стиль роли (TextStyleCascade::base). */
function baseStyle(theme: Theme, content: TextContent, para?: ParagraphStyle): TextStyle {
  return namedParagraphStyle(theme, para?.styleName ?? content.paragraphStyle.styleName) ?? theme.textStyles[content.role];
}

/** Отступ текста от маркера, пока он не задан: 1,1 кегля первого куска, как default_text_indent в mk-model. */
export function defaultTextIndent(fontSize: number): number {
  return fontSize * 1.1;
}

/** Отступ текста от маркера у нового текстового блока, как у Keynote: 0 пт (TEXT_BOX_TEXT_INDENT в mk-model, замер knQ14-box). */
export const TEXT_BOX_TEXT_INDENT = 0;

export type ResolvedCharStyle = Required<CharStyle>;
/** bulletIndent и textIndent: null — прежняя раскладка маркера, как None в mk-model. */
export type ResolvedParagraphStyle = Omit<
  Required<ParagraphStyle>,
  "bulletIndent" | "textIndent" | "bulletColor" | "listStyle" | "styleName" | "border" | "background" | "direction"
> & {
  bulletIndent: number | null;
  textIndent: number | null;
  bulletColor: string | null;
  listStyle: string | null;
  styleName: string | null;
  border: ParagraphBorder | null;
  background: string | null;
  /** Своё направление письма; null — по тексту абзаца (textDirection.ts). */
  direction: TextDirection | null;
};

const defined = <T extends object>(o: T): Partial<T> =>
  Object.fromEntries(
    Object.entries(o).filter(([, v]) => v !== undefined && v !== null),
  ) as Partial<T>;

/** Контур и тень без своих настроек: выключены, с числами, которые поставит флажок. */
const OUTLINE_OFF: TextOutline = { on: false, color: "#000000", width: 1, dash: "solid" };
const TEXT_SHADOW_OFF: TextShadow = { on: false, color: "#000000", offsetX: 3.535534, offsetY: -3.535534, blur: 1 };

/** Кусок `run` абзаца `para`: база темы → стиль абзаца → объект → кусок (без абзаца — стиль абзаца объекта). */
export function resolveCharStyle(
  theme: Theme,
  content: TextContent,
  run?: CharStyle,
  para?: ParagraphStyle,
): ResolvedCharStyle {
  const ts = theme.textStyles;
  const s = {
    ...defined(ts.default.charStyle),
    ...defined(baseStyle(theme, content, para).charStyle),
    ...defined(content.charStyle),
    ...defined(run ?? {}),
  };
  return {
    fontFamily: s.fontFamily ?? "Inter",
    fontSize: s.fontSize ?? 24,
    bold: s.fontWeight != null ? s.fontWeight >= 600 : (s.bold ?? false),
    italic: s.italic ?? false,
    underline: s.underline ?? false,
    strikethrough: s.strikethrough ?? false,
    color: s.color ?? "#000000",
    letterSpacing: s.letterSpacing ?? 0,
    fontWeight: s.fontWeight ?? (s.bold ? 700 : 400),
    baselineShift: s.baselineShift ?? 0,
    capitalization: s.capitalization ?? "none",
    script: s.script ?? "none",
    ligatures: s.ligatures ?? "default",
    outline: s.outline ?? { ...OUTLINE_OFF },
    textShadow: s.textShadow ?? { ...TEXT_SHADOW_OFF },
    highlight: s.highlight ?? "#00000000",
  };
}

export function resolveParagraphStyle(
  theme: Theme,
  content: TextContent,
  para?: ParagraphStyle,
): ResolvedParagraphStyle {
  const ts = theme.textStyles;
  const role = { ...defined(ts.default.paragraphStyle), ...defined(baseStyle(theme, content, para).paragraphStyle) };
  const over = { ...defined(content.paragraphStyle), ...defined(para ?? {}) };
  // Стиль списка темы — между ролью и объектом, как TextStyleCascade в mk-model.
  const list = findListStyle(theme, over.listStyle ?? role.listStyle);
  const s: ParagraphStyle = { ...role, ...(list ? defined(listPart(list.style)) : {}), ...over };
  return {
    align: s.align ?? "left",
    lineSpacing: s.lineSpacing ?? 1,
    spaceBefore: s.spaceBefore ?? 0,
    spaceAfter: s.spaceAfter ?? 0,
    bullet: s.bullet ?? { type: "none" },
    indentPerLevel: s.indentPerLevel ?? 36,
    lineSpacingRule: s.lineSpacingRule ?? "multiple",
    firstLineIndent: s.firstLineIndent ?? 0,
    leftIndent: s.leftIndent ?? 0,
    rightIndent: s.rightIndent ?? 0,
    bulletIndent: s.bulletIndent ?? null,
    textIndent: s.textIndent ?? null,
    bulletColor: s.bulletColor ?? null,
    bulletSize: s.bulletSize ?? 1,
    bulletShift: s.bulletShift ?? 0,
    dropCapLines: s.dropCapLines ?? 0,
    listStyle: s.listStyle ?? null,
    styleName: s.styleName ?? null,
    border: s.border ?? null,
    background: s.background ?? null,
    direction: s.direction ?? null,
  };
}

function without<T extends object>(style: T, keys: string[]): T {
  const copy = { ...style } as Record<string, unknown>;
  for (const k of keys) delete copy[k];
  return copy as T;
}

/** Стиль символов для всего текста объекта: поля уходят с кусков на объект. */
export function applyCharStyle(
  content: TextContent,
  patch: CharStyle,
): TextContent {
  const keys = Object.keys(patch);
  return {
    ...content,
    charStyle: { ...content.charStyle, ...patch },
    body: {
      paragraphs: content.body.paragraphs.map((p) => ({
        ...p,
        runs: p.runs.map((r) => ({ ...r, style: without(r.style, keys) })),
      })),
    },
  };
}

/** Стиль абзаца для всех абзацев объекта. */
export function applyParagraphStyle(
  content: TextContent,
  patch: ParagraphStyle,
): TextContent {
  const keys = Object.keys(patch);
  return {
    ...content,
    paragraphStyle: { ...content.paragraphStyle, ...patch },
    body: {
      paragraphs: content.body.paragraphs.map((p) => ({
        ...p,
        style: without(p.style, keys),
      })),
    },
  };
}

/** Значение поля стиля для всего текста или "mixed", если куски разные. */
/** Тексты всех выделенных объектов: значение общее, только если оно одно у всех. */
type Texts = TextContent | readonly TextContent[];
const listOf = (content: Texts): readonly TextContent[] => (Array.isArray(content) ? content : [content as TextContent]);
function commonOf<V>(content: Texts, valueOf: (one: TextContent) => V | "mixed"): V | "mixed" {
  const values = listOf(content).map(valueOf);
  const first = JSON.stringify(values[0]);
  return values.every((v) => JSON.stringify(v) === first) ? values[0] : "mixed";
}

export function commonCharValue<K extends keyof CharStyle>(
  theme: Theme,
  content: Texts,
  key: K,
): ResolvedCharStyle[K] | "mixed" {
  return commonOf(content, (one) => {
    const runs = one.body.paragraphs
      .flatMap((p) => p.runs.map((r) => ({ r, para: p.style })))
      .filter(({ r }, _, all) => r.text.length > 0 || all.length === 1);
    const values = (runs.length ? runs : [{ r: { text: "", style: {} }, para: one.body.paragraphs[0]?.style }]).map(
      ({ r, para }) => resolveCharStyle(theme, one, r.style, para)[key],
    );
    const first = JSON.stringify(values[0]);
    return values.every((v) => v === values[0] || JSON.stringify(v) === first) ? values[0] : "mixed";
  });
}

export function commonParagraphValue<K extends keyof ParagraphStyle>(
  theme: Theme,
  content: Texts,
  key: K,
): ResolvedParagraphStyle[K] | "mixed" {
  return commonOf(content, (one) => {
    const values = one.body.paragraphs.map((p) =>
      JSON.stringify(resolveParagraphStyle(theme, one, p.style)[key]),
    );
    if (!values.every((v) => v === values[0])) return "mixed";
    return resolveParagraphStyle(theme, one, one.body.paragraphs[0]?.style)[key];
  });
}

/** Цвет маркеров, как их рисует окно: свой цвет абзаца, иначе цвет его первого куска текста. */
export function commonBulletColor(theme: Theme, content: Texts): string | "mixed" {
  return commonOf(content, (one) => {
    const colors = one.body.paragraphs.map(
      (p) => resolveParagraphStyle(theme, one, p.style).bulletColor ?? resolveCharStyle(theme, one, p.runs[0]?.style ?? {}, p.style).color,
    );
    return colors.every((c) => c === colors[0]) ? (colors[0] ?? resolveCharStyle(theme, one, {}).color) : "mixed";
  });
}

// ---------- Стили символов и стиль абзаца темы (вкладка «Текст»)

/** Значение поля стиля у одного абзаца (нужно «Интервалам» и «Макету»). */
export function resolvedParagraphOf(theme: Theme, content: TextContent) {
  return resolveParagraphStyle(theme, content, content.body.paragraphs[0]?.style);
}

/** Имя стиля символов у всех кусков текста: имя, "" (нет) или "mixed". */
export function commonCharStyleName(content: Texts): string | "mixed" {
  return commonOf(content, (one) => {
    const names = one.body.paragraphs
      .flatMap((p) => p.runs)
      .filter((r, _, all) => r.text.length > 0 || all.length === 1)
      .map((r) => r.charStyleName ?? "");
    return names.every((n) => n === names[0]) ? (names[0] ?? "") : "mixed";
  });
}

/**
 * Применить к тексту стиль символов темы (null — «Нет»). Поля, которые стиль
 * задаёт сам, снимаются с кусков: иначе прежняя правка перебивала бы стиль.
 */
export function applyCharStyleName(
  content: TextContent,
  name: string | null,
  theme: Theme,
): TextContent {
  const defined = name ? (theme.charStyles.find((c) => c.name === name)?.style ?? {}) : {};
  const keys = Object.keys(defined);
  return {
    ...content,
    body: {
      paragraphs: content.body.paragraphs.map((p) => ({
        ...p,
        runs: p.runs.map((r) => {
          const { charStyleName: _drop, ...run } = r;
          return {
            ...run,
            style: without(r.style, keys),
            ...(name ? { charStyleName: name } : {}),
          };
        }),
      })),
    },
  };
}

/** Наибольший уровень вложенности абзаца, как у Tab в поле ввода. */
export const MAX_LEVEL = 8;

/** «Увеличить/Уменьшить отступ» для всего текста: уровень каждого абзаца ±1 в пределах 0…8. */
export function shiftParagraphLevels(content: TextContent, delta: number): TextContent {
  return {
    ...content,
    body: {
      paragraphs: content.body.paragraphs.map((p) => ({ ...p, level: Math.max(0, Math.min(MAX_LEVEL, p.level + delta)) })),
    },
  };
}

/** Можно ли сдвинуть уровень: уменьшать — есть абзац глубже нуля, увеличивать — есть абзац мельче предела.
 *  С темой (панель «Текст») увеличивать нельзя у пустого блока — у нового блока с подсказкой «Текст»
 *  Keynote кнопку серит (knQ14-box), а у текста «Без пунктов» уровень растёт, хоть текст и не сдвигается
 *  (knS4-lines-inc1, knS6-space — даже у блока из одного пробела). */
export function canShiftLevels(content: Texts, delta: number, theme?: Theme): boolean {
  return listOf(content).some(
    (t) => !(theme && t.body.paragraphs.every((p) => p.runs.every((r) => !r.text))) && t.body.paragraphs.some((p) => (delta < 0 ? p.level > 0 : p.level < MAX_LEVEL)),
  );
}
