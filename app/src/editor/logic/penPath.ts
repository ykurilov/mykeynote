// Контур пера: точки с ручками Безье. Точки — в осях рамки фигуры без поворота
// (для новой фигуры это просто координаты слайда). В модель контур уходит как
// фигура `path`: рамка по контуру и SVG-путь в долях рамки (0..1).
import type { Frame } from "../../bindings/Frame";
import { center, rotatePoint, type Point } from "./geometry";

export interface PenNode {
  x: number;
  y: number;
  /** Ручка, входящая в точку (к предыдущему отрезку). */
  in?: Point;
  /** Ручка, выходящая из точки (к следующему отрезку). */
  out?: Point;
}

export interface PenPath {
  nodes: PenNode[];
  closed: boolean;
}

export type NodeKind = "sharp" | "round";

const lerp = (a: Point, b: Point, t: number): Point => ({ x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t });
const same = (a: Point, b: Point) => Math.abs(a.x - b.x) < 1e-9 && Math.abs(a.y - b.y) < 1e-9;
const at = (n: PenNode): Point => ({ x: n.x, y: n.y });
const num = (v: number) => String(Math.round(v * 10000) / 10000);

/** Отрезки контура: [начало, ручка 1, ручка 2, конец] либо прямая (ручек нет). */
function segments(path: PenPath): { a: number; b: number; cubic: [Point, Point, Point, Point] | null; line: [Point, Point] }[] {
  const n = path.nodes.length;
  const count = path.closed ? n : n - 1;
  const out = [];
  for (let i = 0; i < count; i++) {
    const a = path.nodes[i];
    const b = path.nodes[(i + 1) % n];
    const cubic = a.out || b.in ? ([at(a), a.out ?? at(a), b.in ?? at(b), at(b)] as [Point, Point, Point, Point]) : null;
    out.push({ a: i, b: (i + 1) % n, cubic, line: [at(a), at(b)] as [Point, Point] });
  }
  return out;
}

function cubicAt([p0, p1, p2, p3]: [Point, Point, Point, Point], t: number): Point {
  const u = 1 - t;
  const k0 = u * u * u, k1 = 3 * u * u * t, k2 = 3 * u * t * t, k3 = t * t * t;
  return { x: k0 * p0.x + k1 * p1.x + k2 * p2.x + k3 * p3.x, y: k0 * p0.y + k1 * p1.y + k2 * p2.y + k3 * p3.y };
}

/** Значения t, где кубическая кривая по одной оси достигает края. */
function cubicExtremes(a: number, b: number, c: number, d: number): number[] {
  // Производная: 3[(−a+3b−3c+d)t² + 2(a−2b+c)t + (b−a)].
  const A = -a + 3 * b - 3 * c + d, B = 2 * (a - 2 * b + c), C = b - a;
  if (Math.abs(A) < 1e-12) return Math.abs(B) < 1e-12 ? [] : [-C / B];
  const disc = B * B - 4 * A * C;
  if (disc < 0) return [];
  const s = Math.sqrt(disc);
  return [(-B + s) / (2 * A), (-B - s) / (2 * A)];
}

function bounds(paths: PenPath[]): { x: number; y: number; width: number; height: number } {
  const pts: Point[] = [];
  for (const p of paths) {
    pts.push(...p.nodes.map(at));
    for (const s of segments(p)) {
      if (!s.cubic) continue;
      const c = s.cubic;
      for (const t of [...cubicExtremes(c[0].x, c[1].x, c[2].x, c[3].x), ...cubicExtremes(c[0].y, c[1].y, c[2].y, c[3].y)])
        if (t > 0 && t < 1) pts.push(cubicAt(c, t));
    }
  }
  const xs = pts.map((p) => p.x), ys = pts.map((p) => p.y);
  const x = Math.min(...xs), y = Math.min(...ys);
  return { x, y, width: Math.max(...xs) - x, height: Math.max(...ys) - y };
}

/**
 * Контур → рамка и путь фигуры. `rotation` — поворот фигуры; `previous` — её
 * прежняя рамка, в осях которой заданы точки (null для новой фигуры).
 */
/** Контуры → фигура: рамка по контурам или заданная `within` (тогда рамка та же, а путь — в её долях). */
export function shapeFromPaths(paths: PenPath[], rotation: number, previous: Frame | null, within?: Frame): { frame: Frame; d: string } | null {
  const live = paths.filter((p) => p.nodes.length >= 2);
  if (live.length === 0) return null;
  const box = within ?? bounds(live);
  const width = Math.max(box.width, 1), height = Math.max(box.height, 1);
  const u = (p: Point) => `${num(box.width ? (p.x - box.x) / width : 0)} ${num(box.height ? (p.y - box.y) / height : 0)}`;
  let d = "";
  for (const p of live) {
    d += `M${u(p.nodes[0])}`;
    for (const s of segments(p)) {
      const closing = p.closed && s.b === 0;
      if (s.cubic) d += `C${u(s.cubic[1])} ${u(s.cubic[2])} ${u(s.cubic[3])}`;
      else if (!closing) d += `L${u(s.line[1])}`;
    }
    if (p.closed) d += "Z";
  }
  // Центр рамки в осях прежней рамки → на слайд, с поворотом вокруг прежнего центра.
  let c: Point = { x: box.x + width / 2, y: box.y + height / 2 };
  if (previous && rotation) c = rotatePoint(c, center(previous), rotation);
  return { frame: { x: c.x - width / 2, y: c.y - height / 2, width, height, rotation }, d };
}

export function shapeFromPath(path: PenPath, rotation: number, previous: Frame | null) {
  return shapeFromPaths([path], rotation, previous);
}

/** Путь фигуры (доли рамки) → контуры в осях рамки без поворота. */
export function pathFromShape(frame: Frame, d: string): PenPath[] {
  const tokens = d.match(/[MLCQZmlcqz]|-?\d*\.?\d+(?:e-?\d+)?/g) ?? [];
  const P = (u: number, v: number): Point => ({ x: frame.x + u * frame.width, y: frame.y + v * frame.height });
  const paths: PenPath[] = [];
  let cur: PenPath | null = null;
  let i = 0;
  const read = () => Number(tokens[i++]);
  const last = () => cur!.nodes[cur!.nodes.length - 1];
  const finish = () => {
    if (!cur) return;
    const n = cur.nodes;
    // Контур, замкнутый кривой в первую точку: последняя точка — та же первая.
    if (cur.closed && n.length > 2 && same(at(n[0]), at(n[n.length - 1]))) {
      const end = n.pop()!;
      if (end.in) n[0] = { ...n[0], in: end.in };
    }
    paths.push(cur);
    cur = null;
  };
  let cmd = "";
  while (i < tokens.length) {
    if (/[A-Za-z]/.test(tokens[i])) cmd = tokens[i++].toUpperCase();
    if (cmd === "M") {
      finish();
      cur = { nodes: [P(read(), read())], closed: false };
      cmd = "L";
    } else if (cmd === "L" && cur) cur.nodes.push(P(read(), read()));
    else if (cmd === "C" && cur) {
      const c1 = P(read(), read()), c2 = P(read(), read()), end = P(read(), read());
      const from = last();
      if (!same(c1, at(from))) cur.nodes[cur.nodes.length - 1] = { ...from, out: c1 };
      cur.nodes.push(same(c2, end) ? end : { ...end, in: c2 });
    } else if (cmd === "Q" && cur) {
      const q = P(read(), read()), end = P(read(), read());
      const from = last();
      cur.nodes[cur.nodes.length - 1] = { ...from, out: lerp(at(from), q, 2 / 3) };
      cur.nodes.push({ ...end, in: lerp(end, q, 2 / 3) });
    } else if (cmd === "Z") {
      if (cur) cur.closed = true;
      finish();
      cmd = "";
    } else i++;
  }
  finish();
  return paths;
}

/** Ближайший к точке отрезок контура и место на нём (t от 0 до 1). */
export function nearestSegment(path: PenPath, p: Point, tolerance: number): { index: number; t: number } | null {
  let best: { index: number; t: number; dist: number } | null = null;
  const dist = (q: Point) => Math.hypot(q.x - p.x, q.y - p.y);
  for (const s of segments(path)) {
    const pointAt = (t: number) => (s.cubic ? cubicAt(s.cubic, t) : lerp(s.line[0], s.line[1], t));
    const N = 48;
    let t0 = 0;
    for (let k = 1; k <= N; k++) if (dist(pointAt(k / N)) < dist(pointAt(t0))) t0 = k / N;
    // Уточнение около лучшего отсчёта.
    let lo = Math.max(0, t0 - 1 / N), hi = Math.min(1, t0 + 1 / N);
    for (let k = 0; k < 40; k++) {
      const m1 = lo + (hi - lo) / 3, m2 = hi - (hi - lo) / 3;
      if (dist(pointAt(m1)) < dist(pointAt(m2))) hi = m2;
      else lo = m1;
    }
    const t = (lo + hi) / 2, dd = dist(pointAt(t));
    if (dd <= tolerance && (!best || dd < best.dist)) best = { index: s.a, t, dist: dd };
  }
  return best && { index: best.index, t: best.t };
}

/** Новая точка на отрезке `index` в месте t; форма контура не меняется. */
export function insertNodeAt(path: PenPath, index: number, t: number): PenPath {
  const s = segments(path)[index];
  if (!s) return path;
  const nodes = path.nodes.slice();
  let made: PenNode;
  if (!s.cubic) made = lerp(s.line[0], s.line[1], t);
  else {
    // Деление кривой Безье (де Кастельжо).
    const [p0, p1, p2, p3] = s.cubic;
    const q0 = lerp(p0, p1, t), q1 = lerp(p1, p2, t), q2 = lerp(p2, p3, t);
    const r0 = lerp(q0, q1, t), r1 = lerp(q1, q2, t);
    made = { ...lerp(r0, r1, t), in: r0, out: r1 };
    nodes[s.a] = { ...nodes[s.a], out: q0 };
    nodes[s.b] = { ...nodes[s.b], in: q2 };
  }
  nodes.splice(index + 1, 0, made);
  return { ...path, nodes };
}

/** Убрать точку; у контура остаётся не меньше двух. */
export function deleteNode(path: PenPath, index: number): PenPath {
  if (path.nodes.length <= 2) return path;
  return { ...path, nodes: path.nodes.filter((_, i) => i !== index) };
}

/**
 * Острая вершина — без ручек. Округлая — как у Keynote (замер по его кадрам 300×200 … 600×100):
 * ручки на касательной, сложенной из направлений к соседям с весом 1/длина^наклон;
 * к короткой стороне наклон круче и ручка 0,625·её длины, к длинной — k·длина²/(сумма длин).
 * У вытянутой вершины Keynote даёт ручку и острому соседу на длинной стороне — вдоль
 * продолжения его другой стороны, длиной 0,21·(длинная − 0,64·короткая). Постоянные зависят
 * от вытянутости: до 1,5:1 — подбор по кадрам 300×200 и 200×300, от 3:1 — по 400×120, 300×100,
 * 120×400, между ними — плавный переход. У конца открытого контура сосед один — ручка смотрит
 * на него, на треть пути. То же правило — crates/model/src/pen.rs.
 */
const ROUND_SHORT_HANDLE = 0.625;
const ROUND_TAIL_FROM = 0.64;
const ROUND_PLAIN = { handle: 1.3, tilt: 0.2, shortTilt: 1, tail: 0 };
const ROUND_STRETCHED = { handle: 1.02, tilt: 0.48, shortTilt: 1.13, tail: 0.21 };
const ROUND_PLAIN_UP_TO = 1.5;
const ROUND_STRETCHED_FROM = 3;

/** Постоянные округлой вершины по вытянутости сторон (длинная/короткая). */
function roundRule(la: number, lb: number) {
  const ratio = Math.max(la, lb) / Math.min(la, lb);
  const w = Math.min(1, Math.max(0, (ratio - ROUND_PLAIN_UP_TO) / (ROUND_STRETCHED_FROM - ROUND_PLAIN_UP_TO)));
  const mix = (k: keyof typeof ROUND_PLAIN) => ROUND_PLAIN[k] + (ROUND_STRETCHED[k] - ROUND_PLAIN[k]) * w;
  return { handle: mix("handle"), tilt: mix("tilt"), shortTilt: mix("shortTilt"), tail: mix("tail") };
}

const neighbourIndex = (path: PenPath, i: number, step: 1 | -1): number | null => {
  const n = path.nodes.length;
  const j = i + step;
  if (j >= 0 && j < n) return j;
  return path.closed && n > 1 ? (j + n) % n : null;
};

/** Точка без пары ручек — острая (у острой соседки округлой вершины бывает одна ручка-хвост). */
const isCurveNode = (node: PenNode) => !!(node.in && node.out);

/** Острая точка с соседями по обе стороны: одна её ручка — хвост от округлой соседки. */
const canHoldTail = (path: PenPath, i: number) =>
  !isCurveNode(path.nodes[i]) && neighbourIndex(path, i, -1) !== null && neighbourIndex(path, i, 1) !== null;

/** На экране точка — кружок: у неё пара ручек или это конец открытого контура с ручкой. */
export function showsAsRound(path: PenPath, i: number): boolean {
  const node = path.nodes[i];
  if (isCurveNode(node)) return true;
  return !!(node.in || node.out) && !canHoldTail(path, i);
}

export function setNodeKind(path: PenPath, index: number, kind: NodeKind): PenPath {
  const nodes = path.nodes.slice();
  const node = nodes[index];
  const pi = neighbourIndex(path, index, -1);
  const ni = neighbourIndex(path, index, 1);
  // Хвосты у острых соседей ставит только округлая вершина — сначала убрать прежние.
  if (pi !== null && canHoldTail(path, pi) && nodes[pi].out) nodes[pi] = withoutHandle(nodes[pi], "out");
  if (ni !== null && canHoldTail(path, ni) && nodes[ni].in) nodes[ni] = withoutHandle(nodes[ni], "in");
  if (kind === "sharp") {
    nodes[index] = { x: node.x, y: node.y };
    return { ...path, nodes };
  }
  const prev = pi !== null ? nodes[pi] : null;
  const next = ni !== null ? nodes[ni] : null;
  const toward = (q: PenNode, len: number): Point => {
    const d = Math.hypot(q.x - node.x, q.y - node.y) || 1;
    return { x: node.x + ((q.x - node.x) / d) * len, y: node.y + ((q.y - node.y) / d) * len };
  };
  const la = prev ? Math.hypot(prev.x - node.x, prev.y - node.y) : 0;
  const lb = next ? Math.hypot(next.x - node.x, next.y - node.y) : 0;
  let handles: Pick<PenNode, "in" | "out">;
  if (prev && next && la > 1e-9 && lb > 1e-9) {
    // Касательная — сумма направлений к соседям с весом 1/длина^наклон; разворот назад даёт ноль.
    const tangent = (tilt: number): Point | null => {
      const wa = la ** (1 + tilt), wb = lb ** (1 + tilt);
      const tx = (node.x - prev.x) / wa + (next.x - node.x) / wb, ty = (node.y - prev.y) / wa + (next.y - node.y) / wb;
      const tl = Math.hypot(tx, ty);
      return tl > 1e-9 ? { x: tx / tl, y: ty / tl } : null;
    };
    const rule = roundRule(la, lb);
    const ti = tangent(la < lb ? rule.shortTilt : rule.tilt), to = tangent(lb < la ? rule.shortTilt : rule.tilt);
    const a = la < lb ? ROUND_SHORT_HANDLE * la : (rule.handle * la * la) / (la + lb);
    const b = lb < la ? ROUND_SHORT_HANDLE * lb : (rule.handle * lb * lb) / (la + lb);
    // Острый разворот назад: касательной нет — ручки к соседям.
    handles = ti && to
      ? { in: { x: node.x - ti.x * a, y: node.y - ti.y * a }, out: { x: node.x + to.x * b, y: node.y + to.y * b } }
      : { in: toward(prev, la / 3), out: toward(next, lb / 3) };
    if (ti && to && la !== lb) {
      // Хвост у острого соседа на длинной стороне — по продолжению его другой стороны.
      const longIsNext = lb > la;
      const tailLen = rule.tail * Math.max(0, Math.max(la, lb) - ROUND_TAIL_FROM * Math.min(la, lb));
      const ci = longIsNext ? ni! : pi!;
      const far = neighbourIndex(path, ci, longIsNext ? 1 : -1);
      const c = nodes[ci];
      if (tailLen > 1e-9 && far !== null && far !== index && canHoldTail(path, ci)) {
        const f = nodes[far];
        const d = Math.hypot(c.x - f.x, c.y - f.y);
        if (d > 1e-9) {
          const tail = { x: c.x + ((c.x - f.x) / d) * tailLen, y: c.y + ((c.y - f.y) / d) * tailLen };
          nodes[ci] = longIsNext ? { ...c, in: tail } : { ...c, out: tail };
        }
      }
    }
  } else handles = { ...(prev ? { in: toward(prev, la / 3) } : {}), ...(next ? { out: toward(next, lb / 3) } : {}) };
  nodes[index] = { x: node.x, y: node.y, ...handles };
  return { ...path, nodes };
}

function withoutHandle(node: PenNode, side: "in" | "out"): PenNode {
  const { [side]: _drop, ...rest } = node;
  return rest;
}

/** Эллипс в рамке — четыре гладкие точки по диагоналям, как в правке точек Keynote. */
export function ellipsePoints(frame: Frame): PenPath[] {
  const rx = frame.width / 2, ry = frame.height / 2, cx = frame.x + rx, cy = frame.y + ry;
  // Ручка дуги в четверть окружности.
  const k = (4 / 3) * Math.tan(Math.PI / 8);
  const nodes = [45, 135, 225, 315].map((deg): PenNode => {
    const f = (deg * Math.PI) / 180, c = Math.cos(f), s = Math.sin(f);
    const x = cx + rx * c, y = cy + ry * s, hx = -rx * s * k, hy = ry * c * k;
    return { x, y, in: { x: x - hx, y: y - hy }, out: { x: x + hx, y: y + hy } };
  });
  return [{ nodes, closed: true }];
}

/**
 * Сдвинуть точку вместе с её ручками. Округлые вершины по правилу Keynote
 * (сама точка и её соседи) после сдвига пересчитываются заново, как у Keynote;
 * гладкие точки с другими ручками (эллипс, импорт) не трогаются.
 */
export function moveNode(path: PenPath, index: number, to: Point): PenPath {
  const node = path.nodes[index];
  const dx = to.x - node.x, dy = to.y - node.y;
  const shift = (h?: Point) => h && { x: h.x + dx, y: h.y + dy };
  const n = path.nodes.length;
  const near = [index - 2, index - 1, index, index + 1, index + 2]
    .filter((i) => path.closed || (i >= 0 && i < n))
    .map((i) => (i + n) % n)
    .filter((i, k, all) => all.indexOf(i) === k && isRuleRound(path, i));
  const nodes = path.nodes.slice();
  nodes[index] = { x: to.x, y: to.y, ...(node.in ? { in: shift(node.in) } : {}), ...(node.out ? { out: shift(node.out) } : {}) };
  let moved: PenPath = { ...path, nodes };
  for (const i of near) moved = setNodeKind(moved, i, "round");
  return moved;
}

/** Ручки точки поставлены правилом округлой вершины (а не заданы руками). */
function isRuleRound(path: PenPath, index: number): boolean {
  const node = path.nodes[index];
  if (!node.in && !node.out) return false;
  const rule = setNodeKind(path, index, "round").nodes[index];
  const eq = (a?: Point, b?: Point) => (!a && !b) || (!!a && !!b && Math.abs(a.x - b.x) < 1e-6 && Math.abs(a.y - b.y) < 1e-6);
  return eq(node.in, rule.in) && eq(node.out, rule.out);
}

/** Ручки точки лежат на одной прямой по разные стороны. */
export function isSmooth(node: PenNode): boolean {
  if (!node.in || !node.out) return false;
  const ax = node.in.x - node.x, ay = node.in.y - node.y, bx = node.out.x - node.x, by = node.out.y - node.y;
  const la = Math.hypot(ax, ay), lb = Math.hypot(bx, by);
  if (la < 1e-9 || lb < 1e-9) return false;
  return (ax * bx + ay * by) / (la * lb) < -0.999;
}
