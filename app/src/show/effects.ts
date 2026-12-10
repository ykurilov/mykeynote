// Ключевые кадры переходов и появлений (для Web Animations). Чистые функции.
// Направление (`Direction`) везде — куда движется содержимое.
import type { BuildEffect } from "../bindings/BuildEffect";
import type { BuildPhase } from "../bindings/BuildPhase";
import type { Direction } from "../bindings/Direction";
import type { RevolveCorner } from "../bindings/RevolveCorner";
import type { Size } from "../bindings/Size";
import type { SwooshFrom } from "../bindings/SwooshFrom";
import type { Transition } from "../bindings/Transition";
import type { ZoomMotion } from "../bindings/ZoomMotion";

export interface TransitionFrames {
  /** Кадры старого слайда; пусто — стоит на месте. */
  outgoing: Keyframe[];
  /** Кадры нового слайда; пусто — стоит на месте. */
  incoming: Keyframe[];
  incomingOnTop: boolean;
  /** Фон сцены во время перехода (переход через цвет). */
  backdrop?: string;
  /** Кадры фона сцены (`backgroundSize`, `backgroundPosition`): узор фона едет без отдельного слоя. */
  backdropFrames?: Keyframe[];
  /** Своё сглаживание вместо общего у показа: "linear" — кадры уже несут замеренную кривую. */
  easing?: string;
  /** Маска старого слайда на время перехода (`mask-image` и `mask-repeat` по слоям): кадры двигают её через `maskSize` и `maskPosition`. */
  outgoingMask?: { image: string; repeat: string };
  /** Слой поверх обоих слайдов в середине сцены со своим фоном и кадрами: круг `size`×`size` px, с `width` — полоса `width`×`size` px. */
  overlay?: { background: string; size: number; width?: number; shadow?: string; keyframes: Keyframe[] };
  /** Куски слайдов: копия слайда `of`, обрезанная `clip`, движется своими кадрами вокруг `origin`; сам слайд на это время скрыт. */
  pieces?: TransitionPiece[];
}

export interface TransitionPiece {
  of: "outgoing" | "incoming";
  clip?: string;
  origin: string;
  keyframes: Keyframe[];
  /** Кусок в своей рамке (пиксели сцены): обёртка этого размера, внутри сдвинутая копия слайда; кадры — в координатах рамки.
   *  Нужна сильной перспективе: иначе часть копии за пределами куска уходит «за камеру», и WebKit режет кусок неверно. */
  box?: { x: number; y: number; width: number; height: number };
  /** Кадры тени поверх куска в рамке (`background`): плавная тень вместо одной яркости на весь кусок — без полос между кусками. */
  shade?: Keyframe[];
  /** Свой слой куска (z-index). Без него кусок в слое своего слайда, и куски нового слайда всегда над кусками старого. */
  layer?: number;
}

/** Слой (z-index) куска на сцене: свой слой куска или слой его слайда `slideZIndex`. */
export function pieceZIndex(piece: TransitionPiece, slideZIndex: string): string {
  return piece.layer === undefined ? slideZIndex : String(piece.layer);
}

/** Число без хвостов плавающей точки: две цифры после запятой. */
const r2 = (v: number) => Math.round(v * 100) / 100 || 0;

/** Полоса `i` из `n` поперёк оси: вертикальные полосы для поворота вокруг Y, горизонтальные — вокруг X. */
function strip(axis: "X" | "Y", i: number, n: number): { clip: string; origin: string } {
  const from = r2((i * 100) / n), to = r2(100 - ((i + 1) * 100) / n), mid = r2(((i + 0.5) * 100) / n);
  return axis === "Y"
    ? { clip: `inset(0% ${to}% 0% ${from}%)`, origin: `${mid}% 50%` }
    : { clip: `inset(${from}% 0% ${to}% 0%)`, origin: `50% ${mid}%` };
}

/** «Жалюзи»: полосы старого слайда встают ребром, за ними так же разворачиваются полосы нового (видео K105). */
const BLINDS_STRIPS = 7;
const BLINDS_STEPS = 12;
/** «Кручение»: столько вертикальных ломтиков в ленте; `spread` — насколько дальний край отстаёт от ближнего. */
const TWIST_SLICES = 24;
/** На тяжёлых слайдах (узлов в двух слайдах больше порога) ломтиков вдвое меньше: каждый кусок — копия всего слайда. */
const TWIST_SLICES_HEAVY = 12;
const TWIST_HEAVY_NODES = 600;
const TWIST_PERSPECTIVE = 2500;
const TWIST_START = 0.1;
/** Кадров на путь; между кадрами без сглаживания: браузер раскладывает matrix3d с перспективой на повороты, и ломтики разлетаются. */
const TWIST_STEPS = 96;

/** Темп «Кручения» по «Наклону»: ближний край начинает на `start` пути и переворачивается за `span`,
 *  дальний отстаёт на `spread`. Замер K106: при 3,3 — 0,25 и 0,45, при 10 — 0,5 и 0,3; между ними прямая. */
export function twistTiming(tilt: number): { start: number; spread: number; span: number } {
  // «Наклон» из чужого файла может быть вне 1–10 или не числом: зажимаем, иначе в кадрах NaN.
  const safe = Number.isFinite(tilt) ? Math.min(10, Math.max(1, tilt)) : 3.3;
  const k = (safe - 3.3) / 6.7;
  return { start: TWIST_START, spread: 0.25 + 0.25 * k, span: 0.45 - 0.15 * k };
}

/** Угол края ленты «Кручения» в точке x (доля ширины) на доле пути t: 0 — лицом, 180 — оборотом. */
export function twistAngle(x: number, t: number, direction: Direction, timing: { start: number; spread: number; span: number }): number {
  const lag = direction === "left" ? 1 - x : x;
  const u = Math.min(1, Math.max(0, (t - timing.start - lag * timing.spread) / timing.span));
  return u * u * (3 - 2 * u) * 180;
}

/** Точка слайда (x, y) в пространстве после поворота на `a` градусов вокруг горизонтали через середину: [x, y, глубина к зрителю]. */
function twistSpace(x: number, y: number, a: number, h: number): [number, number, number] {
  const r = (a * Math.PI) / 180;
  const dy = y - h / 2;
  return [x, h / 2 + dy * Math.cos(r), dy * Math.sin(r)];
}

/** Точка пространства на экране: перспектива с глубиной `TWIST_PERSPECTIVE` из середины сцены. */
function twistProject([x, y, z]: [number, number, number], w: number, h: number): [number, number] {
  const f = TWIST_PERSPECTIVE / (TWIST_PERSPECTIVE - z);
  return [w / 2 + (x - w / 2) * f, h / 2 + (y - h / 2) * f];
}

/** Точное преобразование плоского треугольника: точки рамки `from` → точки пространства `to`, на экране — в координатах рамки (сдвиг `at`).
 *  Треугольник в пространстве плоский, поэтому его перспектива — ровно одна matrix3d; четвёртая точка достраивает параллелограмм. */
function triangleMatrix(from: [number, number][], to: [number, number, number][], at: [number, number], w: number, h: number): string {
  const [s0, s1, s2] = from, [p0, p1, p2] = to;
  const s3: [number, number] = [s1[0] + s2[0] - s0[0], s1[1] + s2[1] - s0[1]];
  const p3 = p1.map((v, i) => v + p2[i] - p0[i]) as [number, number, number];
  const screen = [p0, p1, p2, p3].map((p) => {
    const [x, y] = twistProject(p, w, h);
    return [x - at[0], y - at[1]] as [number, number];
  });
  return quadMatrix([s0, s1, s2, s3], screen);
}

/** Перспективное преобразование, которое переводит четыре точки `from` в `to` (решение 8×8 методом Гаусса), как `matrix3d`. */
export function quadMatrix(from: [number, number][], to: [number, number][]): string {
  const m: number[][] = [];
  from.forEach(([x, y], i) => {
    const [u, v] = to[i];
    m.push([x, y, 1, 0, 0, 0, -u * x, -u * y, u]);
    m.push([0, 0, 0, x, y, 1, -v * x, -v * y, v]);
  });
  for (let c = 0; c < 8; c++) {
    let p = c;
    for (let r = c + 1; r < 8; r++) if (Math.abs(m[r][c]) > Math.abs(m[p][c])) p = r;
    [m[c], m[p]] = [m[p], m[c]];
    for (let r = 0; r < 8; r++) {
      if (r === c || !m[c][c]) continue;
      const k = m[r][c] / m[c][c];
      for (let j = c; j < 9; j++) m[r][j] -= k * m[c][j];
    }
  }
  const [a, b, c, d, e, f, g, hh] = m.map((row, i) => row[8] / row[i]);
  const n = (v: number) => (Number.isFinite(v) ? Number(v.toPrecision(8)) || 0 : 0);
  // Та же проекция с обратным знаком: браузер обрезает точки с w ≤ 0 как «за камерой», поэтому w в углах должен быть положительным.
  const s = g * from[0][0] + hh * from[0][1] + 1 < 0 ? -1 : 1;
  return `matrix3d(${[a, d, 0, g, b, e, 0, hh, 0, 0, 1, 0, c, f, 0, 1].map((v) => n(v * s)).join(", ")})`;
}

/** Ломтики «Кручения»: у старого и нового слайда свой кадр на каждом шаге; видна та сторона, что повёрнута к зрителю.
 *  Края ломтика — прямые на настоящей ленте, но сам ломтик между ними скручен и одной перспективой не рисуется:
 *  у соседей общий край расходился бы, и прямые на слайде шли бы лесенкой. Поэтому ломтик — два плоских треугольника
 *  (диагональ из левого верхнего угла), каждый со своей точной перспективой: стыки совпадают по всей длине. */
function twistPieces(direction: Direction, tilt: number, stage: Size, slices: number): TransitionPiece[] {
  const { width: w, height: h } = stage;
  const timing = twistTiming(tilt);
  const pieces: TransitionPiece[] = [];
  for (let i = 0; i < slices; i++) {
    const x0 = (i / slices) * w, x1 = ((i + 1) / slices) * w, sw = x1 - x0;
    // Рамка на пиксель шире куска — внахлёст с соседом, чтобы между кусками не светились волоски; треугольники тоже внахлёст.
    const bw = sw + (i + 1 < slices ? 1 : 0);
    const box = { x: r2(x0), y: 0, width: r2(bw), height: r2(h) };
    const px = (q: [number, number][]) => `polygon(${q.map(([x, y]) => `${r2(x)}px ${r2(y)}px`).join(", ")})`;
    const triangles = [
      { clip: px([[0, 0], [bw, 0], [bw, h], [sw - 1.5, h]]), corners: [0, 1, 2] },
      { clip: px([[0, 0], [sw, h], [0, h]]), corners: [0, 2, 3] },
    ];
    const local: [number, number][] = [[0, 0], [sw, 0], [sw, h], [0, h]];
    for (const tri of triangles) {
      const out: Keyframe[] = [], inc: Keyframe[] = [], outShade: Keyframe[] = [], incShade: Keyframe[] = [];
      for (let k = 0; k <= TWIST_STEPS; k++) {
        const t = k / TWIST_STEPS;
        const a0 = twistAngle(i / slices, t, direction, timing), a1 = twistAngle((i + 1) / slices, t, direction, timing);
        // Тень по краям куска: у соседей на общем крае она одна.
        const dark = (a: number) => r2(0.55 * (1 - Math.abs(Math.cos((a * Math.PI) / 180))));
        const shade: Keyframe = { background: `linear-gradient(to right, rgba(0, 0, 0, ${dark(a0)}) 0px, rgba(0, 0, 0, ${dark(a1)}) ${r2(sw)}px)`, offset: t, easing: "step-end" };
        // Сторона, отвернувшаяся от зрителя, держится чуть до ребра: треугольник не вырождается в линию.
        const matrix = (b0: number, b1: number) => {
          const space: [number, number, number][] = [twistSpace(x0, 0, b0, h), twistSpace(x1, 0, b1, h), twistSpace(x1, h, b1, h), twistSpace(x0, h, b0, h)];
          return triangleMatrix(tri.corners.map((c) => local[c]), tri.corners.map((c) => space[c]), [x0, 0], w, h);
        };
        // Ломтик, через который проходит ребро ленты, виден с обеих сторон: каждая — своей частью до ребра.
        out.push({ transform: matrix(Math.min(a0, 89), Math.min(a1, 89)), opacity: Math.min(a0, a1) < 90 ? 1 : 0, offset: t, easing: "step-end" });
        inc.push({ transform: matrix(Math.max(a0 - 180, -89), Math.max(a1 - 180, -89)), opacity: Math.max(a0, a1) > 90 ? 1 : 0, offset: t, easing: "step-end" });
        outShade.push({ ...shade });
        incShade.push({ ...shade });
      }
      pieces.push({ of: "outgoing", box, clip: tri.clip, origin: "0px 0px", keyframes: out, shade: outShade }, { of: "incoming", box, clip: tri.clip, origin: "0px 0px", keyframes: inc, shade: incShade });
    }
  }
  return pieces;
}

/** «Перелистывание»: угол, с которого загибается страница, и куда уходит сгиб (содержимое уходит в сторону `d`):
 * `toward(k)` — направление сгиба на доле хода k. У Keynote линия сгиба сначала пологая — ≈30° к горизонтали, свёрнут
 * только угол, — и встаёт круче по ходу: ≈49° к выходу на верх кадра, ≈80° к концу (покадровый замер K105 против M123). */
/** Наклон сгиба по ходу (замер линии сгиба K105 от видимого начала: 45° на первом кадре, 51° через 0,3 с, 60° через 0,6 с; к концу ≈80°). */
const PAGE_FLIP_TILT_DEG: [number, number][] = [[0, 44], [0.2, 44], [0.222, 44.9], [0.246, 46.3], [0.279, 48.1], [0.332, 51.3], [0.386, 52.9], [0.425, 55.4], [0.507, 60.4], [0.6, 63], [0.68, 67], [0.8, 76], [1, 80]];
const PAGE_FLIP_TILT = (k: number) => (linearCurve(PAGE_FLIP_TILT_DEG)(k) * Math.PI) / 180;
export const PAGE_FLIP: Record<Direction, { corner: [number, number]; toward: (k: number) => [number, number] }> = {
  left: { corner: [1, 1], toward: (k) => [-Math.sin(PAGE_FLIP_TILT(k)), -Math.cos(PAGE_FLIP_TILT(k))] },
  right: { corner: [0, 1], toward: (k) => [Math.sin(PAGE_FLIP_TILT(k)), -Math.cos(PAGE_FLIP_TILT(k))] },
  up: { corner: [1, 1], toward: (k) => [-Math.cos(PAGE_FLIP_TILT(k)), -Math.sin(PAGE_FLIP_TILT(k))] },
  down: { corner: [1, 0], toward: (k) => [-Math.cos(PAGE_FLIP_TILT(k)), Math.sin(PAGE_FLIP_TILT(k))] },
};
const PAGE_FLIP_STEPS = 24;
/** Keynote держит страницу целой до 0,45 пути (K105: начало через 0,9 с после нажатия). */
export const PAGE_FLIP_WAIT = 0.45;
/**
 * Ход сгиба (доля пути → доля хода): на первом видимом кадре Keynote сгиб уже на 0,22 хода — загибается только конус у угла,
 * дальше сгиб идёт почти ровно, к концу чуть медленнее, и трубка уходит за край в последние доли
 * (замер линии сгиба K105 через 0,05…0,6 с от видимого начала; после — покадровый замер K105 против M123).
 */
export const PAGE_FLIP_PACE: [number, number][] = [[0, 0], [0.45, 0], [0.465, 0.2], [0.475, 0.222], [0.5, 0.246], [0.55, 0.279], [0.6, 0.332], [0.65, 0.386], [0.7, 0.425], [0.75, 0.507], [0.8, 0.6], [0.85, 0.68], [0.9, 0.735], [0.95, 0.8], [0.975, 0.84], [1, 1]];
export const pageFlipPace = (t: number): number => linearCurve(PAGE_FLIP_PACE)(t);
const PAGE_FLIP_POINTS = 6;
/** Ширина загиба — доля ширины слайда: светлая трубка как у Keynote (кадры K105, 2–3; R: вдвое шире первой прикидки). */
const PAGE_CURL = 0.14;

/** Прямоугольник сцены без части по ту сторону прямой `(p − c)·n = d` (отсечение многоугольника полуплоскостью), ровно PAGE_FLIP_POINTS точек. */
function pageLeft(w: number, h: number, c: [number, number], n: [number, number], d: number): [number, number][] {
  const side = ([x, y]: [number, number]) => (x - c[0]) * n[0] + (y - c[1]) * n[1] - d;
  const rect: [number, number][] = [[0, 0], [w, 0], [w, h], [0, h]];
  const out: [number, number][] = [];
  rect.forEach((a, i) => {
    const b = rect[(i + 1) % 4];
    const sa = side(a), sb = side(b);
    if (sa >= 0) out.push(a);
    if ((sa >= 0) !== (sb >= 0)) {
      const k = sa / (sa - sb);
      out.push([a[0] + (b[0] - a[0]) * k, a[1] + (b[1] - a[1]) * k]);
    }
  });
  if (!out.length) {
    // Страницы не осталось: все точки в самом дальнем от угла углу.
    const far = rect.reduce((m, p) => (side(p) > side(m) ? p : m));
    return Array.from({ length: PAGE_FLIP_POINTS }, () => far);
  }
  while (out.length < PAGE_FLIP_POINTS) out.push(out[out.length - 1]);
  return out;
}

/** Крошка «Конфетти»: плитка 48×48 с пятнышками 3×3 в случайных местах (свой генератор — один узор на каждый показ), три слоя с разным узором. */
const CONFETTI_TILE = 48;
const confettiLayers = new Map<string, string[]>();
function confettiCrumbs(fill = "#000"): string[] {
  const ready = confettiLayers.get(fill);
  if (ready) return ready;
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  const layers = [0, 1, 2].map(() => {
    const crumbs: string[] = [];
    for (let i = 0; i < 48; i++) crumbs.push(`<rect x="${Math.floor(rnd() * 45)}" y="${Math.floor(rnd() * 45)}" width="3" height="3"/>`);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${CONFETTI_TILE} ${CONFETTI_TILE}" fill="${fill}">${crumbs.join("")}</svg>`;
    return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`;
  });
  confettiLayers.set(fill, layers);
  return layers;
}

/** Кольца «Капли» (K101, кадры j-k14e): 4 узких тёмных волны у переднего фронта, внутри круга пусто, фронт темнее всех. */
const DROPLET_RINGS = "radial-gradient(circle closest-side, transparent 0%, transparent 48%, rgba(0, 0, 0, 0.25) 58%, transparent 64%, rgba(0, 0, 0, 0.4) 70%, transparent 76%, rgba(0, 0, 0, 0.55) 82%, transparent 87%, rgba(0, 0, 0, 0.8) 94%, transparent 100%)";
/** Доля длительности, размер колец и их видимость: медленно из середины, к концу кольца быстро расходятся и светлеют. */
const DROPLET_STEPS: [number, number, number][] = [[0, 0, 1], [0.3, 0.21, 1], [0.45, 0.24, 1], [0.62, 0.27, 1], [0.8, 0.45, 0.7], [1, 1, 0]];

// Кривые, сверенные с Keynote 14.5 по фильму (G1, crates/interop/src/movie/transitions.rs) и по видео K116.
// Те же числа лежат в общем эталоне crates/interop/tests/fixtures/transition_curves.json: фильм и показ сверяются с ним.

/** «Двери»: доля пути, угол створки (°), свет старого слайда. */
export const DOORS_SWING: [number, number, number][] = [[0, 0, 1], [0.15, -3, 0.96], [0.36, -38, 0.84], [0.5, -54, 0.7], [0.64, -76, 0.54], [1, -90, 0.5]];
/** «Двери»: доля пути, масштаб и свет нового слайда из глубины. */
export const DOORS_INCOMING: [number, number, number][] = [[0, 0.42, 0.3], [0.36, 0.48, 0.38], [0.5, 0.58, 0.52], [0.65, 0.74, 0.72], [0.85, 0.92, 0.9], [1, 1, 1]];
/**
 * «Жалюзи» (K105, G1 — фильм): полоса — треугольная призма, 120° между гранями. Угол поворота (°): к 52,5 % — 120, перелёт до 142
 * на 67,5–70 % (между призмами чёрные щели, на середине — швы у всех планок, как K105) и возврат к 120. Общий эталон — `blindsPrismAngle`.
 */
export const BLINDS_PRISM_ANGLE: [number, number][] = [[0, 0], [0.1, 3], [0.15, 8], [0.2, 21], [0.25, 35], [0.3, 49], [0.35, 66.5], [0.4, 88], [0.45, 101.5], [0.475, 111.5], [0.5, 115.5], [0.525, 120], [0.55, 125], [0.575, 131], [0.6, 136], [0.625, 138.5], [0.65, 141], [0.675, 142], [0.7, 142], [0.725, 141.5], [0.75, 140], [0.775, 136], [0.8, 132], [0.85, 128.5], [0.875, 123.5], [0.9, 122], [0.925, 120.5], [1, 120]];
/** Свет грани нового слайда (K105); грань старого белая, пока не отвернётся. Общий эталон — `blindsInLight`. */
export const BLINDS_IN_LIGHT: [number, number][] = [[0, 0.14], [0.2, 0.15], [0.25, 0.24], [0.3, 0.35], [0.35, 0.49], [0.4, 0.64], [0.45, 0.73], [0.5, 0.83], [0.55, 0.88], [0.6, 0.94], [0.65, 0.98], [0.7, 1], [1, 1]];
/** «Жалюзи»: ширина фаски на ребре старой и новой грани (доля ширины полосы): светлые рёбра K105 на 45–55 %, в начале и в конце — 0. */
export const BLINDS_BEVEL: [number, number][] = [[0, 0], [0.4, 0], [0.47, 0.018], [0.75, 0.018], [0.9, 0], [1, 0]];
/** Камера «Жалюзи» на сцене шириной 1920 px (как у фильма). */
export const BLINDS_FOCAL = 2667;
/** Ось призмы — за гранью на радиус вписанной окружности: ширина полосы / (2√3). */
export const blindsInradius = (stripSpan: number) => stripSpan / (2 * Math.sqrt(3));
/**
 * «Бельевая верёвка»: доля пути, сдвиг (% ширины) и наклон (°) старого и нового слайда при движении вправо. Покадровый замер K101
 * от видимого начала против M123: старый уходит с сильным креном, новый после прихода качается до ~11,7°, обратно до ~3,8°
 * и стихает к 0,78 пути. Новый выглядывает справа уже с 0,09 пути (пары R M123).
 */
export const CLOTHESLINE_OUT: [number, number, number][] = [[0, 0, 0], [0.025, 12, 6], [0.05, 28, 12], [0.075, 40, 11], [0.1, 62, 13], [0.125, 72, 13.5], [0.15, 95, 14], [0.19, 125, 14], [1, 125, 14]];
export const CLOTHESLINE_IN: [number, number, number][] = [[0, -115, 12], [0.085, -115, 12], [0.1, -96, 12], [0.12, -86, 12.1], [0.14, -75, 12.2], [0.16, -65, 11.8], [0.175, -55, 11], [0.2, -32, 9], [0.225, -27, 4.5], [0.258, -20, -0.3], [0.275, -11, -5.7], [0.299, 0, -8], [0.325, 0, -11], [0.35, 0, -11.7], [0.375, 0, -11.6], [0.4, 0, -10.3], [0.425, 0, -5.7], [0.45, 0, -3.1], [0.475, 0, 0], [0.5, 0, 3.2], [0.525, 0, 3.8], [0.55, 0, 3.5], [0.575, 0, 2.3], [0.6, 0, 1], [0.625, 0, 0], [0.65, 0, -0.6], [0.7, 0, -0.7], [0.75, 0, -0.4], [0.775, 0, 0], [1, 0, 0]];
/**
 * «Кружение» (видео K116, кадры через 0,05 пути): первая половина — старый слайд; доля пути → угол (°), масштаб и свет.
 * Вторая половина зеркальна: новый слайд с −угла(1 − t) докручивается до 0.
 */
// Угол и размер на весь переход (K116, замер по кадрам, без стоящих кадров записи): за 2 с два оборота по часовой; приходящий растёт быстрее, чем уходящий сжимался.
// Середина — по свежим кадрам K116 (запись Keynote повторяет каждый кадр, повтор показывает прежний угол), выровнено по площади: без замирания.
export const TWIRL_TURN: [number, number][] = [[0, 0], [0.05, 4], [0.1, 16], [0.15, 28], [0.2, 53], [0.25, 92], [0.3, 140], [0.35, 205], [0.4, 276], [0.45, 343], [0.5, 410], [0.55, 484], [0.6, 538], [0.65, 588], [0.7, 617], [0.75, 660], [0.8, 688], [0.85, 706], [0.9, 716], [0.95, 719], [1, 720]];
/** Угол «Кружения» только для показа: K116 и три прогона K117 — с 42 до 47 % слайд проворачивается на ≈110°, на 48–53 % почти стоит,
 * к 58 % догоняет. Рывок повторяется во всех прогонах, поэтому показ его повторяет; фильм остаётся на общем `TWIRL_TURN`. */
export const TWIRL_SHOW_TURN: [number, number][] = [[0,0], [0.05,4], [0.1,16], [0.15,28], [0.2,53], [0.25,92], [0.3,140], [0.325,165], [0.35,189], [0.375,214], [0.4,244], [0.425,266], [0.45,324], [0.475,378], [0.5,399], [0.525,404], [0.55,455], [0.575,494], [0.6,538], [0.65,588], [0.7,617], [0.75,660], [0.8,688], [0.85,706], [0.9,716], [0.95,719], [1,720]];
export const TWIRL_SCALE: [number, number][] = [[0, 1], [0.05, 0.979], [0.1, 0.896], [0.15, 0.804], [0.2, 0.667], [0.25, 0.551], [0.3, 0.401], [0.35, 0.341], [0.4, 0.275], [0.45, 0.259], [0.5, 0.268], [0.55, 0.273], [0.6, 0.341], [0.65, 0.417], [0.7, 0.52], [0.75, 0.688], [0.8, 0.819], [0.85, 0.897], [0.9, 0.975], [0.95, 0.993], [1, 1]];
export const TWIRL_LIGHT: [number, number][] = [[0, 1], [0.33, 1], [0.38, 0.965], [0.4, 0.865], [0.42, 0.8], [0.45, 0.76], [0.47, 0.75], [0.5, 0.75]];
/** Притемнение «Кружения» зеркально вокруг 48,5 % пути (M123 против K116 по кадрам): новый светлеет как `TWIRL_LIGHT(0,97 − t)`. */
export const TWIRL_LIGHT_MIRROR = 0.97;
/**
 * «Переключение» (видео K116, подгонка кадров): старый слайд стоит над новым, общий шов.
 * Доля пути, шов (доля высоты от низа: 0 — старый на месте, 1 — новый), угол ножниц (°: старый по часовой, новый против),
 * точка поворота на шве (доля ширины) и масштаб слайдов вокруг середины шва.
 * Стопка едет вверх до шва посередине, слайды раскрываются чёрным клином с вершиной справа за экраном и сходятся обратно.
 */
export const SWITCH_KEYNOTE: [number, number, number, number, number][] = [
  [0, 0, 0, 0.375, 1], [0.075, 0.08, 0, 0.375, 1], [0.125, 0.17, 0, 0.375, 1], [0.15, 0.3, 0, 0.375, 1], [0.18, 0.5, 0, 0.375, 1],
  [0.225, 0.5, 13.8, 0.57, 0.95], [0.275, 0.5, 18.9, 0.888, 0.909], [0.325, 0.5, 22.9, 1.031, 0.887], [0.375, 0.5, 25.8, 1.1, 0.875],
  [0.425, 0.5, 26.9, 1.131, 0.869], [0.475, 0.5, 27.5, 1.144, 0.865], [0.525, 0.5, 26.9, 1.131, 0.868], [0.575, 0.5, 25.2, 1.094, 0.876],
  [0.625, 0.5, 22.9, 1.031, 0.888], [0.675, 0.5, 18.3, 0.844, 0.914], [0.725, 0.5, 13.8, 0.563, 0.95], [0.78, 0.5, 0, 0.375, 1],
  [0.825, 0.83, 0, 0.375, 1], [0.875, 0.92, 0, 0.375, 1], [0.925, 0.98, 0, 0.375, 1], [0.95, 1, 0, 0.375, 1], [1, 1, 0, 0.375, 1],
];
/**
 * «Падение» (видео K116): старый слайд опрокидывается на зрителя вокруг нижнего края и открывает новый под собой.
 * Угол (°) — по высоте и ширине плашки «5» в кадрах, камера в 1,47 ширины слайда; падает с разгоном, как под тяжестью.
 */
export const FALL_ANGLE: [number, number][] = [[0, 0], [0.1, 3.5], [0.24, 9.7], [0.38, 15.4], [0.49, 21.6], [0.59, 27.2], [0.66, 31.9], [0.75, 39.3], [0.84, 45.8], [0.87, 49.6], [0.91, 56.8], [0.96, 72], [1, 90]];
export const FALL_FOCAL = 1.47;
/**
 * «Выцветание и перемещение» (видео K116, 2 с, отсчёт от первого сдвига на записи): слайды едут вплотную, как при «Сдвиге», на чёрном фоне;
 * старый гаснет, новый въезжает уже полупрозрачным и разгорается. Доля пути — сдвиг (доля ширины) и непрозрачность.
 */
export const FADE_MOVE_SHIFT: [number, number][] = [[0, 0], [0.025, 0.004], [0.125, 0.046], [0.225, 0.169], [0.325, 0.377], [0.425, 0.583], [0.525, 0.765], [0.625, 0.879], [0.725, 0.942], [0.825, 0.981], [0.925, 0.998], [1, 1]];
export const FADE_MOVE_OUT_OPACITY: [number, number][] = [[0, 1], [0.125, 0.945], [0.225, 0.81], [0.325, 0.58], [0.425, 0.37], [0.525, 0.205], [0.625, 0.107], [0.725, 0.063], [0.825, 0.03], [1, 0]];
export const FADE_MOVE_IN_OPACITY: [number, number][] = [[0, 0.25], [0.125, 0.4], [0.225, 0.58], [0.325, 0.7], [0.425, 0.79], [0.525, 0.87], [0.625, 0.93], [0.725, 0.96], [0.825, 0.99], [1, 1]];

/** Ломаная через точки [t, v] — как `eval_table` фильма. */
export function linearCurve(points: [number, number][]): (t: number) => number {
  return (t) => {
    if (t <= points[0][0]) return points[0][1];
    for (let i = 1; i < points.length; i++) {
      const [t0, v0] = points[i - 1], [t1, v1] = points[i];
      if (t <= t1) return v0 + ((v1 - v0) * (t - t0)) / (t1 - t0);
    }
    return points[points.length - 1][1];
  };
}
/** Изломы ломаных и `extra` — доли пути для кадров: между ними WAAPI тянет значения прямо, как фильм. */
function breaks(tables: [number, number][][], extra: number[] = []): number[] {
  return [...new Set([0, 1, ...extra, ...tables.flatMap((tb) => tb.map(([t]) => t))])].sort((a, b) => a - b);
}
const steps = (n: number) => Array.from({ length: n + 1 }, (_, k) => k / n);
/** Кадров на половину «Кружения»: вращение по квадрату — между кадрами не больше 30°. */
const TWIRL_STEPS = 40;

/** Единичный вектор движения. */
function vector(d: Direction): [number, number] {
  switch (d) {
    case "left":
      return [-1, 0];
    case "right":
      return [1, 0];
    case "up":
      return [0, -1];
    case "down":
      return [0, 1];
  }
}

const pct = (x: number, y: number) => ({ transform: `translate(${x * 100}%, ${y * 100}%)`.replace(/-0%/g, "0%") });

/** Перспектива для переходов в объёме: как у Keynote, грани не искажаются сильно. */
const PERSPECTIVE = "perspective(2000px)";
const deg = (axis: "X" | "Y", a: number) => `rotate${axis}(${a === 0 ? 0 : a}deg)`;

/** Ось и знак поворота: содержимое уходит в сторону `d`. */
function turn(d: Direction): { axis: "X" | "Y"; sign: number } {
  switch (d) {
    case "left":
      return { axis: "Y", sign: -1 };
    case "right":
      return { axis: "Y", sign: 1 };
    case "up":
      return { axis: "X", sign: 1 };
    case "down":
      return { axis: "X", sign: -1 };
  }
}

/** «Вращение»: угол с петлёй и начальный поворот, при котором новый слайд целиком вне экрана. */
const REVOLVE: Record<RevolveCorner, { origin: string; from: number }> = {
  topLeft: { origin: "0% 0%", from: -90 },
  topRight: { origin: "100% 0%", from: 90 },
  bottomLeft: { origin: "0% 100%", from: 90 },
  bottomRight: { origin: "100% 100%", from: -90 },
};

/** Плавный ход 0→1 с мягким началом и концом. */
const smooth = (t: number) => t * t * (3 - 2 * t);
const rad = (a: number) => (a * Math.PI) / 180;

/** Плавная кривая через точки [t, v] без проскоков между ними (монотонный кубический сплайн): выход за точки — только там, где он в самих точках. */
export function smoothCurve(points: [number, number][]): (t: number) => number {
  const n = points.length;
  const slope = points.slice(1).map(([t1, v1], i) => (v1 - points[i][1]) / (t1 - points[i][0]));
  const tangent = points.map((_, i) => {
    if (i === 0) return slope[0];
    if (i === n - 1) return slope[n - 2];
    const [a, b] = [slope[i - 1], slope[i]];
    return a * b <= 0 ? 0 : (2 * a * b) / (a + b);
  });
  return (t: number) => {
    if (t <= points[0][0]) return points[0][1];
    for (let i = 1; i < n; i++) {
      const [t0, v0] = points[i - 1], [t1, v1] = points[i];
      if (t > t1) continue;
      const h = t1 - t0, u = (t - t0) / h, u2 = u * u, u3 = u2 * u;
      return (2 * u3 - 3 * u2 + 1) * v0 + (u3 - 2 * u2 + u) * h * tangent[i - 1] + (-2 * u3 + 3 * u2) * v1 + (u3 - u2) * h * tangent[i];
    }
    return points[n - 1][1];
  };
}

/** «Дверь-вертушка» (видео K108): слайды — створки вертушки крестом на общей вертикальной оси в середине слайда.
 *  Ход Keynote: медленный разгон, к 30 % перехода створка прошла треть пути, к половине встала; с «Отскоком» она
 *  проскакивает градусов на 8 и возвращается. «Справа налево» (`left`) — правая сторона старого уходит вглубь, новый приходит слева. */
const REVOLVING_STEPS = 40;
const REVOLVING_PATH: [number, number][] = [[0, 0], [0.12, 0.07], [0.22, 0.17], [0.3, 0.33], [0.375, 0.5], [0.5, 1], [0.66, 1]];
const REVOLVING_BOUNCE: [number, number][] = [[0.78, 1.09], [0.93, 1], [1, 1]];
function revolvingDoorFrames(direction: Direction, bounce: boolean, stage: Size): TransitionFrames {
  const sign = direction === "right" ? -1 : 1;
  // Камера близко («внутри вертушки»): ближняя створка заметно крупнее.
  const perspective = Math.round(stage.width * 0.9);
  const door = (a: number) => `perspective(${perspective}px) ${deg("Y", r2(a))}`;
  const path = smoothCurve(bounce ? [...REVOLVING_PATH, ...REVOLVING_BOUNCE] : [...REVOLVING_PATH, [1, 1]]);
  const outgoing: Keyframe[] = [], incoming: Keyframe[] = [];
  for (let k = 0; k <= REVOLVING_STEPS; k++) {
    const t = k / REVOLVING_STEPS, turned = 90 * path(t);
    // Старый слайд уходит целиком до покачивания: дальше он за краем.
    // Ребром к зрителю слайд скрыт: иначе по оси остаётся светлая черта.
    outgoing.push({ transform: door(Math.min(90, turned) * sign), opacity: turned >= 89.5 ? 0 : 1, offset: t });
    incoming.push({ transform: door((turned - 90) * sign), opacity: turned <= 0.5 ? 0 : 1, offset: t });
  }
  // Половины створок — в своих рамках (вдвое меньше памяти, чем копия слайда с обрезкой). Ближние к зрителю — над дальними:
  // у старого (для `left`) ближе левая половина, у нового — правая; они по разные стороны оси и друг друга не закрывают.
  // Ближняя рамка заходит за ось на 2 px: без нахлёста по шву видна щель.
  const half = Math.round(stage.width / 2), overlap = 2;
  const left = (near: boolean) => ({ box: { x: 0, y: 0, width: near ? half + overlap : half, height: stage.height }, origin: `${half}px 50%` });
  const right = (near: boolean) => ({ box: { x: near ? half - overlap : half, y: 0, width: stage.width - half + (near ? overlap : 0), height: stage.height }, origin: `${near ? overlap : 0}px 50%` });
  const [outNear, outFar] = sign > 0 ? [left(true), right(false)] : [right(true), left(false)];
  const [incNear, incFar] = sign > 0 ? [right(true), left(false)] : [left(true), right(false)];
  return {
    outgoing: [],
    incoming: [],
    incomingOnTop: true,
    backdrop: "#000000",
    easing: "linear",
    pieces: [
      { of: "outgoing", ...outFar, keyframes: outgoing, layer: 1 },
      { of: "incoming", ...incFar, keyframes: incoming, layer: 1 },
      { of: "outgoing", ...outNear, keyframes: outgoing, layer: 2 },
      { of: "incoming", ...incNear, keyframes: incoming, layer: 2 },
    ],
  };
}

/** «Зеркальное отображение» (видео K108, 2 с): половина слайда складывается к зрителю по средней линии и ложится на другую;
 *  на обороте — та же половина нового слайда. Камера близко, как у «Отражения» (1,61 ширины): поднятая створка крупнее.
 *  Ход Keynote: до трети пути стоит и только темнеет, к половине — 28°, ребром — к 77 %. Под створкой — её тень: чёрная у сгиба, дальше серая, растворяется.
 *  Затемнение — градиентами поверх половин в своих рамках, без фильтров: фильтр на копии слайда — ещё буфер на весь экран. */
const FLOP_STEPS = 60;
// До 49 % край створки за верхом экрана: угол там — по длине тени (она растёт с углом так же, как после).
export const FLOP_TURN = smoothCurve([[0, 0], [0.2, 0.5], [0.3, 2], [0.343, 6], [0.385, 10], [0.418, 14.5], [0.451, 20], [0.49, 25.5], [0.525, 31.5], [0.55, 35.5], [0.575, 41.5], [0.6, 46], [0.625, 51], [0.65, 58.5], [0.675, 66], [0.7, 74], [0.725, 83], [0.765, 90], [0.793, 104.5], [0.818, 116], [0.843, 127], [0.868, 138], [0.893, 149], [0.925, 157], [0.96, 170], [1, 180]]);
/** Затемнение лица старой створки по времени (кадры K108): у сгиба, посередине и у дальнего края. */
export const FLOP_FACE_HINGE = smoothCurve([[0, 0], [0.1, 0.09], [0.2, 0.24], [0.325, 0.51], [0.45, 0.75], [0.55, 0.83], [0.625, 0.87], [0.7, 0.905], [0.77, 0.91], [1, 0.91]]);
export const FLOP_FACE_MID = smoothCurve([[0, 0], [0.1, 0.03], [0.2, 0.08], [0.325, 0.17], [0.45, 0.31], [0.55, 0.41], [0.625, 0.59], [0.7, 0.815], [0.77, 0.87], [1, 0.87]]);
export const FLOP_FACE_FAR = smoothCurve([[0, 0], [0.2, 0.01], [0.325, 0.02], [0.45, 0.06], [0.55, 0.21], [0.625, 0.46], [0.7, 0.735], [0.75, 0.8], [0.77, 0.85], [1, 0.85]]);
/** Оборот новой створки: сразу после ребра тёмный, у сгиба светлеет быстро, дальний край — к концу. */
export const FLOP_BACK_HINGE = smoothCurve([[0, 0.2], [0.765, 0.2], [0.8, 0.12], [0.825, 0.1], [0.85, 0.07], [0.875, 0.05], [0.9, 0.03], [0.95, 0], [1, 0]]);
export const FLOP_BACK_FAR = smoothCurve([[0, 0.22], [0.765, 0.22], [0.8, 0.38], [0.825, 0.44], [0.84, 0.44], [0.855, 0.35], [0.87, 0.3], [0.885, 0.25], [0.9, 0.17], [0.925, 0.13], [0.95, 0.03], [1, 0]]);
/** Тень створки на неподвижной половине по углу створки (доли половины): чёрная полоса, где растворяется серая, и сила тени у сгиба. */
export const FLOP_SHADOW_DARK = smoothCurve([[0, 0], [25, 0], [28, 0.005], [34, 0.012], [38.6, 0.02], [42, 0.03], [45.6, 0.04], [49, 0.047], [53, 0.062], [57, 0.077], [64, 0.101], [71, 0.131], [76, 0.158], [84, 0.203], [90, 0.225]]);
export const FLOP_SHADOW_END = smoothCurve([[0, 0], [2, 0.002], [6, 0.01], [10, 0.02], [14.5, 0.035], [20, 0.057], [25.6, 0.082], [31, 0.114], [38.6, 0.163], [45.6, 0.213], [53, 0.272], [64, 0.363], [76, 0.475], [84, 0.551], [90, 0.585]]);
export const FLOP_SHADOW_STRENGTH = smoothCurve([[0, 0], [2, 0.18], [6, 0.45], [10, 0.66], [14.5, 0.8], [20, 0.9], [28, 1], [180, 1]]);
/** Фокус камеры в ширинах экрана — как у «Отражения» (подобран по K108). */
const FLOP_FOCAL = 1.61;
/** Где створка, где неподвижная половина и куда смотрит дальний от сгиба край створки (`far`) и половины (`restFar`). */
const FLOP_HALVES: Record<Direction, { flap: "top" | "bottom" | "left" | "right"; axis: "X" | "Y"; sign: number; far: string; restFar: string }> = {
  down: { flap: "top", axis: "X", sign: -1, far: "to top", restFar: "to bottom" },
  up: { flap: "bottom", axis: "X", sign: 1, far: "to bottom", restFar: "to top" },
  left: { flap: "right", axis: "Y", sign: -1, far: "to right", restFar: "to left" },
  right: { flap: "left", axis: "Y", sign: 1, far: "to left", restFar: "to right" },
};
/** Поза «Зеркального отображения» на доле пути `t`: угол створки к зрителю (0…180°) и затемнения — точки [чернота, % половины от сгиба].
 *  `face` — лицо старой створки, `back` — оборот новой, `rest` — тень на неподвижной половине (может уходить за 100 %).
 *  `perspective` — фокус камеры в пикселях, `half` — длина створки (половина слайда поперёк сгиба). */
export interface FlopPose {
  angle: number;
  face: [number, number][];
  back: [number, number][];
  rest: [number, number][];
}
export function flopPose(t: number, perspective: number, half: number): FlopPose {
  const clamp = (v: number) => Math.max(0, Math.min(1, v));
  const a = Math.min(180, Math.max(0, FLOP_TURN(t))), b = 180 - a;
  const shown = a < 90;
  // Лицо старой створки. У самого сгиба поднятая створка темнеет круче: тёмная размытая полоса, а не тонкая чёрная нить по линии сгиба.
  const hingeShade = FLOP_FACE_HINGE(t), midShade = FLOP_FACE_MID(t);
  const fold = Math.max(hingeShade, hingeShade + (0.87 - hingeShade) * clamp((a - 10) / 15));
  const face: [number, number][] = [[fold, 0], [hingeShade + ((midShade - hingeShade) * 7) / 50, 7], [midShade, 50], [FLOP_FACE_FAR(t), 100]];
  // Оборот новой: темнеет к краю не ровно — посередине лишь треть разницы (K108).
  const hinge = FLOP_BACK_HINGE(t), farEdge = FLOP_BACK_FAR(t);
  const back: [number, number][] = [[hinge, 0], [hinge + 0.3 * (farEdge - hinge), 50], [farEdge, 100]];
  // Тень на неподвижной половине: до ребра — от сгиба, после — за дальним краем оборота (его проекция при этой камере).
  const lift = shown ? a : b;
  if (lift < 1) return { angle: a, face, back, rest: [[0, 0], [0, 100]] };
  const edge = shown ? 0 : (Math.cos(rad(b)) * perspective) / (perspective - half * Math.sin(rad(b)));
  const dark = FLOP_SHADOW_DARK(lift), end = Math.max(dark + 0.02, FLOP_SHADOW_END(lift));
  const strength = Math.min(1, FLOP_SHADOW_STRENGTH(lift));
  const at = (x: number) => 100 * (edge + x);
  const fade = (x: number) => dark + x * (end - dark);
  // Поднятая створка: чёрная полоса у сгиба плавно (за 2 % половины) переходит в серую; чем выше створка, тем гуще:
  // на 28° ≈ 0,8 (K108 на 50 %), с 58° — 0,9. Опущенная за ребро: под краем без чёрной полосы — от 0,81 тень сразу
  // плавно растворяется (K108, 84–86 %).
  const top = 0.8 + 0.1 * clamp((lift - 28) / 30);
  const stops: [number, number][] = shown
    ? [[top, at(0)], [top, at(Math.max(0, dark - 0.005))], [top - 0.06, at(dark + 0.015)], [Math.min(0.77, top - 0.07), at(end - Math.min(0.08, 0.6 * (end - dark)))], [0.45, at(end - Math.min(0.035, 0.3 * (end - dark)))], [0, at(end)]]
    : [[0.81, at(0)], [0.81, at(dark)], [0.7, at(fade(0.2))], [0.52, at(fade(0.4))], [0.3, at(fade(0.6))], [0.11, at(fade(0.8))], [0, at(end)]];
  return { angle: a, face, back, rest: [[0, Math.max(0, at(0) - 0.5)], ...stops.map(([v, x]): [number, number] => [v * strength, x])] };
}

/** Фокус камеры «Зеркального отображения» в пикселях для сцены шириной `width`. */
export const flopPerspective = (width: number) => Math.round(width * FLOP_FOCAL);

function flopFrames(direction: Direction, stage: Size): TransitionFrames {
  const { flap, axis, sign, far, restFar } = FLOP_HALVES[direction];
  const { width: w, height: h } = stage;
  const hw = Math.round(w / 2), hh = Math.round(h / 2);
  const halves = {
    top: { box: { x: 0, y: 0, width: w, height: hh }, origin: "50% 100%" },
    bottom: { box: { x: 0, y: hh, width: w, height: h - hh }, origin: "50% 0%" },
    left: { box: { x: 0, y: 0, width: hw, height: h }, origin: "100% 50%" },
    right: { box: { x: hw, y: 0, width: w - hw, height: h }, origin: "0% 50%" },
  };
  const rest = ({ top: "bottom", bottom: "top", left: "right", right: "left" } as const)[flap];
  const perspective = flopPerspective(w);
  /** Длина створки: высота половины слайда для горизонтального сгиба, ширина — для вертикального. */
  const half = axis === "X" ? hh : hw;
  const turn = (a: number) => `perspective(${perspective}px) ${deg(axis, r2(a * sign))}`;
  const black = (a: number) => `rgba(0, 0, 0, ${r2(Math.max(0, Math.min(1, a)))})`;
  const gradient = (to: string, stops: [number, number][]) => `linear-gradient(${to}, ${stops.map(([a, at]) => `${black(a)} ${r2(Math.max(0, Math.min(100, at)))}%`).join(", ")})`;
  const still: Keyframe[] = [{ transform: "none" }, { transform: "none" }];
  const front: Keyframe[] = [], back: Keyframe[] = [], frontShade: Keyframe[] = [], backShade: Keyframe[] = [], restShade: Keyframe[] = [];
  for (let k = 0; k <= FLOP_STEPS; k++) {
    const t = k / FLOP_STEPS, pose = flopPose(t, perspective, half), a = pose.angle, b = 180 - a;
    const shown = a < 90;
    front.push({ transform: turn(shown ? a : 90), opacity: shown ? 1 : 0, offset: t });
    back.push({ transform: turn(shown ? -90 : -b), opacity: shown ? 0 : 1, offset: t });
    // Градиенты идут от сгиба: у лица — к дальнему краю створки, у оборота и тени — к дальнему краю половины.
    frontShade.push({ background: gradient(far, pose.face), offset: t, easing: "step-end" });
    backShade.push({ background: gradient(restFar, pose.back), offset: t, easing: "step-end" });
    restShade.push({ background: gradient(restFar, pose.rest), offset: t, easing: "step-end" });
  }
  return {
    outgoing: [],
    incoming: [],
    incomingOnTop: true,
    backdrop: "#000000",
    easing: "linear",
    pieces: [
      { of: "incoming", ...halves[flap], keyframes: still, layer: 1 },
      { of: "outgoing", ...halves[rest], keyframes: still, shade: restShade, layer: 1 },
      { of: "outgoing", ...halves[flap], keyframes: front, shade: frontShade, layer: 2 },
      { of: "incoming", ...halves[rest], keyframes: back, shade: backShade, layer: 2 },
    ],
  };
}

/** «Отражение» (видео K108): взгляд изнутри коробки издали — стены со слайдами поворачиваются, сверху тёмный потолок,
 *  внизу тёмное отражение стен. «Слева» (`left`) — новая стена приходит слева. */
const REFLECTION_STEPS = 32;
function reflectionFrames(direction: Direction, stage: Size): TransitionFrames {
  const sign = direction === "right" ? -1 : 1;
  const pivot = stage.width / 2;
  const perspective = Math.round(pivot * 1.6);
  const out: Keyframe[] = [], inc: Keyframe[] = [], outMirror: Keyframe[] = [], incMirror: Keyframe[] = [];
  for (let k = 0; k <= REFLECTION_STEPS; k++) {
    const t = k / REFLECTION_STEPS, turned = 90 * smooth(t);
    // Камера отъезжает к середине пути и возвращается: видны потолок и пол.
    const back = r2(-pivot * 0.55 * Math.sin(Math.PI * t));
    const pose = (a: number) => `perspective(${perspective}px) translateZ(${back}px) translateZ(${pivot}px) ${deg("Y", r2(a))} translateZ(${-pivot}px)`;
    // Свет стены по углу к взгляду: впереди светлая, сбоку серая (кадры K108).
    const light = (a: number) => r2(0.45 + 0.55 * Math.cos(rad(a)) ** 2);
    const a = -turned * sign, b = (90 - turned) * sign;
    out.push({ transform: pose(a), filter: `brightness(${light(a)})`, offset: t });
    inc.push({ transform: pose(b), filter: `brightness(${light(b)})`, offset: t });
    outMirror.push({ transform: `${pose(a)} translateY(100%) scaleY(-1)`, filter: `brightness(${r2(light(a) * 0.3)})`, offset: t });
    incMirror.push({ transform: `${pose(b)} translateY(100%) scaleY(-1)`, filter: `brightness(${r2(light(b) * 0.3)})`, offset: t });
  }
  return {
    outgoing: [],
    incoming: [],
    incomingOnTop: true,
    backdrop: "#000000",
    easing: "linear",
    pieces: [
      { of: "outgoing", origin: "50% 50%", keyframes: outMirror },
      { of: "incoming", origin: "50% 50%", keyframes: incMirror },
      { of: "outgoing", origin: "50% 50%", keyframes: out },
      { of: "incoming", origin: "50% 50%", keyframes: inc },
    ],
  };
}

/** «Со свистом» (видео K108): новый слайд прилетает издалека, кувыркаясь вокруг вертикали (оборот серый),
 *  на последней трети ложится лицом с небольшим креном; по полу бежит размытая тень. Старый слайд стоит. */
const SWOOSH_STEPS = 32;
const SWOOSH_START_X: Record<SwooshFrom, number> = { left: -0.35, center: 0, right: 0.35 };
function swooshTransitionFrames(from: SwooshFrom, stage: Size): TransitionFrames {
  const { width: w, height: h } = stage;
  const side = Math.sign(SWOOSH_START_X[from]) || 1;
  const incoming: Keyframe[] = [], shadow: Keyframe[] = [];
  for (let k = 0; k <= SWOOSH_STEPS; k++) {
    const t = k / SWOOSH_STEPS;
    // Подлёт с разгоном (K108): до середины пути слайд мелкий вдали, к 0,9 пути влетает на место.
    const left = 1 - Math.min(1, t / 0.9);
    const fly = 1 - left ** 2.2;
    const x = r2(w * SWOOSH_START_X[from] * left);
    const y = r2(-h * 0.3 * left ** 1.5);
    const z = r2(-w * 12 * left ** 2.2);
    // Полтора оборота вокруг вертикали к 0,8 пути, затем крен в плоскости экрана гаснет.
    const spin = r2(540 * (1 - smooth(Math.min(1, t / 0.8))));
    const roll = r2(-side * 25 * (1 - smooth(Math.min(1, Math.max(0, (t - 0.35) / 0.6)))));
    const facing = Math.cos(rad(spin));
    incoming.push({ transform: `perspective(${w}px) translate3d(${x}px, ${y}px, ${z}px) rotateY(${spin}deg) rotateZ(${roll}deg)`, filter: `brightness(${r2(facing < 0 ? 0.45 : 0.45 + 0.55 * facing)})`, offset: t });
    // Тень растёт, пока слайд приближается, и сходит на нет, когда он ложится.
    const dark = r2(Math.max(0, Math.sin(Math.PI * Math.min(1, Math.max(0, (t - 0.1) / 0.8)))) * 0.6);
    shadow.push({ transform: `translate(-50%, -50%) translate(${r2(x * 0.5)}px, ${r2(h * 0.42)}px) scale(${r2(0.15 + 0.85 * fly)}, 1)`, opacity: k === 0 || k === SWOOSH_STEPS ? 0 : dark, offset: t });
  }
  return {
    outgoing: [],
    incoming,
    incomingOnTop: true,
    easing: "linear",
    overlay: { background: "rgba(0, 0, 0, 0.85)", size: Math.round(h * 0.07), width: Math.round(w * 0.6), shadow: "blur(12px)", keyframes: shadow },
  };
}

/** Сдвиг в процентах своего размера, без хвостов плавающей точки. */
const shift = (x: number, y: number, percent: number) => `translate(${x * percent}%, ${y * percent}%)`;

/** `stage` — размер сцены в пикселях: глубина куба — половина стороны. */
/** Цена слайдов для переходов из кусков: `slideNodes` — узлов в старом и новом слайде вместе. */
export interface TransitionCost {
  slideNodes?: number;
  /** Сплошной фон старого слайда: им залиты пустые клетки «Сетки». */
  background?: string;
}

/** «Сетка» (замер K101, 2 с): масштаб камеры над стеной клеток и сдвиг стены в клетках по доле пути. Шов — 4 % клетки. */
export const GRID_SCALE_PTS: [number, number][] = [[0, 1], [0.03, 1], [0.07, 0.967], [0.12, 0.905], [0.17, 0.82], [0.22, 0.745], [0.27, 0.69], [0.32, 0.669], [0.695, 0.669], [0.745, 0.7], [0.795, 0.765], [0.845, 0.85], [0.895, 0.93], [0.945, 0.981], [0.97, 1], [1, 1]];
export const GRID_SHIFT_PTS: [number, number][] = [[0, 0], [0.32, 0], [0.37, 0.02], [0.42, 0.13], [0.47, 0.33], [0.495, 0.5], [0.52, 0.6], [0.545, 0.74], [0.57, 0.82], [0.595, 0.9], [0.62, 0.955], [0.645, 0.99], [0.67, 1], [1, 1]];
export const GRID_SEAM = 0.04;
const GRID_SCALE = smoothCurve(GRID_SCALE_PTS);
const GRID_SHIFT = smoothCurve(GRID_SHIFT_PTS);
const GRID_STEPS = 40;
function gridFrames(direction: Direction, stage: Size, background = "#ffffff"): TransitionFrames {
  const { width: w, height: h } = stage;
  const [dx, dy] = vector(direction);
  const pw = w * (1 + GRID_SEAM), ph = h * (1 + GRID_SEAM);
  const pose = (x: number, y: number, s: number, offset: number): Keyframe => ({ transform: `translate(${r2(x)}px, ${r2(y)}px) scale(${round3(s)})`, offset });
  const outgoing: Keyframe[] = [], incoming: Keyframe[] = [], seams: Keyframe[] = [];
  for (let i = 0; i <= GRID_STEPS; i++) {
    const p = i / GRID_STEPS, s = GRID_SCALE(p), k = GRID_SHIFT(p);
    // Стена едет на клетку: старый — на k клеток, новый — из соседней клетки с другой стороны.
    outgoing.push(pose(dx * k * s * pw, dy * k * s * ph, s, p));
    incoming.push(pose(dx * (k - 1) * s * pw, dy * (k - 1) * s * ph, s, p));
    // Плитка швов — одна клетка стены: её размер и место повторяют клетку.
    const [cw, ch] = [s * pw, s * ph];
    const at = `${r2(w / 2 + dx * k * cw - cw / 2)}px ${r2(h / 2 + dy * k * ch - ch / 2)}px`, tile = `${r2(cw)}px ${r2(ch)}px`;
    seams.push({ backgroundSize: `${tile}, ${tile}`, backgroundPosition: `${at}, ${at}`, offset: p });
  }
  // Шов — края плитки: клетка в её середине, чёрное только между клетками.
  const edge = round3((GRID_SEAM / 2 / (1 + GRID_SEAM)) * 100);
  const line = (to: string) => `linear-gradient(${to}, #000 ${edge}%, transparent ${edge}%, transparent ${r2(100 - edge)}%, #000 ${r2(100 - edge)}%)`;
  // Швы — узором фона самой сцены под слайдами: накладка во весь экран — ещё один слой ≈33 МБ на ретине (замер Mac: пик +110 МБ).
  return { outgoing, incoming, incomingOnTop: true, backdrop: `${line("to right")}, ${line("to bottom")}, ${background}`, backdropFrames: seams, easing: "linear" };
}

/** Плавность растворения у Keynote 14.5 — плавно с обоих концов: и переход «Наплыв», и появление «Растворение»
 * (запись g3 05.12: к четверти времени ≈12–15 %, к середине — половина, к трём четвертям ≈84 %). */
export const DISSOLVE_EASE = "cubic-bezier(0.42, 0, 0.58, 1)";

/** Своя плавность появления или исчезновения объекта; `undefined` — общая плавность показа. */
export function buildEasing(effect: BuildEffect): string | undefined {
  return effect.type === "dissolve" ? DISSOLVE_EASE : undefined;
}

export function transitionFrames(t: Transition, stage: Size = { width: 1920, height: 1080 }, cost: TransitionCost = {}): TransitionFrames {
  const e = t.effect;
  switch (e.type) {
    case "dissolve":
    // «Волшебный сдвиг» без моделей слайдов (общие объекты не найти) — наплыв.
    case "magicMove":
      return { outgoing: [], incoming: [{ opacity: 0 }, { opacity: 1 }], incomingOnTop: true, easing: DISSOLVE_EASE };
    case "push": {
      const [x, y] = vector(e.direction);
      return { outgoing: [pct(0, 0), pct(x, y)], incoming: [pct(-x, -y), pct(0, 0)], incomingOnTop: true };
    }
    case "moveIn": {
      const [x, y] = vector(e.direction);
      return { outgoing: [], incoming: [pct(-x, -y), pct(0, 0)], incomingOnTop: true };
    }
    case "reveal": {
      const [x, y] = vector(e.direction);
      return { outgoing: [pct(0, 0), pct(x, y)], incoming: [], incomingOnTop: false };
    }
    case "wipe": {
      // Край шторки идёт в сторону direction: открыто сначала со стороны, откуда она идёт.
      const start: Record<Direction, string> = {
        left: "inset(0% 0% 0% 100%)",
        right: "inset(0% 100% 0% 0%)",
        up: "inset(100% 0% 0% 0%)",
        down: "inset(0% 0% 100% 0%)",
      };
      return { outgoing: [], incoming: [{ clipPath: start[e.direction] }, { clipPath: "inset(0% 0% 0% 0%)" }], incomingOnTop: true };
    }
    case "fadeThroughColor":
      return {
        outgoing: [{ opacity: 1 }, { opacity: 0, offset: 0.5 }, { opacity: 0 }],
        incoming: [{ opacity: 0 }, { opacity: 0, offset: 0.5 }, { opacity: 1 }],
        incomingOnTop: true,
        backdrop: e.color.slice(0, 7),
      };
    case "zoom":
      return zoomFrames(e.motion, e.bounce);
    case "cube": {
      const { axis, sign } = turn(e.direction);
      const depth = (axis === "Y" ? stage.width : stage.height) / 2;
      const face = (a: number, offset?: number) => ({
        transform: `${PERSPECTIVE} translateZ(${-depth}px) ${deg(axis, a)} translateZ(${depth}px)`,
        ...(offset === undefined ? {} : { offset }),
      });
      if (e.bounce) {
        // Куб целиком поворачивается на `turned` градусов: старая грань уходит, новая встаёт на её место.
        return {
          outgoing: TURN_BOUNCE.map(([offset, turned]) => face(turned * sign, offset)),
          incoming: TURN_BOUNCE.map(([offset, turned]) => face((turned - 90) * sign, offset)),
          incomingOnTop: true,
          backdrop: "#000",
        };
      }
      return { outgoing: [face(0), face(90 * sign)], incoming: [face(-90 * sign), face(0)], incomingOnTop: true, backdrop: "#000" };
    }
    case "flip": {
      const { axis, sign } = turn(e.direction);
      const side = (a: number, offset?: number) => ({ transform: `${PERSPECTIVE} ${deg(axis, a)}`, ...(offset === undefined ? {} : { offset }) });
      if (e.bounce)
        return {
          outgoing: [side(0), side(90 * sign, 0.5), side(90 * sign)],
          incoming: [side(-90 * sign), side(-90 * sign, 0.5), ...FLIP_BOUNCE.map(([offset, a]) => side(a * sign, offset))],
          incomingOnTop: true,
          backdrop: "#000",
        };
      return {
        outgoing: [side(0), side(90 * sign, 0.5), side(90 * sign)],
        incoming: [side(-90 * sign), side(-90 * sign, 0.5), side(0)],
        incomingOnTop: true,
        backdrop: "#000",
      };
    }
    case "iris": {
      // 71% от «средней диагонали» круга CSS — как раз до углов слайда.
      const open = [{ clipPath: "circle(0% at 50% 50%)" }, { clipPath: "circle(71% at 50% 50%)" }];
      // «Внутрь»: старый слайд сжимается кругом к середине, открывая новый под собой.
      if (e.inward) return { outgoing: [...open].reverse(), incoming: [], incomingOnTop: false };
      return { outgoing: [], incoming: open, incomingOnTop: true };
    }
    case "swing": {
      const hinge = (a: number, offset: number) => ({ transformOrigin: "50% 0%", transform: `${PERSPECTIVE} ${deg("X", a)}`, offset });
      return {
        outgoing: [],
        incoming: [hinge(-90, 0), hinge(0, 0.55), hinge(12, 0.72), hinge(-5, 0.86), hinge(0, 1)],
        incomingOnTop: true,
      };
    }
    case "revolve": {
      // Новый слайд поворачивается в плоскости экрана на петле в углу и ложится поверх старого (видео K102).
      const { origin, from } = REVOLVE[e.direction];
      const at = (a: number) => ({ transformOrigin: origin, transform: `rotate(${a}deg)` });
      return { outgoing: [], incoming: [at(from), at(0)], incomingOnTop: true, easing: "ease-in-out" };
    }
    case "fall": {
      // Поворот вокруг нижнего края при камере в середине сцены: перспектива у середины, петля — сдвигом.
      const focal = r2(FALL_FOCAL * stage.width), half = r2(stage.height / 2);
      const tip = ([offset, a]: [number, number]) => ({ transformOrigin: "50% 50%", transform: `perspective(${focal}px) translateY(${half}px) rotateX(${-a || 0}deg) translateY(${-half}px)`, offset });
      return { outgoing: FALL_ANGLE.map(tip), incoming: [], incomingOnTop: false, easing: "linear" };
    }
    case "drop": {
      const at = (y: number, offset: number) => ({ transform: `translate(0%, ${y}%)`, offset });
      return { outgoing: [], incoming: [at(-100, 0), at(0, 0.6), at(-4, 0.8), at(0, 1)], incomingOnTop: true };
    }
    case "twirl": {
      // Старый к середине пути раскручивается и сжимается до 0,25, темнея; новый с того же положения докручивается до 720° (K116).
      // Притемнение задано до середины пути и для нового идёт в обратном порядке — зеркально вокруг 48,5 %, как у Keynote.
      const [turn, size, light] = [TWIRL_SHOW_TURN, TWIRL_SCALE, TWIRL_LIGHT].map(linearCurve);
      const spin = (a: number, t: number, opacity: number, offset: number): Keyframe => ({ transform: `rotate(${r2(a)}deg) scale(${round3(size(t))})`, filter: `brightness(${round3(light(Math.min(t, TWIRL_LIGHT_MIRROR - t)))})`, opacity, offset });
      const half = steps(TWIRL_STEPS).map((k) => k / 2);
      const outgoing = half.map((t) => spin(turn(t), t, 1, t));
      const incoming = half.map((t) => spin(turn(0.5 + t) - 720, 0.5 + t, 1, round3(0.5 + t)));
      const meet = turn(0.5);
      return {
        outgoing: [...outgoing, spin(meet, 0.5, 0, 0.5), spin(meet, 0.5, 0, 1)],
        incoming: [spin(meet - 720, 0.5, 0, 0), spin(meet - 720, 0.5, 0, 0.5), ...incoming],
        incomingOnTop: true,
        backdrop: "#000000",
        easing: "linear",
      };
    }
    case "switch": {
      // Ножницы на плоскости (K116): слайды масштабом s вокруг середины шва, повёрнуты на ±угол вокруг точки шва.
      // Точка отсчёта — середина слайда, как у всех переходов: своя точка вращения осталась бы на слайде в следующем переходе
      // (заливка анимации держит её), и «Кружение» после «Переключения» крутилось бы вокруг угла.
      // Вокруг середины C: translate(P − C) rotate(±a) translate(M − P) scale(s) translate(C − M + сдвиг стопки), P — точка шва, M — середина шва.
      const [w, h] = [stage.width, stage.height];
      const card = ([offset, v, a, q, s]: [number, number, number, number, number], old: boolean): Keyframe => {
        const qx = r2(q * w);
        return { transform: `translate(${r2(qx - w / 2)}px, ${r2(h * (1 - v) - h / 2)}px) rotate(${old ? a : -a || 0}deg) translate(${r2(w / 2 - qx)}px, 0px) scale(${s}) translate(0px, ${r2(old ? -h / 2 : h / 2)}px)`, offset };
      };
      return { outgoing: SWITCH_KEYNOTE.map((k) => card(k, true)), incoming: SWITCH_KEYNOTE.map((k) => card(k, false)), incomingOnTop: true, backdrop: "#000000", easing: "linear" };
    }
    case "swap": {
      const card = (x: number, a: number, s: number, offset: number) => ({ transform: `${PERSPECTIVE} translateX(${x}%) ${deg("Y", a)} scale(${s})`, offset });
      return {
        outgoing: [card(0, 0, 1, 0), card(-50, 45, 0.7, 0.5), card(0, 0, 0.5, 1)],
        incoming: [card(50, -45, 0.5, 0), card(50, -45, 0.7, 0.5), card(0, 0, 1, 1)],
        incomingOnTop: true,
      };
    }
    case "clothesline": {
      // Слайды висят на верёвке выше экрана: едущий слайд отстаёт низом, остановившийся качается (видео K101).
      const dx = e.direction === "right" ? 1 : -1;
      const hang = ([offset, x, a]: [number, number, number]) => ({ transformOrigin: "50% -60%", transform: `translate(${x * dx || 0}%, 0%) rotate(${a * dx || 0}deg)`, offset });
      return {
        outgoing: CLOTHESLINE_OUT.map(hang),
        incoming: CLOTHESLINE_IN.map(hang),
        incomingOnTop: true,
        backdrop: "#000000",
        easing: "linear",
      };
    }
    case "droplet": {
      // Из середины расходятся мягкие тёмные кольца-волны; за передним фронтом проступает новый слайд (видео K101).
      const size = Math.ceil(Math.hypot(stage.width, stage.height) * 1.1);
      // Радиус фронта (92 % круга) в процентах clip-path: опора — диагональ сцены / √2.
      const front = (k: number) => Math.round(((k * 0.92 * size) / 2 / (Math.hypot(stage.width, stage.height) / Math.SQRT2)) * 1000) / 10;
      return {
        outgoing: [],
        incoming: DROPLET_STEPS.map(([offset, k]) => ({ clipPath: `circle(${front(k)}% at 50% 50%)`, offset })),
        incomingOnTop: true,
        easing: "linear",
        overlay: {
          background: DROPLET_RINGS,
          size,
          keyframes: DROPLET_STEPS.map(([offset, k, opacity]) => ({ transform: `translate(-50%, -50%) scale(${k})`, opacity, offset })),
        },
      };
    }
    case "confetti": {
      // Старый слайд сразу крошится весь пятнышками ≈3 px; крошки тёмные (кувыркаются) — видны и на белом; редеют и гаснут.
      // Под ними новый слайд вырастает из чуть меньшего на чёрном фоне (кадры j-k14e).
      const t = `${CONFETTI_TILE}px ${CONFETTI_TILE}px`;
      const gone = "0px 0px";
      const drop = (k: number) => (e.gravity ? k * 900 : k * 12);
      const pos = (k: number) => [0, 1, 2].map((i) => `${i * 17 + k * (i - 1) * 6}px ${drop(k) * (1 + i * 0.25)}px`).join(", ") + ", 50% 50%";
      const frame = (sizes: string[], solid: string, k: number, opacity: number, offset: number) => ({ maskSize: [...sizes, solid].join(", "), maskPosition: pos(k), opacity, offset });
      const crumbs = confettiCrumbs("#3a3a3a");
      const darkLayers = (k: number) => crumbs.slice(0, 2).map((c, i) => `${c} ${i * 23 + 11}px ${drop(k) * (1.1 + i * 0.3) + i * 29}px / ${t}`).join(", ");
      const size = Math.ceil(Math.hypot(stage.width, stage.height)) + 4;
      return {
        outgoing: [
          frame([t, t, t], "300% 300%", 0, 1, 0),
          frame([t, t, t], "0% 0%", 0.12, 1, 0.12),
          frame([t, t, gone], "0% 0%", 0.4, 1, 0.4),
          frame([t, gone, gone], "0% 0%", 0.65, 0.8, 0.65),
          frame([t, gone, gone], "0% 0%", 1, 0, 1),
        ],
        incoming: [
          { transform: "scale(0.88)", offset: 0 },
          { transform: "scale(0.93)", offset: 0.3 },
          { transform: "scale(1)", offset: 0.7 },
          { transform: "scale(1)", offset: 1 },
        ],
        incomingOnTop: false,
        backdrop: "#000000",
        outgoingMask: { image: [...confettiCrumbs(), "radial-gradient(closest-side, #000 75%, transparent 100%)"].join(", "), repeat: "repeat, repeat, repeat, no-repeat" },
        overlay: {
          background: darkLayers(0),
          size,
          keyframes: [
            { transform: "translate(-50%, -50%)", opacity: 0, offset: 0 },
            { transform: "translate(-50%, -50%)", opacity: 0.85, offset: 0.12 },
            { transform: `translate(-50%, calc(-50% + ${drop(0.5)}px))`, opacity: 0.6, offset: 0.5 },
            { transform: `translate(-50%, calc(-50% + ${drop(1)}px))`, opacity: 0, offset: 1 },
          ],
        },
        easing: "linear",
      };
    }
    case "grid":
      return gridFrames(e.direction, stage, cost.background);
    case "blinds": {
      // Запасной путь без WebGL (сцена — `blindsScene`): те же призмы, обратная сторона грани гаснет.
      const { axis, sign } = turn(e.direction);
      const span = axis === "Y" ? stage.width : stage.height;
      const depth = r2(blindsInradius(span / BLINDS_STRIPS));
      const focal = r2((BLINDS_FOCAL * stage.width) / 1920);
      const angle = linearCurve(BLINDS_PRISM_ANGLE);
      const light = linearCurve(BLINDS_IN_LIGHT);
      const times = breaks([BLINDS_PRISM_ANGLE, BLINDS_IN_LIGHT], steps(BLINDS_STEPS));
      const pieces: TransitionPiece[] = [];
      for (let i = 0; i < BLINDS_STRIPS; i++) {
        const mid = r2(((i + 0.5) / BLINDS_STRIPS - 0.5) * span);
        const [to, back] = axis === "Y" ? [`translate3d(${mid}px, 0px, ${-depth}px)`, `translate3d(${-mid}px, 0px, ${depth}px)`] : [`translate3d(0px, ${mid}px, ${-depth}px)`, `translate3d(0px, ${-mid}px, ${depth}px)`];
        const pose = (a: number, lit: number, offset: number) => ({ transform: `perspective(${focal}px) ${to} ${deg(axis, r2(a * sign))} ${back}`, filter: `brightness(${round3(lit)})`, opacity: Math.abs(a) < 90 ? 1 : 0, offset });
        const { clip } = strip(axis, i, BLINDS_STRIPS);
        pieces.push({ of: "outgoing", clip, origin: "50% 50%", keyframes: times.map((t) => pose(angle(t), 1, t)) });
        pieces.push({ of: "incoming", clip, origin: "50% 50%", keyframes: times.map((t) => pose(angle(t) - 120, light(t), t)) });
      }
      return { outgoing: [], incoming: [], incomingOnTop: true, backdrop: "#000000", easing: "linear", pieces };
    }
    case "twist": {
      // Лента: край слайда поворачивается вокруг горизонтали, ближний к началу — раньше; на обороте — новый слайд (видео K105).
      // Ломтик натянут ровно между своими краями (проекция четырёхугольником): соседи сходятся без ступенек.
      return { outgoing: [], incoming: [], incomingOnTop: true, backdrop: "#000000", easing: "linear", pieces: twistPieces(e.direction, e.tilt ?? 3.3, stage, (cost.slideNodes ?? 0) > TWIST_HEAVY_NODES ? TWIST_SLICES_HEAVY : TWIST_SLICES) };
    }
    case "doors": {
      // Старый слайд темнеет, створки распахиваются к зрителю; новый выезжает из глубины и светлеет (видео K105).
      // Темп, свет и камера — G1 по Keynote 14.5: петли у внешних краёв, перспектива у середины сцены.
      const focal = r2((2400 * stage.width) / 1920), hinge = r2(stage.width / 2);
      // `side` 1 — левая створка (петля у левого края), −1 — правая.
      const swing = (side: number) => DOORS_SWING.map(([offset, a, light]) => ({
        transform: `perspective(${focal}px) translateX(${-side * hinge}px) rotateY(${side * a || 0}deg) translateX(${side * hinge}px)`,
        filter: `brightness(${light})`,
        offset,
      }));
      return {
        outgoing: [],
        incoming: DOORS_INCOMING.map(([offset, scale, light]) => ({ transform: `scale(${scale})`, filter: `brightness(${light})`, offset })),
        incomingOnTop: false,
        backdrop: "#000000",
        easing: "linear",
        pieces: [
          { of: "outgoing", clip: "inset(0% 50% 0% 0%)", origin: "50% 50%", keyframes: swing(1) },
          { of: "outgoing", clip: "inset(0% 0% 0% 50%)", origin: "50% 50%", keyframes: swing(-1) },
        ],
      };
    }
    case "pageFlip": {
      // Угол страницы загибается и сгиб проходит через весь слайд; под страницей уже лежит новый (видео K105).
      const { width: w, height: h } = stage;
      const { corner, toward } = PAGE_FLIP[e.direction];
      const c: [number, number] = [corner[0] * w, corner[1] * h];
      const outgoing: Keyframe[] = [];
      const curl: Keyframe[] = [];
      const curlWidth = Math.round(w * PAGE_CURL);
      for (let k = 0; k <= PAGE_FLIP_STEPS; k++) {
        const t = k / PAGE_FLIP_STEPS;
        const ease = pageFlipPace(t);
        const n = toward(ease);
        const far = Math.max(...[[0, 0], [w, 0], [0, h], [w, h]].map(([x, y]) => (x - c[0]) * n[0] + (y - c[1]) * n[1])) + 1;
        const angle = r2((Math.atan2(n[1], n[0]) * 180) / Math.PI);
        const d = far * ease;
        // Загиб — конус: широкий конец у угла, откуда загибается страница. Ось полосы после поворота: (−sin, cos).
        const a = (angle * Math.PI) / 180;
        const wideAtEnd = (c[0] - w / 2) * -Math.sin(a) + (c[1] - h / 2) * Math.cos(a) > 0;
        const cone = wideAtEnd ? "polygon(85% 0%, 100% 0%, 100% 100%, 0% 100%)" : "polygon(0% 0%, 100% 0%, 100% 100%, 85% 100%)";
        const poly = pageLeft(w, h, c, n, d);
        outgoing.push({ clipPath: `polygon(${poly.map(([x, y]) => `${r2((x / w) * 100)}% ${r2((y / h) * 100)}%`).join(", ")})`, offset: t });
        // Середина загиба: точка сгиба напротив середины сцены, полоса — на стороне, где страница ушла.
        const along = (w / 2 - c[0]) * n[0] + (h / 2 - c[1]) * n[1] - d + curlWidth / 2;
        curl.push({ transform: `translate(-50%, -50%) translate(${r2(-along * n[0])}px, ${r2(-along * n[1])}px) rotate(${angle}deg)`, clipPath: cone, opacity: k === 0 || k === PAGE_FLIP_STEPS ? 0 : 1, offset: t });
      }
      return {
        outgoing,
        incoming: [],
        incomingOnTop: false,
        easing: "linear",
        overlay: {
          // Обратная сторона страницы — трубка: у сгиба (правый край полосы смотрит туда, куда идёт сгиб) почти белая,
          // к внешнему краю темнеет до серого, край чёткий (кадры K105, 2–3).
          background: "linear-gradient(90deg, #5a5a5a 0%, #7a7a7a 20%, #a8a8a8 45%, #d8d8d8 75%, #f4f4f4 100%)",
          size: Math.ceil(Math.hypot(w, h)) + 4,
          width: curlWidth,
          // Тень загиба на странице под ним (кадры K105): небольшая, без смещения — внешний край трубки остаётся чётким.
          shadow: "drop-shadow(0px 0px 6px rgba(0, 0, 0, 0.3))",
          keyframes: curl,
        },
      };
    }
    case "revolvingDoor":
      return revolvingDoorFrames(e.direction, e.bounce, stage);
    case "flop":
      return flopFrames(e.direction, stage);
    case "reflection":
      return reflectionFrames(e.direction, stage);
    case "swoosh":
      return swooshTransitionFrames(e.direction, stage);
    case "mosaic": {
      // Запасной CSS-показ без WebGL: переворот сетки 8×5 плиток волной.
      const cols = 8, rows = 5;
      const axis = e.direction === "left" || e.direction === "right" ? "Y" : "X";
      const sign = e.direction === "left" || e.direction === "up" ? -1 : 1;
      const persp = r2(1.611 * stage.width);
      const pieces: TransitionPiece[] = [];
      for (let r = 0; r < rows; r++) {
        for (let c = 0; c < cols; c++) {
          const wave = e.direction === "left" ? (cols - 1 - c) / (cols - 1) : e.direction === "right" ? c / (cols - 1) : e.direction === "down" ? r / (rows - 1) : (rows - 1 - r) / (rows - 1);
          const s = r2(0.44 * wave), m = r2(s + 0.18), end = r2(Math.min(1, s + 0.36));
          const left = r2((c * 100) / cols), right = r2(100 - ((c + 1) * 100) / cols);
          const top = r2((r * 100) / rows), bottom = r2(100 - ((r + 1) * 100) / rows);
          const clip = `inset(${top}% ${right}% ${bottom}% ${left}%)`;
          const origin = `${r2(((c + 0.5) * 100) / cols)}% ${r2(((r + 0.5) * 100) / rows)}%`;
          pieces.push(
            {
              of: "outgoing", clip, origin,
              keyframes: [
                { transform: `perspective(${persp}px) rotate${axis}(0deg)`, opacity: 1, offset: 0 },
                { transform: `perspective(${persp}px) rotate${axis}(0deg)`, opacity: 1, offset: s },
                { transform: `perspective(${persp}px) rotate${axis}(${sign * 90}deg)`, opacity: 0, offset: m },
                { transform: `perspective(${persp}px) rotate${axis}(${sign * 90}deg)`, opacity: 0, offset: 1 },
              ],
            },
            {
              of: "incoming", clip, origin,
              keyframes: [
                { transform: `perspective(${persp}px) rotate${axis}(${-sign * 90}deg)`, opacity: 0, offset: 0 },
                { transform: `perspective(${persp}px) rotate${axis}(${-sign * 90}deg)`, opacity: 0, offset: m },
                { transform: `perspective(${persp}px) rotate${axis}(0deg)`, opacity: 1, offset: end },
                { transform: `perspective(${persp}px) rotate${axis}(0deg)`, opacity: 1, offset: 1 },
              ],
            },
          );
        }
      }
      return { outgoing: [], incoming: [], incomingOnTop: false, backdrop: "#000000", easing: "linear", pieces };
    }
    case "colorPlanes": {
      // Запасной CSS-показ без WebGL: 3D-переворот на чёрном фоне.
      const axis = e.direction === "left" || e.direction === "right" ? "Y" : "X";
      const sign = e.direction === "right" || e.direction === "down" ? 1 : -1;
      const persp = r2(1.611 * stage.width);
      return {
        outgoing: [
          { transform: `perspective(${persp}px) rotate${axis}(0deg)`, opacity: 1, offset: 0 },
          { transform: `perspective(${persp}px) rotate${axis}(${sign * 90}deg)`, opacity: 0, offset: 0.5 },
          { transform: `perspective(${persp}px) rotate${axis}(${sign * 90}deg)`, opacity: 0, offset: 1 },
        ],
        incoming: [
          { transform: `perspective(${persp}px) rotate${axis}(${-sign * 90}deg)`, opacity: 0, offset: 0 },
          { transform: `perspective(${persp}px) rotate${axis}(${-sign * 90}deg)`, opacity: 0, offset: 0.5 },
          { transform: `perspective(${persp}px) rotate${axis}(0deg)`, opacity: 1, offset: 1 },
        ],
        incomingOnTop: false,
        backdrop: "#000000",
        easing: "ease-in-out",
      };
    }
    case "fadeAndMove": {
      // Слайды едут вплотную на чёрном фоне: старый гаснет, новый разгорается (видео K116).
      const [x, y] = vector(e.direction);
      const [moved, outOpacity, inOpacity] = [FADE_MOVE_SHIFT, FADE_MOVE_OUT_OPACITY, FADE_MOVE_IN_OPACITY].map(linearCurve);
      const times = breaks([FADE_MOVE_SHIFT, FADE_MOVE_OUT_OPACITY, FADE_MOVE_IN_OPACITY]);
      return {
        outgoing: times.map((t) => ({ opacity: round3(outOpacity(t)), transform: shift(x, y, r2(moved(t) * 100)), offset: t })),
        incoming: times.map((t) => ({ opacity: round3(inOpacity(t)), transform: shift(x, y, r2((moved(t) - 1) * 100)), offset: t })),
        incomingOnTop: true,
        backdrop: "#000000",
        easing: "linear",
      };
    }
  }
}

const px = (x: number, y: number) => ({ transform: `translate(${x}px, ${y}px)`.replace(/-0px/g, "0px") });

/** Кадры появления (`in`) или исчезновения (`out`) объекта или абзаца. */
/** «Зеркально» с «Отскоком» (замер K80, текст, 4 с от начала эффекта): угол из ширины acos(w/W), ребро на 1,0 с, отскок −35° к 1,8 с. */
const MIRROR_BOUNCE: [number, number, number][] = [
  [0, 180, 0], [0.05, 168, 0.05], [0.1, 155, 0.17], [0.125, 149, 0.22], [0.15, 142, 0.28], [0.175, 126, 0.37], [0.2, 118, 0.45],
  [0.225, 105, 0.58], [0.25, 90, 0.75], [0.275, 70, 0.88], [0.3, 50, 0.95], [0.325, 35, 1], [0.35, 20, 1], [0.375, 0, 1],
  [0.4, -18, 1], [0.425, -28, 1], [0.45, -35, 1], [0.475, -30, 1], [0.5, -23, 1], [0.525, -14, 1], [0.55, 0, 1],
  [0.6, 13, 1], [0.64, 13, 1], [0.7, 0, 1], [1, 0, 1],
];
/** Без «Отскока» (ширина фигуры по кадрам K80, 4 с): ровный разворот, ребром к 0,425 пути, первая четверть почти не видна.
 * Непрозрачность — по цвету середины чёрной фигуры у Keynote: на половине пути 0,64, сплошная к 0,85. */
const MIRROR_CALM: [number, number, number][] = [
  [0, 180, 0], [0.1, 166, 0.02], [0.183, 155, 0.05], [0.25, 146, 0.09], [0.3, 132, 0.15], [0.35, 116, 0.22], [0.4, 99, 0.35], [0.425, 90, 0.42],
  [0.475, 71, 0.56], [0.525, 56, 0.7], [0.575, 42, 0.81], [0.625, 32, 0.87], [0.675, 23, 0.92], [0.725, 16, 0.95], [0.775, 9, 0.97], [0.85, 3, 0.99], [1, 0, 1],
];
/** «Куб» с «Отскоком» (замер K80 на тексте, 4 с): грань выходит из-за угла бледной и темнеет до половины пути (непрозрачность по кадрам), ровно к трети, проскакивает на ~18° к половине пути
 * (надпись уезжает вбок на 3 % ширины слайда) и к трём четвертям успокаивается. */
const CUBE_BOUNCE: [number, number, number][] = [
  [0, -75, 0.12], [0.08, -55, 0.34], [0.15, -41, 0.52], [0.25, -22, 0.77], [0.33, 0, 0.88], [0.42, 12, 0.97], [0.5, 18, 1], [0.58, 8, 1], [0.66, -2, 1], [0.75, -2, 1], [0.85, 0, 1], [1, 0, 1],
];
/** «Куб» без «Отскока» (ширина фигуры по кадрам K80): грань встаёт ровно и проявляется вместе с поворотом. */
const CUBE_CALM: [number, number, number][] = [
  [0, -90, 0], [0.1, -88, 0], [0.125, -87.5, 0.02], [0.145, -87, 0.03], [0.245, -80, 0.07], [0.345, -69, 0.22], [0.445, -52, 0.43], [0.545, -35, 0.63],
  [0.645, -18, 0.8], [0.745, -5, 0.9], [0.8, 0, 0.93], [0.875, 0, 0.97], [0.95, 0, 1], [1, 0, 1],
];

/** Переход «Куб» с «Отскоком»: на сколько градусов повернулся куб к доле пути — проскакивает четверть оборота и возвращается.
 * Форма — как у сборки «Куб» с «Отскоком» (K80), размах меньше: поворачивается весь слайд. Сам переход Keynote не замерен. */
// «Масштаб» по видео Keynote 14 (K98, K99, 2 с). Слайд, который движется, — сверху; второй стоит.
// «Вверх»: новый растёт из 0,07 до 1 (синус к концу) и проявляется к 0,84 времени; «Вниз» — то же для старого в обратную сторону.
// «Внутрь»: новый сжимается с 4,6 до 1 и проявляется к 0,6 времени; «Наружу» — то же для старого в обратную сторону.
// «Отскок» снят у «Вверх» и «Внутрь»; у «Вниз» и «Наружу» Keynote двигает старый слайд, отскок там не замерен.
const ZOOM_STEPS = Array.from({ length: 21 }, (_, i) => i / 20);
const ZOOM_UP_BOUNCE: [number, number][] = [[0, 0.32], [0.23, 0.62], [0.42, 0.88], [0.51, 0.99], [0.6, 1.08], [0.76, 1.03], [0.82, 1], [0.91, 0.97], [1, 1]];
const ZOOM_IN_BOUNCE: [number, number][] = [[0, 4.6], [0.6, 1], [0.68, 0.97], [0.86, 1.04], [1, 1]];
const round3 = (v: number) => Math.round(v * 1000) / 1000;
function zoomFrames(motion: ZoomMotion, bounce: boolean): TransitionFrames {
  const grow = motion === "up" || motion === "down";
  const scaleAt = (u: number) => (grow ? 0.07 + 0.93 * Math.sin((u * Math.PI) / 2) : 1 + 3.6 * (1 - Math.sin((u * Math.PI) / 2)));
  const shownBy = grow ? 0.84 : 0.6;
  const frame = (u: number, scale: number, offset: number): Keyframe => ({ opacity: round3(Math.min(1, u / shownBy)), transform: `scale(${round3(scale)})`, offset });
  const table = bounce && motion === "up" ? ZOOM_UP_BOUNCE : bounce && motion === "in" ? ZOOM_IN_BOUNCE : undefined;
  const coming: Keyframe[] = table
    ? table.map(([u, s]) => ({ opacity: round3(Math.min(1, u / 0.5)), transform: `scale(${s})`, offset: u }))
    : ZOOM_STEPS.map((u) => frame(u, scaleAt(u), u));
  if (motion === "up" || motion === "in") return { outgoing: [], incoming: coming, incomingOnTop: true, easing: "linear" };
  // «Вниз» и «Наружу»: старый слайд проходит путь нового в обратную сторону.
  const going = coming.map((k) => ({ ...k, offset: round3(1 - Number(k.offset)) })).reverse();
  return { outgoing: going, incoming: [], incomingOnTop: false, easing: "linear" };
}

const TURN_BOUNCE: [number, number][] = [[0, 0], [0.5, 90], [0.62, 99], [0.75, 87], [0.87, 91], [1, 90]];
/** Переход «Зеркально» с «Отскоком»: угол нового слайда со второй половины пути (от ребра до места) — проскакивает и возвращается. */
const FLIP_BOUNCE: [number, number][] = [[0.75, 0], [0.82, 12], [0.9, -4], [0.95, 1], [1, 0]];
/** Сборка «Смещение внутрь» с «Отскоком»: какая доля пути осталась (отрицательная — проскочил место). */
const MOVE_IN_BOUNCE: [number, number][] = [[0, 1], [0.6, 0], [0.72, -0.03], [0.85, 0.008], [1, 0]];

/** Полосы «Жалюзи»: каждая раскрывается из своей середины; `open` — доля ширины полосы (замер K80 — 7 полос). */
const BLIND_STRIPS = 7;
function blindsClip(vertical: boolean, open: number | number[]): string {
  const pts: string[] = [];
  const at = (a: number, b: number) => (vertical ? `${a}% ${b}%` : `${b}% ${a}%`);
  for (let i = 0; i < BLIND_STRIPS; i++) {
    const mid = ((i + 0.5) * 100) / BLIND_STRIPS;
    const half = ((typeof open === "number" ? open : open[i]) * 50) / BLIND_STRIPS;
    const lo = Math.round((mid - half) * 100) / 100;
    const hi = Math.round((mid + half) * 100) / 100;
    pts.push(at(lo, 100), at(lo, 0), at(hi, 0), at(hi, 100));
  }
  return `polygon(${pts.join(", ")})`;
}

/** «Жалюзи» (замер K80, фигура и текст, 4 с): [доля времени, раскрытие полос, непрозрачность]. Начало — пауза без изображения, затем полосы быстро раскрываются и проявляются. */
/** «Кручение» (K80, фигура, 4 с): [доля, угол вокруг вертикали, непрозрачность]. */
const SPIN_PACE: [number, number, number][] = [
  [0, -360, 0], [0.05, -326, 0.09], [0.11, -270, 0.26], [0.175, -180, 0.52], [0.25, -90, 0.76], [0.325, 0, 0.92], [0.4, 24, 0.99], [0.44, 27, 1], [0.5, 16, 1], [0.55, 0, 1], [1, 0, 1],
];

const BLINDS_PACE: [number, number, number][] = [
  [0, 0, 0], [0.25, 0, 0], [0.275, 0.17, 0.25], [0.3, 0.26, 0.29], [0.35, 0.52, 0.45], [0.4, 0.79, 0.59], [0.45, 0.91, 0.72], [0.5, 0.91, 0.87], [0.6, 0.91, 1], [0.74, 0.91, 1],
];
/** Конец «Жалюзи» (кадры K80 каждые 0,05 с): щели между полосами смыкаются по одной справа налево с 0,74 до 0,82 пути; до того щели — около 9 % полосы. */
const BLINDS_SEAM_FROM = 0.74;
const BLINDS_SEAM_TO = 0.82;
function blindsFrames(vertical: boolean): Keyframe[] {
  const frames: Keyframe[] = BLINDS_PACE.map(([offset, open, opacity]) => ({ offset, opacity, clipPath: blindsClip(vertical, open) }));
  const seam = BLINDS_PACE[BLINDS_PACE.length - 1][1];
  for (let k = 1; k <= BLIND_STRIPS; k++) {
    const offset = BLINDS_SEAM_FROM + ((BLINDS_SEAM_TO - BLINDS_SEAM_FROM) * k) / BLIND_STRIPS;
    const open = Array.from({ length: BLIND_STRIPS }, (_, i) => (i >= BLIND_STRIPS - k ? 1 : seam));
    frames.push({ offset: Math.round(offset * 1000) / 1000, opacity: 1, clipPath: blindsClip(vertical, open) });
  }
  frames.push({ offset: 1, opacity: 1, clipPath: blindsClip(vertical, 1) });
  return frames;
}

/** Кадры одной буквы, если они у эффекта не такие, как у объекта целиком. */
/**
 * Буква «Кручения и масштабирования» (замер K80 по пикселям, первый кусок):
 * [доля пути буквы, поворот против хода, масштаб, непрозрачность, размытие в точках буквы].
 * Буквы куска крутятся вокруг точки между серединой строки и куском (70 % пути к куску), около 45°.
 * Проявляется серой и размытой в 16 раз крупнее, к пятой части пути — в 6 раз, к трети — втрое, дальше медленно садится.
 */
const SPIN_SCALE_LETTER: [number, number, number, number, number][] = [
  [0, 45, 18, 0, 2], [0.03, 42, 15, 0.2, 1.7], [0.08, 40, 10.5, 0.5, 1.2], [0.13, 35, 8, 0.82, 0.8], [0.18, 25, 6.2, 1, 0.3],
  [0.23, 18, 4.6, 1, 0], [0.28, 14, 4, 1, 0], [0.33, 13, 3.3, 1, 0], [0.385, 12, 2.7, 1, 0], [0.49, 7, 2, 1, 0],
  [0.59, 4, 1.6, 1, 0], [0.74, 3, 1.33, 1, 0], [0.9, 1.5, 1.15, 1, 0], [1, 0, 1, 1, 0],
];

/**
 * Свои кадры буквы, если они не такие, как у объекта целиком. `grow` — доля роста над обычным размером:
 * поздние куски «Кручения и масштабирования» у Keynote мельче на том же шаге пути.
 */
export function letterFrames(effect: BuildEffect, phase: BuildPhase, grow = 1): Keyframe[] | undefined {
  if (effect.type !== "spinAndScale") return undefined;
  const r = effect.clockwise ? -1 : 1;
  const frames: Keyframe[] = SPIN_SCALE_LETTER.map(([offset, a, s, opacity, blur]) => ({
    offset,
    opacity,
    transform: `rotate(${a === 0 ? 0 : r * a}deg) scale(${Math.round((1 + (s - 1) * grow) * 1000) / 1000})`,
    filter: `blur(${blur}px)`,
  }));
  return phase === "in" ? frames : reversed(frames);
}

/** На сколько мс раньше эффект идёт на тексте, чем на фигуре: «Жалюзи» у Keynote на тексте на 4 % длительности впереди (кривые проявления K80; два прогона дали 0 и 8 %, у нашей записи задержка нажатия плавает на ~0,15 с). */
export function textLeadMs(effect: BuildEffect, durationMs: number): number {
  return effect.type === "blinds" ? Math.round(durationMs * 0.04) : 0;
}

/** `box` — размер самого объекта: по нему «Куб» ставит грань на глубину половины объекта. */
/** Объёмный слой «Куба» и «Зеркально»: перевод единиц слайда в точки экрана и перспектива в точках. */
export interface DepthView {
  scale: number;
  perspective: number;
}

/** Эффекты, которым нужна честная перспектива: их объект на время эффекта переносится в HTML-слой. */
export const DEPTH_EFFECTS: readonly BuildEffect["type"][] = ["mirror", "cube", "spin"];

const depthLens = (view?: DepthView) => (view ? `perspective(${Math.round(view.perspective)}px) ` : "");

/** Перспектива объёмного слоя в долях ширины показа (видео K80 и сверка R: трапеция у края грани 2–3 точки). */
export const DEPTH_PERSPECTIVE = 2;

/**
 * «Масштаб» (появление): размер по доле времени — замер фильма Keynote 14.5 (круг 500 px, 1 с, 30 к/с):
 * растёт от нуля почти равномерно, перелетает до 1,08 к 0,63, проседает до 0,95 к 0,83 и встаёт к концу.
 */
export const SCALE_IN_PTS: [number, number][] = [
  [0, 0], [0.033, 0.072], [0.067, 0.142], [0.1, 0.212], [0.133, 0.28], [0.167, 0.35], [0.2, 0.416], [0.233, 0.486], [0.267, 0.552], [0.3, 0.616],
  [0.333, 0.68], [0.367, 0.744], [0.4, 0.806], [0.433, 0.864], [0.467, 0.92], [0.5, 0.968], [0.533, 1.016], [0.567, 1.054], [0.6, 1.078], [0.633, 1.08],
  [0.667, 1.07], [0.7, 1.04], [0.733, 1.008], [0.767, 0.976], [0.8, 0.958], [0.833, 0.952], [0.867, 0.966], [0.9, 0.976], [0.933, 0.992], [0.967, 1], [1, 1],
];
/** Доля времени, к которой «Масштаб» становится непрозрачным (тот же замер: прозрачность растёт равномерно). */
export const SCALE_IN_OPAQUE_AT = 0.55;
/** Плавность показа для кадров, которые играются без своей плавности (как `EASE` сцены). */
const EASE_CSS = "cubic-bezier(0.25, 0.1, 0.25, 1)";

export function buildFrames(effect: BuildEffect, phase: BuildPhase, slide: Size, box?: Size, depthView?: DepthView): Keyframe[] {
  let frames: Keyframe[];
  switch (effect.type) {
    case "appear":
    case "dissolve":
      frames = [{ opacity: 0 }, { opacity: 1 }];
      break;
    case "scale":
      // Появление — с перелётом, как в фильме Keynote 14.5; уход — прежнее сжатие с плавностью в самих кадрах.
      if (phase === "in") return SCALE_IN_PTS.map(([offset, s]) => ({ opacity: round3(Math.min(1, offset / SCALE_IN_OPAQUE_AT)), transform: `scale(${s})`, offset }));
      return [
        { opacity: 1, transform: "scale(1)", offset: 0, easing: EASE_CSS },
        { opacity: 0, transform: "scale(0.2)", offset: 1 },
      ];
    case "moveIn": {
      // Въезжает из-за края слайда, двигаясь в сторону direction; уезжает туда же.
      const [x, y] = vector(effect.direction);
      const dx = x * slide.width;
      const dy = y * slide.height;
      if (phase !== "in") return [px(0, 0), px(dx, dy)];
      if (!effect.bounce) return [px(-dx, -dy), px(0, 0)];
      // «Отскок»: проскакивает место по ходу движения на долю пути и затухающе возвращается.
      return MOVE_IN_BOUNCE.map(([offset, left]) => ({ ...px(Math.round(-dx * left), Math.round(-dy * left)), offset }));
    }
    case "wipe": {
      const start: Record<Direction, string> = {
        left: "inset(0% 0% 0% 100%)",
        right: "inset(0% 100% 0% 0%)",
        up: "inset(100% 0% 0% 0%)",
        down: "inset(0% 0% 100% 0%)",
      };
      frames = [{ clipPath: start[effect.direction] }, { clipPath: "inset(0% 0% 0% 0%)" }];
      break;
    }
    case "expand":
      frames = [
        { opacity: 0, transform: "scale(0)", offset: 0 },
        { opacity: 1, transform: "scale(1.12)", offset: 0.7 },
        { opacity: 1, transform: "scale(1)", offset: 1 },
      ];
      break;
    case "drop": {
      const bounce = Math.round(slide.height * 0.04);
      frames = [
        { ...px(0, -slide.height), offset: 0 },
        { ...px(0, 0), offset: 0.6 },
        { ...px(0, -bounce), offset: 0.8 },
        { ...px(0, 0), offset: 1 },
      ];
      break;
    }
    case "twirl":
      frames = [
        { opacity: 0, transform: "rotate(-360deg) scale(0)" },
        { opacity: 1, transform: "rotate(0deg) scale(1)" },
      ];
      break;
    case "fadeAndScale":
      frames = [
        { opacity: 0, transform: "scale(1.5)" },
        { opacity: 1, transform: "scale(1)" },
      ];
      break;
    case "iris":
      frames = [{ clipPath: "circle(0% at 50% 50%)" }, { clipPath: "circle(71% at 50% 50%)" }];
      break;
    case "pivot":
      frames = [
        { opacity: 0, transformOrigin: "0% 100%", transform: "rotate(-90deg)" },
        { opacity: 1, transformOrigin: "0% 100%", transform: "rotate(0deg)" },
      ];
      break;
    case "blur":
      frames = [
        { opacity: 0, filter: "blur(24px)" },
        { opacity: 1, filter: "blur(0px)" },
      ];
      break;
    case "bounceIn": {
      const h = slide.height;
      frames = [
        { opacity: 0, ...px(0, Math.round(h * 0.25)), offset: 0 },
        { opacity: 1, ...px(0, -Math.round(h * 0.04)), offset: 0.55 },
        { opacity: 1, ...px(0, Math.round(h * 0.015)), offset: 0.78 },
        { opacity: 1, ...px(0, 0), offset: 1 },
      ];
      break;
    }
    case "fadeAndMove":
    case "skid":
    case "driftAndScale": {
      // Уходят дальше в ту же сторону: исчезновение — появление с другой стороны задом наперёд.
      const d = effect.direction;
      return phase === "in" ? travelIn(effect.type, d, slide) : reversed(travelIn(effect.type, OPPOSITE[d], slide));
    }
    case "flyIn": {
      const d = effect.direction;
      return phase === "in" ? flyInFrames(d, slide) : reversed(flyInFrames(OPPOSITE[d], slide));
    }
    case "orbital":
      // Не текст — объект кружит вокруг своего центра.
      return phase === "in" ? orbitalUnitFrames({ x: 0, y: 0 }, 0) : reversed(orbitalUnitFrames({ x: 0, y: 0 }, 0));
    case "drift":
      // Проплывает насквозь и в исчезновении: объект уже на месте, дальше — тот же путь.
      return driftFrames(effect.direction, slide);
    case "swoosh": {
      const d = effect.direction;
      return phase === "in" ? swooshFrames(d, slide) : reversed(swooshFrames(OPPOSITE[d], slide));
    }
    case "scaleBig":
      // Замер Keynote (4 с): к трети пути вдвое крупнее и наполовину прозрачен, к 60 % — на месте.
      frames = [
        { opacity: 0, transform: "scale(5)", offset: 0 },
        { opacity: 0.2, transform: "scale(3.2)", offset: 0.15 },
        { opacity: 0.45, transform: "scale(2)", offset: 0.33 },
        { opacity: 0.85, transform: "scale(1.2)", offset: 0.5 },
        { opacity: 1, transform: "scale(1)", offset: 0.6 },
        { opacity: 1, transform: "scale(1)", offset: 1 },
      ];
      break;
    case "blinds": {
      const vertical = effect.direction === "left" || effect.direction === "right";
      frames = blindsFrames(vertical);
      break;
    }
    case "mirror":
    case "cube": {
      const { axis, sign } = turn(effect.direction);
      const table = effect.type === "mirror" ? (effect.bounce ? MIRROR_BOUNCE : MIRROR_CALM) : effect.bounce ? CUBE_BOUNCE : CUBE_CALM;
      // Грань куба — на половине объекта от его центра; без размера объекта — доля слайда.
      const side = box ? (axis === "Y" ? box.width : box.height) : 0;
      const half = side > 0 ? side / 2 : slide.width / 6;
      const depth = effect.type === "cube" ? Math.round(half * (depthView?.scale ?? 1)) : 0;
      // В объёмном HTML-слое — перспектива как у Keynote. На узлах SVG её нет: WebKit сплющивает 3D в плоскость,
      // и перспектива превращается в косой сдвиг; там сплющенный поворот — честное сужение грани.
      const lens = depthLens(depthView);
      const turnTo = (a: number) => lens + (depth ? `translateZ(${-depth}px) ${deg(axis, a)} translateZ(${depth}px)` : deg(axis, a));
      frames = table.map(([offset, a, opacity]) => ({ offset, opacity, transform: turnTo(a === 0 ? 0 : a * sign) }));
      break;
    }
    case "spinAndScale": {
      // Замер K80: буквы влетают крупными, крутясь, и к концу своей доли встают на место.
      const r = effect.clockwise ? -1 : 1;
      frames = [
        { opacity: 0, transform: `rotate(${r * 360}deg) scale(8)`, offset: 0 },
        { opacity: 0.6, transform: `rotate(${r * 160}deg) scale(3.5)`, offset: 0.3 },
        { opacity: 1, transform: `rotate(${r * 40}deg) scale(1.5)`, offset: 0.7 },
        { opacity: 1, transform: "rotate(0deg) scale(1)", offset: 1 },
      ];
      break;
    }
    case "spin":
      // Замер K80 на фигуре: оборот к трети длительности, заброс и на месте к середине. Перспектива — только в объёмном слое (см. «Куб»).
      frames = SPIN_PACE.map(([offset, a, opacity]) => ({ offset, opacity, transform: `${depthLens(depthView)}rotateY(${a}deg)` }));
      break;
    case "compress":
      frames = [
        { opacity: 0, transform: "scale(1, 0)", offset: 0 },
        { opacity: 1, transform: "scale(1, 1.08)", offset: 0.7 },
        { opacity: 1, transform: "scale(1, 1)", offset: 1 },
      ];
      break;
    case "squish":
      frames = [
        { opacity: 0, transform: "scale(1.6, 0.2)", offset: 0 },
        { opacity: 1, transform: "scale(0.85, 1.15)", offset: 0.5 },
        { opacity: 1, transform: "scale(1.06, 0.94)", offset: 0.75 },
        { opacity: 1, transform: "scale(1, 1)", offset: 1 },
      ];
      break;
    case "flash":
      frames = [
        { opacity: 0, filter: "brightness(3)", offset: 0 },
        { opacity: 1, filter: "brightness(3)", offset: 0.15 },
        { opacity: 0, filter: "brightness(2)", offset: 0.3 },
        { opacity: 1, filter: "brightness(2)", offset: 0.45 },
        { opacity: 0, filter: "brightness(1.5)", offset: 0.6 },
        { opacity: 1, filter: "brightness(1)", offset: 1 },
      ];
      break;
    // Текстовые эффекты — кадры одной буквы; искры и курсор рисует сцена (textSparks).
    case "keyboard":
      // Буква встаёт сразу чёрной, без бледного начала (замер R).
      frames = [
        { opacity: 0, offset: 0 },
        { opacity: 1, offset: 0.001 },
        { opacity: 1, offset: 1 },
      ];
      break;
    case "shimmer":
      frames = [{ opacity: 0 }, { opacity: 1 }];
      break;
    // «Сверкание»: буква сразу чёрная, без серого; крошку у кромки рисует маска (textSparks).
    case "sparkle":
      frames = [
        { opacity: 0, offset: 0 },
        { opacity: 1, offset: 0.001 },
        { opacity: 1, offset: 1 },
      ];
      break;
    default:
      // Действия (перемещение, поворот и др.) идут по кадрам — см. actionMotion.
      return [];
  }
  return phase === "in" ? frames : reversed(frames);
}

const OPPOSITE: Record<Direction, Direction> = { left: "right", right: "left", up: "down", down: "up" };

/** Появление со сдвигом в сторону `d`: «Выцветание и перемещение», «Занос», «Дрейф и масштабирование». */
function travelIn(kind: "fadeAndMove" | "skid" | "driftAndScale", d: Direction, slide: Size): Keyframe[] {
  const [x, y] = vector(d);
  const at = (share: number) => px(-x * Math.round(slide.width * share), -y * Math.round(slide.height * share));
  switch (kind) {
    case "fadeAndMove":
      return [{ opacity: 0, ...at(0.1) }, { opacity: 1, ...at(0) }];
    case "driftAndScale":
      return [
        { opacity: 0, transform: `${at(0.15).transform} scale(0.4)` },
        { opacity: 1, transform: `${at(0).transform} scale(1)` },
      ];
    case "skid": {
      // Наклон по ходу движения: при въезде вправо верх отстаёт.
      const skew = (a: number) => (x !== 0 ? `skewX(${a * x}deg)` : `skewY(${a * y}deg)`);
      const over = px(x * Math.round(slide.width * 0.03), y * Math.round(slide.height * 0.03)).transform;
      return [
        { transform: `${at(1).transform} ${skew(-20)}`, offset: 0 },
        { transform: `${over} ${skew(12)}`, offset: 0.7 },
        { transform: `${at(0).transform} ${skew(0)}`, offset: 1 },
      ];
    }
  }
}

/** Эффекты, чей темп уже заложен в кадрах: сцена играет их без своей плавности. */
export const PACED_EFFECTS: readonly BuildEffect["type"][] = ["scale", "flyIn", "scaleBig", "swoosh", "drift", "orbital", "mirror", "cube", "blinds", "spin"];

/** Глубина, с которой начинает «Прилет»: в начале он в 1 + FLY_DEPTH раз меньше. */
const FLY_DEPTH = 19;
/** Доли пути «Прилета»: гуще к концу, где он быстро растёт. */
const FLY_STEPS = [0, 0.3, 0.55, 0.72, 0.84, 0.92, 0.97, 1];

/**
 * «Прилет» в сторону `d`: подлетает из глубины ровным ходом, поэтому кажется, что
 * издалека он ползёт крошечным и бледным, а у места быстро растёт (замер Keynote).
 */
function flyInFrames(d: Direction, slide: Size): Keyframe[] {
  const [x, y] = vector(d);
  const reach = 0.45 * (x !== 0 ? slide.width : slide.height);
  return FLY_STEPS.map((p) => {
    const s = 1 / (1 + FLY_DEPTH * (1 - p));
    const away = reach * (1 - s);
    const at = px(-x * Math.round(away), -y * Math.round(away)).transform;
    return { opacity: Math.round((0.3 + 0.7 * s) * 1000) / 1000, transform: `${at} scale(${Math.round(s * 1000) / 1000})`, offset: p };
  });
}

/**
 * «Со свистом» (замер Keynote, 8 с): доля длительности, сдвиг вдоль направления в долях
 * ширины слайда, поворот, масштаб, непрозрачность. Вылетает из точки чуть позади места,
 * дугой уходит дальше места, разворачиваясь и вырастая, и садится к 86 %.
 */
const SWOOSH: [number, number, number, number, number][] = [
  [0, -0.03, 95, 0.01, 0],
  [0.13, -0.02, 90, 0.02, 0.2],
  [0.22, 0.027, 78, 0.07, 0.4],
  [0.32, 0.048, 63, 0.14, 0.6],
  [0.41, 0.057, 46, 0.25, 0.8],
  [0.51, 0.053, 30, 0.4, 1],
  [0.6, 0.04, 17, 0.59, 1],
  [0.69, 0.024, 8, 0.78, 1],
  [0.79, 0.009, 2, 0.92, 1],
  [0.86, 0, 0, 1, 1],
  [1, 0, 0, 1, 1],
];

function swooshFrames(d: Direction, slide: Size): Keyframe[] {
  const [x, y] = vector(d);
  const sign = x + y;
  return SWOOSH.map(([offset, shift, angle, scale, opacity]) => {
    const at = px(x * Math.round(slide.width * shift), y * Math.round(slide.height * shift)).transform;
    return { opacity, transform: `${at} rotate(${angle === 0 ? 0 : sign * angle}deg) scale(${scale})`, offset };
  });
}

/**
 * «Дрейф» (замер Keynote на 2, 4, 7 и 12 с: темп пропорционален длительности): доля
 * длительности, сдвиг вдоль направления в долях ширины (высоты) слайда, непрозрачность.
 * Выплывает из-за края, замедляясь, почти стоит на месте и уплывает дальше, тая; к 84 %
 * его уже нет.
 */
const DRIFT: [number, number, number][] = [
  [0, -0.62, 0],
  [0.11, -0.45, 0.5],
  [0.175, -0.35, 0.85],
  [0.24, -0.175, 1],
  [0.305, -0.056, 1],
  [0.365, -0.005, 1],
  [0.435, 0, 1],
  [0.495, 0.004, 1],
  [0.56, 0.009, 1],
  [0.625, 0.048, 1],
  [0.685, 0.157, 1],
  [0.755, 0.32, 0.8],
  [0.79, 0.47, 0.4],
  [0.84, 0.6, 0],
  [1, 0.6, 0],
];

function driftFrames(d: Direction, slide: Size): Keyframe[] {
  const [x, y] = vector(d);
  return DRIFT.map(([offset, shift, opacity]) => ({ opacity, ...px(x * Math.round(slide.width * shift), y * Math.round(slide.height * shift)), offset }));
}

/**
 * «По кругу» (замер Keynote k69, «Печатная машинка», 8 с, «Все сразу»): каждая буква жёстко
 * повёрнута вокруг центра текста `c` на свой угол и вместе с ним раскручивается на место.
 * Угол первой буквы −1000°, у каждой следующей на 370° больше, после +1100° срывается на 2200°
 * назад — соседние буквы разлетаются, слово выглядит облаком. Угол спадает как (1 − p/0,83)^1,35:
 * к 75 % слово собирается дугами, к 83 % буквы на местах. Проявляются за 80 % длительности.
 * Кадры через 1 %. `c` — в координатах буквы при `transform-origin: 0 0` и `transform-box: view-box`:
 * «центр рамки» у `<use>` WebKit считает без его x/y, поэтому точку поворота задаём сами.
 */
const ORBIT_FIRST_DEG = -1000;
const ORBIT_STEP_DEG = 370;
const ORBIT_SPAN_DEG = 2200;
const ORBIT_SETTLE = 0.83;
const ORBIT_EASE_POWER = 1.35;
const ORBIT_FRAMES = 100;
/** На длинном тексте кадры реже (через 5 %): иначе сотни тысяч ключей. */
const ORBIT_SPARSE_FRAMES = 20;
const ORBIT_SPARSE_FROM = 500;

/** Начальный угол буквы с номером `index` (пробелы не считаются). */
export function orbitStartDeg(index: number): number {
  return ORBIT_FIRST_DEG + ((index * ORBIT_STEP_DEG) % ORBIT_SPAN_DEG);
}

export function orbitalUnitFrames(c: { x: number; y: number }, index: number, count = ORBIT_FRAMES): Keyframe[] {
  const start = orbitStartDeg(index);
  const r = (n: number) => (Math.round(n * 10) / 10 || 0);
  return Array.from({ length: count + 1 }, (_, i) => {
    const p = Math.round((i / count) * 1000) / 1000;
    const deg = r(start * Math.pow(1 - Math.min(p / ORBIT_SETTLE, 1), ORBIT_EASE_POWER));
    return { opacity: Math.round(Math.min(1, p / 0.8) * 1000) / 1000, transform: `translate(${r(c.x)}px, ${r(c.y)}px) rotate(${deg}deg) translate(${r(-c.x)}px, ${r(-c.y)}px)`, offset: p };
  });
}

/** Линейное преобразование точки (как `DOMMatrix`). */
export interface PointMap {
  a: number;
  b: number;
  c: number;
  d: number;
  e: number;
  f: number;
}

/**
 * Кадры «По кругу» для каждой буквы: `boxes` — рамки букв в координатах обёртки, `toUnit[i]` —
 * перевод из координат обёртки в координаты i-й буквы. Исчезновение — задом наперёд.
 */
export function orbitalLetterFrames(boxes: { x: number; y: number; w: number; h: number }[], toUnit: (PointMap | undefined)[], phase: BuildPhase): Keyframe[][] {
  const x0 = Math.min(...boxes.map((b) => b.x));
  const y0 = Math.min(...boxes.map((b) => b.y));
  const cx = (x0 + Math.max(...boxes.map((b) => b.x + b.w))) / 2;
  const cy = (y0 + Math.max(...boxes.map((b) => b.y + b.h))) / 2;
  const count = boxes.length > ORBIT_SPARSE_FROM ? ORBIT_SPARSE_FRAMES : ORBIT_FRAMES;
  return boxes.map((_, i) => {
    const m = toUnit[i] ?? { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
    const frames = orbitalUnitFrames({ x: m.a * cx + m.c * cy + m.e, y: m.b * cx + m.d * cy + m.f }, i, count);
    return phase === "in" ? frames : reversed(frames);
  });
}

/** Исчезновение — появление задом наперёд; доли промежуточных кадров зеркалятся. */
function reversed(frames: Keyframe[]): Keyframe[] {
  return [...frames].reverse().map((k) => (k.offset === undefined || k.offset === null ? k : { ...k, offset: Math.round((1 - k.offset) * 1000) / 1000 }));
}
