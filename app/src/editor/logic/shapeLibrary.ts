// Каталог окна «Фигура»: разделы и фигуры в порядке Keynote, поиск по названиям и словам.
// Данные — data/shapeLibrary.json (собирает tools/shape-library/build.py); тот же файл читает агент.
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";
import library from "../data/shapeLibrary.json";
import type { ShapeKind } from "./objects";

export interface ShapeCategory {
  id: string;
  name: string;
}

export interface LibraryShape {
  name: string;
  category: string;
  /** Вид фигуры редактора у «Основных»: вставка как кнопкой панели. */
  kind?: ShapeKind;
  geometry: ShapeGeometry;
  /** Пропорции рисунка: ширина и высота. */
  aspect?: [number, number];
  keywords?: string[];
}

type StoredShape = Omit<LibraryShape, "geometry"> & { geometry?: ShapeGeometry; icon?: string };
const data = library as unknown as {
  categories: ShapeCategory[];
  shapes: StoredShape[];
  /** Общие контуры значков: путь в долях рамки, ширина и высота. */
  paths: Record<string, [string, number, number]>;
};

/** Фигура со ссылкой на общий контур получает его как обычный редактируемый путь. */
function resolve({ icon, ...s }: StoredShape): LibraryShape {
  if (!icon) return s as LibraryShape;
  const [d, w, h] = data.paths[icon];
  return { ...s, geometry: { type: "path", d }, aspect: [w, h] };
}

export const SHAPE_CATEGORIES: readonly ShapeCategory[] = data.categories;
export const LIBRARY_SHAPES: readonly LibraryShape[] = data.shapes.map(resolve);

export const shapesIn = (category: string) => LIBRARY_SHAPES.filter((s) => s.category === category);

/** Сравнение без регистра, «ё» как «е», неразрывный пробел как обычный. */
export const normalizeShapeQuery = (s: string) => s.toLocaleLowerCase("ru").replace(/ё/g, "е").replace(/ /g, " ").trim();

/** Найденная фигура с подписью, как в поиске Keynote: название или подошедшее слово поиска. */
export type FoundShape = LibraryShape & { caption: string };

/** Порядок подписей Keynote: по алфавиту, числа — по величине («Стрелка 2» раньше «Стрелка 10»). То же в агенте. */
export function compareCaptions(a: string, b: string): number {
  const chunks = (s: string) => normalizeShapeQuery(s).match(/\d+|\D+/g) ?? [];
  const [x, y] = [chunks(a), chunks(b)];
  for (let i = 0; i < Math.min(x.length, y.length); i++) {
    const [p, q] = [x[i], y[i]];
    const both = /^\d/.test(p) && /^\d/.test(q);
    const c = both ? Number(p) - Number(q) : p < q ? -1 : p > q ? 1 : 0;
    if (c !== 0) return c;
  }
  return x.length - y.length;
}

/**
 * Поиск окна «Фигура», как у Keynote: слово названия или слово поиска начинается с запроса;
 * «Основные» тоже ищутся; фигура из двух разделов — один раз; подпись — название, если подошло оно,
 * иначе самое короткое подошедшее слово с прописной; по подписи по алфавиту.
 */
export function searchShapes(query: string): FoundShape[] {
  const q = normalizeShapeQuery(query);
  if (!q) return [];
  const starts = (text: string) => {
    const t = normalizeShapeQuery(text);
    return t.startsWith(q) || t.split(/[\s-]+/).some((w) => w.startsWith(q));
  };
  const seen = new Set<string>();
  const found: FoundShape[] = [];
  for (const s of LIBRARY_SHAPES) {
    const word = starts(s.name) ? s.name : (s.keywords ?? []).filter(starts).sort((a, b) => a.length - b.length)[0];
    if (word === undefined) continue;
    const same = `${s.name}\n${JSON.stringify(s.geometry)}`;
    if (seen.has(same)) continue;
    seen.add(same);
    found.push({ ...s, caption: word === s.name ? word : word.charAt(0).toLocaleUpperCase("ru") + word.slice(1) });
  }
  return found.sort((a, b) => compareCaptions(a.caption, b.caption));
}

/** Название фигуры из библиотеки по её форме — так Keynote называет безымянную фигуру в окне «Порядок» (замер K96).
 *  Совпадение по виду, а у контура, многоугольника и звезды — ещё по контуру, числу сторон и лучей. */
export function libraryShapeName(g: ShapeGeometry): string | null {
  if (g.type === "line") return null;
  const same = (s: ShapeGeometry): boolean => {
    if (s.type !== g.type) return false;
    if (s.type === "path" && g.type === "path") return s.d === g.d;
    if (s.type === "polygon" && g.type === "polygon") return s.sides === g.sides;
    if (s.type === "star" && g.type === "star") return s.points === g.points;
    return true;
  };
  return LIBRARY_SHAPES.find((s) => same(s.geometry))?.name ?? null;
}
