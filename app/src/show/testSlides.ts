// Слайды для тестов показа: только нужные поля.
import type { Build } from "../bindings/Build";
import type { GalleryTransition } from "../bindings/GalleryTransition";
import type { Slide, SlideObject } from "../core/types";

export function textObject(id: string, paragraphs: string[], levels: number[] = []): SlideObject {
  return {
    id,
    content: { type: "text", text: { body: { paragraphs: paragraphs.map((t, i) => ({ runs: [{ text: t, style: {} }], style: {}, level: levels[i] ?? 0 })) } } },
  } as unknown as SlideObject;
}

/** Таблица: строки ячеек; `span` — объединения «строка,столбец» → [столбцов, строк]. */
export function tableObject(id: string, rows: number, columns: number, span: Record<string, [number, number]> = {}): SlideObject {
  const cells = (r: number) => {
    const out = [];
    for (let c = 0; c < columns; c++) {
      const [colSpan, rowSpan] = span[`${r},${c}`] ?? [1, 1];
      out.push({ text: { body: { paragraphs: [] } }, fill: { type: "none" }, colSpan, rowSpan });
      c += colSpan - 1;
    }
    return out;
  };
  return {
    id,
    content: { type: "table", columns: Array(columns).fill(100), rows: Array.from({ length: rows }, (_, r) => ({ height: 40, cells: cells(r) })), headerRows: 0 },
  } as unknown as SlideObject;
}

/** Диаграмма: значения по сериям (null — пустая ячейка). */
export function chartObject(id: string, kind: string, values: (number | null)[][], categories = values[0]?.length ?? 0): SlideObject {
  return {
    id,
    content: { type: "chart", kind, categories: Array.from({ length: categories }, (_, k) => `К${k}`), series: values.map((v, i) => ({ name: `С${i}`, values: v })) },
  } as unknown as SlideObject;
}

/** «Галерея изображений» из `count` кадров. */
export function galleryObject(id: string, count: number, transition?: GalleryTransition): SlideObject {
  const images = Array.from({ length: count }, (_, k) => ({ media: `m${k}`, description: "" }));
  return {
    id,
    frame: { x: 100, y: 100, width: 600, height: 400, rotation: 0 },
    content: { type: "gallery", images, current: 0, captionPerImage: true, ...(transition ? { transition } : {}) },
  } as unknown as SlideObject;
}

export function shapeObject(id: string): SlideObject {
  return { id, content: { type: "shape" } } as unknown as SlideObject;
}

/** Фигура с текстом из абзацев. */
export function shapeTextObject(id: string, paragraphs: string[]): SlideObject {
  const text = (textObject(id, paragraphs).content as { text: unknown }).text;
  return { id, content: { type: "shape", text } } as unknown as SlideObject;
}

export function build(object: string, over: Partial<Build> = {}): Build {
  return {
    id: `b-${object}-${Math.random()}`,
    object,
    phase: "in",
    effect: { type: "dissolve" },
    trigger: { type: "onClick" },
    durationMs: 500,
    delivery: "allAtOnce",
    ...over,
  };
}

export function slide(id: string, over: Partial<Slide> = {}): Slide {
  return { id, layout: "blank", objects: [], notes: "", builds: [], skipped: false, ...over } as Slide;
}
