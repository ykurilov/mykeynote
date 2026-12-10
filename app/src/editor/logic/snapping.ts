// Направляющие выравнивания: края и центры слайда и других объектов.
import type { Size } from "../../bindings/Size";
import type { SlideGuide } from "../../bindings/SlideGuide";
import type { Rect } from "./geometry";

export interface Guide {
  orientation: "vertical" | "horizontal";
  /** x для вертикальной линии, y для горизонтальной. */
  position: number;
  /** Протяжённость линии вдоль другой оси. */
  from: number;
  to: number;
  /** Стрелка равного промежутка (Keynote, замер k76): от края соседа до края объекта, from–to — вдоль линии. */
  spacing?: true;
  /** Стрелка согласованного размера (замер k82): position — верх объекта (ширина) или левый край (высота), рисуется снаружи. */
  size?: true;
}

/** Флажки направляющих выравнивания из «Настроек › Линейки». */
export interface GuideOptions {
  centres: boolean;
  edges: boolean;
  sizes: boolean;
  spacing: boolean;
}

/** Как в Keynote по умолчанию (замер k81): по центру, размеры и интервалы включены, по краям выключено. */
export const KEYNOTE_GUIDES: GuideOptions = { centres: true, edges: false, sizes: true, spacing: true };

export interface SnapResult {
  dx: number;
  dy: number;
  guides: Guide[];
}

interface Line {
  position: number;
  /** Отрезок другой оси, где есть объект с этой линией. */
  from: number;
  to: number;
}

/** Положения линий отрезка по флажкам: центр и (или) края. */
function points(start: number, size: number, o: GuideOptions): number[] {
  return [...(o.edges ? [start] : []), ...(o.centres ? [start + size / 2] : []), ...(o.edges ? [start + size] : [])];
}

/** Линии слайда и других объектов — по центрам и (или) краям, как велят флажки. */
function targetLines(candidates: Rect[], slide: Size, axis: "x" | "y", o: GuideOptions): Line[] {
  const lines: Line[] = [];
  const along = axis === "x" ? slide.height : slide.width;
  for (const p of points(0, axis === "x" ? slide.width : slide.height, o)) {
    lines.push({ position: p, from: 0, to: along });
  }
  for (const r of candidates) {
    const [start, size, oStart, oSize] =
      axis === "x"
        ? [r.x, r.width, r.y, r.height]
        : [r.y, r.height, r.x, r.width];
    for (const p of points(start, size, o))
      lines.push({ position: p, from: oStart, to: oStart + oSize });
  }
  return lines;
}

/** Линии самого перемещаемого объекта — те же, что ищутся у других. */
const ownLines = (r: Rect, axis: "x" | "y", o: GuideOptions) =>
  axis === "x" ? points(r.x, r.width, o) : points(r.y, r.height, o);

function bestShift(
  values: number[],
  lines: Line[],
  threshold: number,
): number | null {
  let best: number | null = null;
  for (const v of values) {
    for (const l of lines) {
      const d = l.position - v;
      if (
        Math.abs(d) <= threshold &&
        (best === null || Math.abs(d) < Math.abs(best))
      )
        best = d;
    }
  }
  return best;
}

const EPS = 0.01;

function guidesFor(
  r: Rect,
  values: number[],
  lines: Line[],
  axis: "x" | "y",
): Guide[] {
  const out: Guide[] = [];
  const [oStart, oSize] = axis === "x" ? [r.y, r.height] : [r.x, r.width];
  for (const v of values) {
    const hits = lines.filter((l) => Math.abs(l.position - v) < EPS);
    if (hits.length === 0) continue;
    const from = Math.min(oStart, ...hits.map((h) => h.from));
    const to = Math.max(oStart + oSize, ...hits.map((h) => h.to));
    const g: Guide = {
      orientation: axis === "x" ? "vertical" : "horizontal",
      position: hits[0].position,
      from,
      to,
    };
    if (!out.some((o) => o.position === g.position)) out.push(g);
  }
  return out;
}

/** Свои направляющие слайда как линии прилипания (Keynote 14.5, k103, k104): к ним тянутся те же точки объекта,
 *  что и к другим объектам, и даже при скрытых направляющих. Своей жёлтой линии выравнивания им не нужно — линия уже на холсте. */
const guideLines = (guides: readonly SlideGuide[], slide: Size, axis: "x" | "y"): Line[] =>
  guides
    .filter((g) => (g.axis === "vertical") === (axis === "x"))
    .map((g) => ({ position: g.position, from: 0, to: axis === "x" ? slide.height : slide.width }));

/** Сдвиг, чтобы перемещаемый объект прилип к ближайшей линии, и линии для показа.
 *  Как в Keynote по умолчанию (настройки «Линейки», замер k81): линии только по центрам объектов и слайда,
 *  по краям выключены — край к краю не прилипает, и одинаковые объекты в ряд дают одну среднюю линию (k77). */
export function snapMove(
  moving: Rect,
  candidates: Rect[],
  slide: Size,
  threshold: number,
  o: GuideOptions = KEYNOTE_GUIDES,
  slideGuides: readonly SlideGuide[] = [],
): SnapResult {
  const xl = targetLines(candidates, slide, "x", o);
  const yl = targetLines(candidates, slide, "y", o);
  const gaps = (axis: "x" | "y") => (o.spacing ? [equalGapShift(moving, candidates, axis, threshold), ...chainGapShifts(moving, candidates, axis, threshold)] : []);
  const dx = gaps("x").reduce(closer, bestShift(ownLines(moving, "x", o), [...xl, ...guideLines(slideGuides, slide, "x")], threshold)) ?? 0;
  const dy = gaps("y").reduce(closer, bestShift(ownLines(moving, "y", o), [...yl, ...guideLines(slideGuides, slide, "y")], threshold)) ?? 0;
  const snapped = { ...moving, x: moving.x + dx, y: moving.y + dy };
  const guides = [
    ...guidesFor(snapped, ownLines(snapped, "x", o), xl, "x"),
    ...guidesFor(snapped, ownLines(snapped, "y", o), yl, "y"),
    ...(o.spacing ? [...spacingArrows(snapped, candidates, "x"), ...spacingArrows(snapped, candidates, "y")] : []),
  ];
  return { dx, dy, guides };
}

const closer = (a: number | null, b: number | null) =>
  a === null ? b : b === null || Math.abs(a) <= Math.abs(b) ? a : b;

/** Отрезок оси: начало и конец. */
const span = (r: Rect, axis: "x" | "y") =>
  axis === "x" ? [r.x, r.x + r.width] : [r.y, r.y + r.height];

/** Ближайшие соседи до и после объекта вдоль оси — только те, что стоят напротив (перекрываются по другой оси). */
function neighbours(r: Rect, candidates: Rect[], axis: "x" | "y") {
  const other = axis === "x" ? "y" : "x";
  const [start, end] = span(r, axis);
  const [oStart, oEnd] = span(r, other);
  let before: Rect | null = null;
  let after: Rect | null = null;
  for (const c of candidates) {
    const [cStart, cEnd] = span(c, axis);
    const [coStart, coEnd] = span(c, other);
    if (coEnd <= oStart || coStart >= oEnd) continue;
    if (cEnd <= start + EPS && (!before || cEnd > span(before, axis)[1])) before = c;
    if (cStart >= end - EPS && (!after || cStart < span(after, axis)[0])) after = c;
  }
  return { before, after };
}

/** Сдвиг, после которого промежутки до соседей по обе стороны равны, — если он не больше порога.
 *  Целый: кадр ставится на целые точки, при нечётной разнице промежутки расходятся на 1 пт. */
function equalGapShift(r: Rect, candidates: Rect[], axis: "x" | "y", threshold: number): number | null {
  const { before, after } = neighbours(r, candidates, axis);
  if (!before || !after) return null;
  const [start, end] = span(r, axis);
  const d = (span(after, axis)[0] - end - (start - span(before, axis)[1])) / 2;
  return Math.abs(d) <= threshold ? Math.round(d) : null;
}

/** Промежутки соседних пар по обе стороны: сосед и его сосед дальше по той же оси (Keynote, замер k77). */
function chainPairs(r: Rect, candidates: Rect[], axis: "x" | "y") {
  const { before, after } = neighbours(r, candidates, axis);
  const rest = candidates.filter((c) => c !== before && c !== after);
  const farBefore = before && neighbours(before, rest, axis).before;
  const farAfter = after && neighbours(after, rest, axis).after;
  return {
    before: before && farBefore ? { near: before, far: farBefore, gap: span(before, axis)[0] - span(farBefore, axis)[1] } : null,
    after: after && farAfter ? { near: after, far: farAfter, gap: span(farAfter, axis)[0] - span(after, axis)[1] } : null,
  };
}

/** Сдвиги, после которых промежуток до соседа равен промежутку соседней пары, — те, что не больше порога. Целые, как и у равных промежутков. */
function chainGapShifts(r: Rect, candidates: Rect[], axis: "x" | "y", threshold: number): number[] {
  const [start, end] = span(r, axis);
  const { before, after } = chainPairs(r, candidates, axis);
  const shifts: number[] = [];
  if (before && before.gap > EPS) shifts.push(span(before.near, axis)[1] + before.gap - start);
  if (after && after.gap > EPS) shifts.push(span(after.near, axis)[0] - after.gap - end);
  return shifts.filter((d) => Math.abs(d) <= threshold).map(Math.round);
}

/** Стрелки равных промежутков: от края соседа до края объекта, по середине общей части по другой оси.
 *  Равными считаются промежутки с разницей до 1 пт — столько остаётся после целого сдвига; вплотную (0) стрелок нет, как в Keynote. */
function equalGapArrows(r: Rect, candidates: Rect[], axis: "x" | "y"): Guide[] {
  const { before, after } = neighbours(r, candidates, axis);
  if (!before || !after) return [];
  const [start, end] = span(r, axis);
  const [bEnd, aStart] = [span(before, axis)[1], span(after, axis)[0]];
  if (Math.abs(start - bEnd - (aStart - end)) > 1 + EPS || Math.min(start - bEnd, aStart - end) < EPS) return [];
  const other = axis === "x" ? "y" : "x";
  const middle = (c: Rect) => {
    const [o1, o2] = span(r, other);
    const [c1, c2] = span(c, other);
    return (Math.max(o1, c1) + Math.min(o2, c2)) / 2;
  };
  const orientation = axis === "x" ? "horizontal" : "vertical";
  return [
    { orientation, position: middle(before), from: bEnd, to: start, spacing: true },
    { orientation, position: middle(after), from: end, to: aStart, spacing: true },
  ];
}

/** Все стрелки промежутков по оси: между соседями и цепочки, без повторов, слева направо (сверху вниз). */
function spacingArrows(r: Rect, candidates: Rect[], axis: "x" | "y"): Guide[] {
  const all = [...equalGapArrows(r, candidates, axis), ...chainGapArrows(r, candidates, axis)];
  const unique = all.filter((g, i) => all.findIndex((h) => h.from === g.from && h.to === g.to) === i);
  return unique.sort((a, b) => a.from - b.from);
}

/** Стрелки цепочки: промежуток соседней пары и равный ему (до 1 пт) промежуток до объекта. */
function chainGapArrows(r: Rect, candidates: Rect[], axis: "x" | "y"): Guide[] {
  const [start, end] = span(r, axis);
  const { before, after } = chainPairs(r, candidates, axis);
  const orientation = axis === "x" ? "horizontal" : "vertical";
  const arrow = (a: Rect, b: Rect, from: number, to: number): Guide => ({ orientation, position: overlapMiddle(a, b, axis), from, to, spacing: true });
  const out: Guide[] = [];
  if (before && before.gap > EPS && Math.abs(start - span(before.near, axis)[1] - before.gap) <= 1 + EPS)
    out.push(arrow(before.far, before.near, span(before.far, axis)[1], span(before.near, axis)[0]), arrow(before.near, r, span(before.near, axis)[1], start));
  if (after && after.gap > EPS && Math.abs(span(after.near, axis)[0] - end - after.gap) <= 1 + EPS)
    out.push(arrow(r, after.near, end, span(after.near, axis)[0]), arrow(after.near, after.far, span(after.near, axis)[1], span(after.far, axis)[0]));
  return out;
}

/** Середина общей части двух объектов по другой оси — там стоит стрелка промежутка между ними. */
function overlapMiddle(a: Rect, b: Rect, axis: "x" | "y"): number {
  const other = axis === "x" ? "y" : "x";
  const [a1, a2] = span(a, other);
  const [b1, b2] = span(b, other);
  return (Math.max(a1, b1) + Math.min(a2, b2)) / 2;
}

export interface MovingEdges {
  left: boolean;
  right: boolean;
  top: boolean;
  bottom: boolean;
}

/** Прилипание сторон, которые тянут ручкой (рамка без поворота). */
export function snapResizeEdges(
  rect: Rect,
  moving: MovingEdges,
  candidates: Rect[],
  slide: Size,
  threshold: number,
  o: GuideOptions = KEYNOTE_GUIDES,
): { rect: Rect; guides: Guide[] } {
  const xl = targetLines(candidates, slide, "x", o);
  const yl = targetLines(candidates, slide, "y", o);
  let { x, y, width, height } = rect;
  // Край прилипает к линии выравнивания, к равному промежутку или к размеру другого объекта — что ближе.
  const snapOne = (v: number, lines: Line[], axis: "x" | "y", edge: "start" | "end") =>
    [o.spacing ? edgeSpacingShift(rect, candidates, axis, edge, threshold) : null, o.sizes ? sizeShift(rect, candidates, axis, edge, threshold) : null]
      .reduce(closer, bestShift([v], lines, threshold)) ?? 0;
  if (moving.right) width += snapOne(x + width, xl, "x", "end");
  if (moving.left) {
    const d = snapOne(x, xl, "x", "start");
    x += d;
    width -= d;
  }
  if (moving.bottom) height += snapOne(y + height, yl, "y", "end");
  if (moving.top) {
    const d = snapOne(y, yl, "y", "start");
    y += d;
    height -= d;
  }
  const r = { x, y, width, height };
  const xs = [moving.left ? x : null, moving.right ? x + width : null].filter(
    (v): v is number => v !== null,
  );
  const ys = [moving.top ? y : null, moving.bottom ? y + height : null].filter(
    (v): v is number => v !== null,
  );
  return {
    rect: r,
    guides: [
      ...guidesFor(r, xs, xl, "x"),
      ...guidesFor(r, ys, yl, "y"),
      ...(o.spacing ? spacingGuides(r, candidates) : []),
      ...(o.sizes ? sizeArrows(r, candidates, moving) : []),
    ],
  };
}

/** Сдвиг края, после которого ширина (высота) равна ширине (высоте) другого объекта, — ближайший, не больше порога. */
function sizeShift(r: Rect, candidates: Rect[], axis: "x" | "y", edge: "start" | "end", threshold: number): number | null {
  const size = axis === "x" ? r.width : r.height;
  return candidates
    .map((c) => (axis === "x" ? c.width : c.height) - size)
    .map((grow) => (edge === "end" ? grow : -grow))
    .filter((d) => Math.abs(d) <= threshold)
    .reduce<number | null>(closer, null);
}

/** Стрелки согласованных размеров (замер k82): по той оси, что тянут, у объекта и у всех с тем же размером —
 *  ширина над верхом, высота слева. Размер сравнивается в целых точках, каким кадр и встанет. */
function sizeArrows(r: Rect, candidates: Rect[], moving: MovingEdges): Guide[] {
  const shown = { x: Math.round(r.x), y: Math.round(r.y), width: Math.round(r.width), height: Math.round(r.height) };
  const out: Guide[] = [];
  const add = (axis: "x" | "y") => {
    const size = (c: Rect) => (axis === "x" ? c.width : c.height);
    const same = candidates.filter((c) => Math.abs(size(c) - size(shown)) < 0.5);
    if (same.length === 0) return;
    for (const c of [...same, shown])
      out.push(
        axis === "x"
          ? { orientation: "horizontal", position: c.y, from: c.x, to: c.x + c.width, spacing: true, size: true }
          : { orientation: "vertical", position: c.x, from: c.y, to: c.y + c.height, spacing: true, size: true },
      );
  };
  if (moving.left || moving.right) add("x");
  if (moving.top || moving.bottom) add("y");
  return out;
}

/** Угол с сохранением пропорций (Keynote, замеры k78, k84): размер прилипает к равным промежуткам
 *  и к размеру соседа по той оси, где до них ближе; противоположный угол стоит на месте. */
export function snapResizeProportional(rect: Rect, moving: MovingEdges, candidates: Rect[], threshold: number, o: GuideOptions = KEYNOTE_GUIDES): { rect: Rect; guides: Guide[] } {
  const along = (axis: "x" | "y", startMoves: boolean, endMoves: boolean) => {
    if (!startMoves && !endMoves) return null;
    const edge = endMoves ? "end" : "start";
    const d = closer(o.spacing ? edgeSpacingShift(rect, candidates, axis, edge, threshold) : null, o.sizes ? sizeShift(rect, candidates, axis, edge, threshold) : null);
    const size = axis === "x" ? rect.width : rect.height;
    return d === null || size <= 0 ? null : { d, scale: (size + (endMoves ? d : -d)) / size };
  };
  const fit = [along("x", moving.left, moving.right), along("y", moving.top, moving.bottom)]
    .filter((v): v is { d: number; scale: number } => v !== null)
    .sort((a, b) => Math.abs(a.d) - Math.abs(b.d))[0];
  const width = rect.width * (fit?.scale ?? 1);
  const height = rect.height * (fit?.scale ?? 1);
  const r = fit
    ? { x: moving.left ? rect.x + rect.width - width : rect.x, y: moving.top ? rect.y + rect.height - height : rect.y, width, height }
    : rect;
  return { rect: r, guides: [...(o.spacing ? spacingGuides(r, candidates) : []), ...(o.sizes ? sizeArrows(r, candidates, moving) : [])] };
}

/** Стрелки промежутков по обеим осям — по кадру в целых точках, каким он и встанет. */
function spacingGuides(r: Rect, candidates: Rect[]): Guide[] {
  const shown = { x: Math.round(r.x), y: Math.round(r.y), width: Math.round(r.width), height: Math.round(r.height) };
  return [...spacingArrows(shown, candidates, "x"), ...spacingArrows(shown, candidates, "y")];
}

/** Сдвиг одного края, после которого промежуток с его стороны равен промежутку с другой стороны
 *  или промежутку соседней пары, — если он не больше порога. */
function edgeSpacingShift(r: Rect, candidates: Rect[], axis: "x" | "y", edge: "start" | "end", threshold: number): number | null {
  const [start, end] = span(r, axis);
  const { before, after } = neighbours(r, candidates, axis);
  const pairs = chainPairs(r, candidates, axis);
  const targets: number[] = [];
  if (edge === "end" && after) {
    if (before) targets.push(span(after, axis)[0] - (start - span(before, axis)[1]));
    if (pairs.after && pairs.after.gap > EPS) targets.push(span(after, axis)[0] - pairs.after.gap);
  }
  if (edge === "start" && before) {
    if (after) targets.push(span(before, axis)[1] + (span(after, axis)[0] - end));
    if (pairs.before && pairs.before.gap > EPS) targets.push(span(before, axis)[1] + pairs.before.gap);
  }
  const here = edge === "end" ? end : start;
  return targets.map((t) => t - here).filter((d) => Math.abs(d) <= threshold).reduce<number | null>(closer, null);
}

