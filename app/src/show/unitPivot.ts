/**
 * Точка поворота слова или буквы (`<use>`) на время эффекта — начало координат её группы.
 * Класс `show-unit` крутит букву от центра рамки, но у `<use>` WebKit считает эту рамку без его
 * x/y, поэтому эффекты, которые сами считают преобразование в координатах группы
 * («По кругу», «Волшебный сдвиг» по словам и буквам), ставят точку явно и потом снимают её.
 */
export function pinUnitPivot(units: Iterable<SVGElement>): void {
  for (const u of units) Object.assign(u.style, { transformBox: "view-box", transformOrigin: "0 0" });
}

interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

type Ctm = { a: number; b: number; c: number; d: number; e: number; f: number };

/**
 * Точка поворота каждой буквы — центр её рамки (`boxes` — в координатах обёртки `wrap`),
 * пересчитанный в координаты родителя `<use>`. Так буква крутится и растёт вокруг себя, как у Keynote.
 */
export function pinUnitCentres(wrap: SVGGraphicsElement, units: SVGElement[][], boxes: Box[]): void {
  const w = wrap.getCTM?.() as Ctm | null;
  if (!w) return;
  units.forEach((group, i) => {
    const box = boxes[i];
    if (!box) return;
    const cx = box.x + box.w / 2;
    const cy = box.y + box.h / 2;
    const sx = w.a * cx + w.c * cy + w.e;
    const sy = w.b * cx + w.d * cy + w.f;
    for (const u of group) {
      const p = (u.parentNode as SVGGraphicsElement | null)?.getCTM?.() as Ctm | null;
      if (!p) continue;
      const det = p.a * p.d - p.b * p.c;
      if (!det) continue;
      const dx = sx - p.e;
      const dy = sy - p.f;
      const x = (p.d * dx - p.c * dy) / det;
      const y = (-p.b * dx + p.a * dy) / det;
      Object.assign(u.style, { transformBox: "view-box", transformOrigin: `${round(x)}px ${round(y)}px` });
    }
  });
}

const span = (boxes: (Box | undefined)[]) => {
  let x0 = Infinity, y0 = Infinity, x1 = -Infinity, y1 = -Infinity;
  for (const b of boxes) {
    if (!b) continue;
    x0 = Math.min(x0, b.x);
    y0 = Math.min(y0, b.y);
    x1 = Math.max(x1, b.x + b.w);
    y1 = Math.max(y1, b.y + b.h);
  }
  return { x: (x0 + x1) / 2, y: (y0 + y1) / 2 };
};

/** Доля пути от середины строки к середине куска (замер K80: точка в 35–45 точках кадра от куска, куски держатся у строки). */
const CHUNK_PULL = 0.7;

/**
 * Точки «Кручения и масштабирования»: буквы куска крутятся вокруг точки между серединой строки и серединой
 * куска (кадры K80: кусок крупный и чуть отнесён от строки). `boxes` — рамки букв в координатах обёртки,
 * `chunks` — номера букв по кускам.
 */
export function chunkCentres(boxes: Box[], chunks: number[][]): Box[] {
  const out: Box[] = [];
  if (boxes.length === 0) return out;
  const line = span(boxes);
  for (const chunk of chunks) {
    const c = span(chunk.map((i) => boxes[i]));
    const p = { x: round(line.x + CHUNK_PULL * (c.x - line.x)), y: round(line.y + CHUNK_PULL * (c.y - line.y)), w: 0, h: 0 };
    for (const i of chunk) if (boxes[i]) out[i] = p;
  }
  return out;
}

function round(v: number): number {
  return Math.round(v * 100) / 100;
}

/** Вернуть букве поворот от центра рамки (класс `show-unit`). */
export function releaseUnitPivot(units: Iterable<SVGElement>): void {
  for (const u of units) Object.assign(u.style, { transformBox: "", transformOrigin: "" });
}
