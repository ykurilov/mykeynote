// Тонкий серый контур заполнителя в редакторе, как в Keynote: только у пустых
// заполнителей текста (пусто или нетронутая подсказка макета). В показе и PDF
// его нет — рисует только холст редактора.
import type { Layout } from "../../bindings/Layout";
import type { SlideObject } from "../../bindings/SlideObject";

const TEXT_PLACEHOLDERS = new Set(["title", "subtitle", "body"]);

const textOf = (o: SlideObject): string | null =>
  o.content.type === "text" ? o.content.text.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n") : null;

export function showsPlaceholderOutline(o: SlideObject, layout: Layout | undefined): boolean {
  if (!o.placeholder || !TEXT_PLACEHOLDERS.has(o.placeholder)) return false;
  const text = textOf(o);
  if (text === null) return false;
  if (text.trim() === "") return true;
  const prompt = layout?.objects.find((l) => l.placeholder === o.placeholder);
  return prompt ? textOf(prompt) === text : false;
}
