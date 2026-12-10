// Изменит ли что-нибудь «Повторно применить макет»: как в Keynote, пункт серый,
// пока заполнители слайда совпадают с макетом. Повторяет `reapply_slide_layout` ядра:
// заполнитель берёт вид из макета, а текст остаётся свой.
import type { Layout } from "../../bindings/Layout";
import type { Paragraph } from "../../bindings/Paragraph";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { TextRun } from "../../bindings/TextRun";

function textOf(o: SlideObject): TextContent | undefined {
  const c = o.content;
  return c.type === "text" ? c.text : c.type === "shape" ? c.text : undefined;
}

/** Копия заполнителя макета без текста-подсказки (номер слайда сохраняет «#»). */
function placeholderCopy(t: SlideObject): SlideObject {
  const o = structuredClone(t);
  const text = textOf(o);
  if (text && o.placeholder !== "slideNumber") {
    const [first] = text.body.paragraphs;
    text.body.paragraphs = first ? [{ ...first, runs: first.runs.slice(0, 1).map((r) => ({ ...r, text: "" })) }] : [];
  }
  return o;
}

function reapplied(t: SlideObject, cur: SlideObject): SlideObject {
  if (cur.content.type === "image") return { ...cur, frame: t.frame };
  const out = structuredClone(t);
  out.id = cur.id;
  out.name = cur.name;
  const text = textOf(out);
  const own = textOf(cur);
  if (text && own) {
    const first: Paragraph = text.body.paragraphs[0] ?? { runs: [], style: {}, level: 0 };
    const run: TextRun = first.runs[0] ?? { text: "", style: {} };
    text.body.paragraphs = own.body.paragraphs.map((p) => ({ runs: [{ ...run, text: p.runs.map((r) => r.text).join("") }], style: first.style, level: p.level }));
  }
  return out;
}

/** Соседние куски с одним оформлением — один кусок: редактор может их разрезать. */
function mergedRuns(runs: TextRun[]): TextRun[] {
  const out: TextRun[] = [];
  for (const r of runs) {
    const last = out[out.length - 1];
    if (last && canon({ ...last, text: "" }) === canon({ ...r, text: "" })) out[out.length - 1] = { ...last, text: last.text + r.text };
    else out.push(r);
  }
  return out;
}

/** Сравнимый вид: ключи по порядку, пустые поля убраны. */
function canon(v: unknown): string {
  return JSON.stringify(v, (_k, x) =>
    x && typeof x === "object" && !Array.isArray(x)
      ? Object.fromEntries(
          Object.keys(x)
            .sort()
            .filter((k) => x[k] !== undefined && x[k] !== null)
            .map((k) => [k, x[k]]),
        )
      : x,
  );
}

function normalized(o: SlideObject): string {
  const c = structuredClone(o);
  const text = textOf(c);
  if (text) text.body.paragraphs = text.body.paragraphs.map((p) => ({ ...p, runs: mergedRuns(p.runs) }));
  return canon(c);
}

/** Есть ли заполнитель (среди `only`, если задано), который повтор макета изменит. */
export function layoutChanged(slide: Slide, layout: Layout | undefined, only?: ReadonlySet<string>): boolean {
  if (!layout) return false;
  const seen = new Map<string, number>();
  for (const o of slide.objects) {
    if (!o.placeholder) continue;
    const nth = seen.get(o.placeholder) ?? 0;
    seen.set(o.placeholder, nth + 1);
    if (only && !only.has(o.id)) continue;
    const t = layout.objects.filter((l) => l.placeholder === o.placeholder)[nth];
    if (t && normalized(reapplied(placeholderCopy(t), o)) !== normalized(o)) return true;
  }
  return false;
}
