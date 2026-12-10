// «Вид › Структура» Keynote 14.5: слева вместо ленты миниатюр — колонка строк.
// У слайда строка заголовка (текст заполнителя заголовка) и строки пунктов
// (абзацы заполнителя тела). Вид хранится в документе, в историю отмены не встаёт.
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import type { ViewSettings } from "../../bindings/ViewSettings";

/** Замер Keynote 14.5, точки окна. */
export const OUTLINE = {
  widthMin: 271,
  widthMax: 460,
  row: 26,
  /** Каждый уровень пункта сдвигает его вправо. */
  levelIndent: 12,
} as const;

/** Утянул уже этого — колонка сворачивается («Только слайд»). */
const HIDE_BELOW = OUTLINE.widthMin / 2;

export const outlineOn = (view: ViewSettings | undefined): boolean => view?.outline ?? false;

export const clampOutlineWidth = (w: number): number => Math.round(Math.min(OUTLINE.widthMax, Math.max(OUTLINE.widthMin, w)));
export const outlineWidthOf = (view: ViewSettings | undefined): number => clampOutlineWidth(view?.outlineWidth ?? OUTLINE.widthMin);

/** Куда пришла колонка, когда край утянули на `dx` от ширины `startWidth`. */
export function dragOutline(startWidth: number, dx: number): { width: number; hidden: boolean } {
  const raw = startWidth + dx;
  return raw < HIDE_BELOW ? { width: startWidth, hidden: true } : { width: clampOutlineWidth(raw), hidden: false };
}

export interface OutlinePatch {
  on?: boolean;
  width?: number;
  navigatorHidden?: boolean;
}

/** Вид с изменённой структурой: включённая выключает световой стол и разворачивает колонку; исходная ширина не пишется. */
export function withOutline(view: ViewSettings, patch: OutlinePatch): ViewSettings {
  const { outline: _on, outlineWidth: _w, lightTable: _lt, ...rest } = view;
  const on = patch.on ?? outlineOn(view);
  const width = patch.width === undefined ? outlineWidthOf(view) : clampOutlineWidth(patch.width);
  const navigatorHidden = patch.navigatorHidden ?? (patch.on ? false : view.navigatorHidden);
  return {
    ...rest,
    navigatorHidden,
    ...(!on && view.lightTable ? { lightTable: true } : {}),
    ...(on ? { outline: true } : {}),
    ...(width !== OUTLINE.widthMin ? { outlineWidth: width } : {}),
  };
}

/** Строка структуры. `paragraph` -1 — весь заголовок; `object` null — править нечего (нет заполнителя или он заперт). */
export interface OutlineLine {
  slide: string;
  object: string | null;
  paragraph: number;
  level: number;
  text: string;
}

export interface OutlineSlide {
  slide: string;
  number: number;
  title: OutlineLine;
  items: OutlineLine[];
}

function placeholderText(objects: readonly SlideObject[], kind: "title" | "body"): { object: SlideObject; text: TextContent } | null {
  for (const o of objects) {
    if (o.placeholder !== kind) continue;
    if (o.content.type === "text") return { object: o, text: o.content.text };
    if (o.content.type === "shape" && o.content.text) return { object: o, text: o.content.text };
  }
  return null;
}

const paragraphText = (p: TextContent["body"]["paragraphs"][number]): string => p.runs.map((r) => r.text).join("");

export function outlineSlides(slides: readonly Pick<Slide, "id" | "objects">[]): OutlineSlide[] {
  return slides.map((s, i) => {
    const title = placeholderText(s.objects, "title");
    const body = placeholderText(s.objects, "body");
    const editable = (o: SlideObject | undefined) => (o && !o.locked ? o.id : null);
    const items: OutlineLine[] = [];
    // Пустое тело (одна подсказка макета) строк не даёт; иначе пустой пункт — тоже строка, как у Keynote после Return.
    const paragraphs = body?.text.body.paragraphs ?? [];
    if (paragraphs.some((p) => paragraphText(p) !== "")) {
      paragraphs.forEach((p, paragraph) => items.push({ slide: s.id, object: editable(body!.object), paragraph, level: p.level, text: paragraphText(p) }));
    }
    return {
      slide: s.id,
      number: i + 1,
      title: {
        slide: s.id,
        object: editable(title?.object),
        paragraph: -1,
        level: 0,
        text: title ? title.text.body.paragraphs.map(paragraphText).join("\n") : "",
      },
      items,
    };
  });
}

type Para = TextContent["body"]["paragraphs"][number];

/** Абзац с новым текстом: меняется только правленая часть (общие начало и конец остаются в своих кусках
 * со своими стилями), вставка берёт стиль куска, в котором стоит. Куски, ставшие пустыми, уходят. */
function retext(p: Para, value: string): Para {
  const old = paragraphText(p);
  if (old === value) return p;
  if (p.runs.length === 0) return { ...p, runs: [{ text: value, style: {} } as Para["runs"][number]] };
  let head = 0;
  while (head < old.length && head < value.length && old[head] === value[head]) head++;
  let tail = 0;
  while (tail < old.length - head && tail < value.length - head && old[old.length - 1 - tail] === value[value.length - 1 - tail]) tail++;
  const from = head;
  const to = old.length - tail;
  const insert = value.slice(head, value.length - tail);
  // Вставка — в кусок, где начинается правка; на стыке кусков — в предыдущий (как набор в конце слова).
  let at = 0;
  let host = 0;
  for (let i = 0, pos = 0; i < p.runs.length; i++) {
    const end = pos + p.runs[i].text.length;
    if (from > pos && from <= end) { host = i; at = pos; break; }
    if (from === 0 && i === 0) { host = 0; at = 0; break; }
    pos = end;
  }
  const runs: Para["runs"] = [];
  for (let i = 0, pos = 0; i < p.runs.length; i++) {
    const r = p.runs[i];
    const end = pos + r.text.length;
    let text = r.text.slice(0, Math.max(0, Math.min(r.text.length, from - pos))) + r.text.slice(Math.max(0, Math.min(r.text.length, to - pos)));
    if (i === host) {
      const cut = Math.max(0, from - at);
      text = text.slice(0, cut) + insert + text.slice(cut);
    }
    if (text === r.text) runs.push(r);
    else if (text) runs.push({ ...r, text });
    pos = end;
  }
  return { ...p, runs: runs.length ? runs : [{ ...p.runs[0], text: "" }] };
}

/** Return в пункте: абзац режется по курсору `at` (в символах), хвост — новый пункт того же уровня. */
export function withSplitParagraph(text: TextContent, paragraph: number, at: number): TextContent {
  const paragraphs = text.body.paragraphs;
  const p = paragraphs[paragraph];
  if (!p) return text;
  const value = paragraphText(p);
  const head = retext(p, value.slice(0, at));
  // Хвост — без начала: общий конец остаётся в своих кусках; пустой хвост берёт стиль последнего куска.
  const tailText = value.slice(at);
  const last = p.runs[p.runs.length - 1];
  const tail = tailText ? retext(p, tailText) : { ...p, runs: [last ? { ...last, text: "" } : ({ text: "", style: {} } as Para["runs"][number])] };
  return { ...text, body: { ...text.body, paragraphs: [...paragraphs.slice(0, paragraph), head, tail, ...paragraphs.slice(paragraph + 1)] } };
}

/**
 * Перетаскивание слайда в «Структуре», как в Keynote (кадры o7, o8): черта — на ближней к мыши границе строк,
 * в том числе между пунктами. Граница перед заголовком слайда — место перед ним; граница внутри
 * пунктов слайда — место за этим слайдом. `top` — где рисовать черту, `toIndex` — номер для moveSlides без самого слайда.
 */
export function outlineDropIndex(rows: readonly { top: number; height: number; slide: number; title: boolean }[], from: number, y: number): { top: number; toIndex: number } | null {
  if (!rows.length) return null;
  const last = rows[rows.length - 1];
  const edges = [...rows.map((r) => ({ top: r.top, at: r.title ? r.slide : r.slide + 1 })), { top: last.top + last.height, at: last.slide + 1 }];
  let best = edges[0];
  for (const e of edges) if (Math.abs(e.top - y) < Math.abs(best.top - y)) best = e;
  return { top: best.top, toIndex: best.at > from ? best.at - 1 : best.at };
}

/** Строка колонки на экране: заголовок или пункт (`paragraph` и `level` — у пунктов). */
export interface OutlineRowBox {
  top: number;
  height: number;
  slide: number;
  title: boolean;
  paragraph?: number;
  level?: number;
}

/** Тащимый пункт: слайд, абзац, сколько строк с подпунктами, его уровень. */
export interface OutlineItemDrag {
  slide: number;
  paragraph: number;
  count: number;
  level: number;
}

/**
 * Перетаскивание пункта в «Структуре»: черта на ближней к мыши границе строк. Граница перед заголовком —
 * конец пунктов слайда над ним (над первым заголовком места нет), граница перед пунктом — место перед ним,
 * последняя граница — конец пунктов последнего слайда; внутрь своих подпунктов нельзя. Уровень — `level`
 * (его просит мышь), но не глубже шага от пункта над местом; в начале пунктов — только верхний.
 * `before` — номер абзаца до переноса, как у moveItems.
 */
export function outlineItemDrop(
  rows: readonly OutlineRowBox[],
  from: OutlineItemDrag,
  y: number,
  level: number,
): { top: number; toSlide: number; before: number; level: number; asSlide: boolean } | null {
  if (!rows.length) return null;
  const inBlock = (r: OutlineRowBox) => !r.title && r.slide === from.slide && r.paragraph! >= from.paragraph && r.paragraph! < from.paragraph + from.count;
  const itemsOf = (slide: number) => rows.filter((r) => !r.title && r.slide === slide).length;
  const edges: { top: number; slide: number; before: number; row: number }[] = [];
  rows.forEach((r, i) => {
    if (r.title) {
      if (r.slide > 0) edges.push({ top: r.top, slide: r.slide - 1, before: itemsOf(r.slide - 1), row: i });
    } else if (!(inBlock(r) && r.paragraph! > from.paragraph)) {
      edges.push({ top: r.top, slide: r.slide, before: r.paragraph!, row: i });
    }
  });
  const last = rows[rows.length - 1];
  edges.push({ top: last.top + last.height, slide: last.slide, before: itemsOf(last.slide), row: rows.length });
  if (!edges.length) return null;
  let best = edges[0];
  for (const e of edges) if (Math.abs(e.top - y) < Math.abs(best.top - y)) best = e;
  // Пункт над местом — без самого тащимого пункта; заголовок — начало пунктов.
  let above: OutlineRowBox | null = null;
  for (let i = best.row - 1; i >= 0; i--) {
    const r = rows[i];
    if (r.title) break;
    if (inBlock(r)) continue;
    above = r;
    break;
  }
  const max = above ? (above.level ?? 0) + 1 : 0;
  // Как в Keynote: левее верхнего уровня пункт становится слайдом сразу за слайдом места.
  return { top: best.top, toSlide: best.slide, before: best.before, level: Math.max(0, Math.min(max, level)), asSlide: level < 0 };
}

/**
 * Номер первого перенесённого абзаца после moveItems: в своём слайде ниже себя место сдвигается на размер блока;
 * тело чужого слайда из одних пустых абзацев заменяется, и пункты встают с начала. `targetItems` — пункты слайда,
 * куда бросили, до переноса.
 */
export function outlineMovedAt(targetItems: readonly OutlineLine[], from: OutlineItemDrag, sameSlide: boolean, before: number): number {
  if (sameSlide) return before > from.paragraph ? before - from.count : before;
  return targetItems.every((t) => t.text === "") ? 0 : before;
}

/** Текст с заменённым абзацем `paragraph` (-1 — весь текст, строки по абзацам). Стили кусков сохраняются. */
export function withParagraphText(text: TextContent, paragraph: number, value: string): TextContent {
  const paragraphs = text.body.paragraphs;
  if (paragraph < 0) {
    const lines = value.split("\n");
    const template = paragraphs[0] ?? ({ runs: [{ text: "", style: {} }], style: {}, level: 0 } as unknown as Para);
    const next = lines.map((line, i) => retext(paragraphs[i] ?? { ...template, runs: [{ ...template.runs[0], text: "" }] }, line));
    return { ...text, body: { ...text.body, paragraphs: next } };
  }
  return { ...text, body: { ...text.body, paragraphs: paragraphs.map((p, i) => (i === paragraph ? retext(p, value) : p)) } };
}
