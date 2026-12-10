// «Стили списков» темы, как list_styles.rs в mk-model: стиль даёт поля списка абзаца,
// свои поля списка — поверх («*» у имени).
import type { Bullet } from "../../bindings/Bullet";
import type { NamedListStyle } from "../../bindings/NamedListStyle";
import type { ParagraphStyle } from "../../bindings/ParagraphStyle";
import type { Theme } from "../../bindings/Theme";
import type { ResolvedParagraphStyle } from "./textStyle";

/** Поля абзаца, которые задаёт стиль списка. */
export const LIST_KEYS = ["bullet", "indentPerLevel", "bulletIndent", "textIndent", "bulletColor", "bulletSize", "bulletShift"] as const;

export function listStylesOf(theme: Theme): NamedListStyle[] {
  return theme.listStyles ?? [];
}

export function findListStyle(theme: Theme, name: string | null | undefined): NamedListStyle | undefined {
  return name == null ? undefined : listStylesOf(theme).find((s) => s.name === name);
}

/** Только поля списка. */
export function listPart(style: ParagraphStyle): ParagraphStyle {
  const out: Record<string, unknown> = {};
  for (const k of LIST_KEYS) if (style[k] != null) out[k] = style[k];
  return out as ParagraphStyle;
}

/** Стиль без своих полей списка («Очистить замену»). */
export function withoutListPart(style: ParagraphStyle): ParagraphStyle {
  const copy = { ...style } as Record<string, unknown>;
  for (const k of LIST_KEYS) delete copy[k];
  return copy as ParagraphStyle;
}

const near = (a: number, b: number) => Math.abs(a - b) <= 1e-6;

/** Отличается ли список абзаца от стиля: сравниваются только поля, которые стиль задаёт. */
export function listDiffersFrom(resolved: ResolvedParagraphStyle, list: ParagraphStyle): boolean {
  const num = (mine: number, theirs: number | undefined) => theirs != null && !near(mine, theirs);
  const opt = (mine: number | null, theirs: number | undefined) => theirs != null && (mine == null || !near(mine, theirs));
  // Без маркера отступ текста не рисуется: незаданный — 0, как в инспекторе (заполнители тем, Keynote 14.5).
  const noMarkerIndent = resolved.bullet.type === "none" ? 0 : null;
  return (
    (list.bullet != null && !sameBullet(list.bullet, resolved.bullet)) ||
    num(resolved.indentPerLevel, list.indentPerLevel) ||
    opt(resolved.bulletIndent, list.bulletIndent) ||
    opt(resolved.textIndent ?? noMarkerIndent, list.textIndent) ||
    (list.bulletColor != null && resolved.bulletColor !== list.bulletColor) ||
    num(resolved.bulletSize, list.bulletSize) ||
    num(resolved.bulletShift, list.bulletShift)
  );
}

function sameBullet(a: Bullet, b: Bullet): boolean {
  if (a.type === "numbered" && b.type === "numbered")
    return a.start === b.start && a.tiered === b.tiered && a.restart === b.restart && a.format.kind === b.format.kind && a.format.wrap === b.format.wrap;
  if (a.type === "char" && b.type === "char") return a.char === b.char;
  return a.type === b.type;
}

export type ListStyleShown = { name: string; modified: boolean };

/**
 * Какой стиль списка показать, как list_style_shown в mk-model: явное имя и «*» при расхождении;
 * без имени — первый совпадающий стиль, иначе «Нет*».
 */
export function listStyleShown(theme: Theme, named: string | null | undefined, resolved: ResolvedParagraphStyle): ListStyleShown | null {
  const styles = listStylesOf(theme);
  const own = findListStyle(theme, named);
  if (own) return { name: own.name, modified: listDiffersFrom(resolved, own.style) };
  const same = styles.find((s) => !listDiffersFrom(resolved, s.style));
  if (same) return { name: same.name, modified: false };
  // Ни имени, ни совпадения (список из pptx): Keynote 14.5 показывает «Нет*» при любом маркере.
  const none = findListStyle(theme, "Нет") ?? styles[0];
  return none ? { name: none.name, modified: true } : null;
}
