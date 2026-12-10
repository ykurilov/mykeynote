// Переходы на плоскости экрана, которые кусками страницы (CSS) не нарисовать: мягкий круг, волны, тысячи крошек,
// скрученная трубкой страница. Сетки — сразу в координатах экрана, без камеры.

import type { Direction } from "../bindings/Direction";
import type { Size } from "../bindings/Size";
import { PAGE_FLIP, pageFlipPace } from "./effects";
import { SCENE_VERTEX, type SceneMesh } from "./sceneGl";

/** Плавная S-кривая — как `ease_in_out` фильма. */
const ease = (t: number) => {
  const x = Math.min(1, Math.max(0, t));
  return x * x * (3 - 2 * x);
};
const clamp01 = (x: number) => Math.min(1, Math.max(0, x));

/**
 * Сетка `cols × rows` во весь экран: `look(x, y)` по точке экрана в пикселях даёт
 * её место на экране, глубину к зрителю (пиксели), точку картинки, затемнение и непрозрачность.
 */
function flatMesh(stage: Size, cols: number, rows: number, look: (x: number, y: number) => [number, number, number, number, number, number, number]): Float32Array {
  const { width: w, height: h } = stage;
  const out = new Float32Array((cols + 1) * (rows + 1) * SCENE_VERTEX);
  for (let r = 0; r <= rows; r++) {
    for (let c = 0; c <= cols; c++) {
      const [x, y, lift, u, v, shade, alpha] = look((c / cols) * w, (r / rows) * h);
      out.set([x / (w / 2) - 1, 1 - y / (h / 2), -lift / w, 1, u, v, shade, alpha], (r * (cols + 1) + c) * SCENE_VERTEX);
    }
  }
  return out;
}

/** Слайд во весь экран, уменьшенный в `scale` раз к середине. */
function screen(source: SceneMesh["source"], stage: Size, scale = 1): SceneMesh {
  const { width: w, height: h } = stage;
  const vertices = flatMesh(stage, 1, 1, (x, y) => [w / 2 + (x - w / 2) * scale, h / 2 + (y - h / 2) * scale, 0, x / w, y / h, 0, 1]);
  return { source, cols: 1, rows: 1, vertices };
}

/**
 * «Диафрагма» (G1 по Keynote 14.5): круг из середины с мягким краем в 8 % ширины слайда.
 * «Наружу» — новый слайд раскрывается кругом поверх старого, «Внутрь» — старый сжимается кругом поверх нового.
 */
export function irisScene(inward: boolean, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const p = ease(t);
  const feather = Math.max(4, 0.08 * w), reach = Math.hypot(w / 2, h / 2);
  const radius = -feather + (inward ? 1 - p : p) * (reach + 2 * feather);
  const [inside, outside]: SceneMesh["source"][] = inward ? ["outgoing", "incoming"] : ["incoming", "outgoing"];
  const cols = 64, rows = 36;
  const vertices = flatMesh(stage, cols, rows, (x, y) => [x, y, 0, x / w, y / h, 0, ease((radius + feather - Math.hypot(x - w / 2, y - h / 2)) / (2 * feather))]);
  return [screen(outside, stage), { source: inside, blend: true, cols, rows, vertices }];
}

/** Глубина колец «Капли» по пути (1 — чёрный): густо-чёрные в начале, к 85 % почти гаснут (K101, вертикаль через центр). */
const DROPLET_DEPTH: [number, number][] = [[0, 0], [0.05, 0.6], [0.1, 0.9], [0.175, 0.85], [0.25, 0.7], [0.32, 0.4], [0.4, 0.3], [0.55, 0.27], [0.7, 0.16], [0.85, 0.08], [1, 0]];
/** Тень первого кольца со всех сторон (не только сверху): у Keynote до 15 % кольцо тёмное и слева, и справа, к 20 % — уже нет. */
export const DROPLET_ROUND: [number, number][] = [[0, 0], [0.05, 0.5], [0.1, 0.7], [0.15, 0.25], [0.2, 0], [1, 0]];
/** Шаг между кольцами в долях полудиагонали: в начале кольца теснее (K101: второе кольцо на 0,05 к 20 %, на 0,17 к 40 %). */
const DROPLET_STEP: [number, number][] = [[0, 0.14], [0.15, 0.15], [0.25, 0.167], [0.4, 0.2], [0.55, 0.218], [1, 0.218]];
/**
 * Хвост за первым кольцом в шагах волны. С 15 до 40 % — четверть шага: только тёмная сторона фронта сверху, снизу за
 * фронтом пусто (K101: рябь вниз на 20/30 % кончается у 157/214 px из 1440; с хвостом 0,45 снизу был бледный круг до 247/313).
 */
export const DROPLET_TAIL: [number, number][] = [[0, 0.45], [0.1, 0.45], [0.15, 0.25], [0.4, 0.25], [0.5, 1.25], [1, 1.25]];
/** Чернота второго кольца со всех сторон: с 10 по 30 % у середины тёмное пятно, к 40 % оно — обычное кольцо (K101: снизу 0,77 на 25 %). */
const DROPLET_CORE: [number, number][] = [[0, 0], [0.05, 0.4], [0.1, 0.8], [0.25, 0.8], [0.3, 0.55], [0.36, 0.15], [0.4, 0], [1, 0]];
/** Склон волны темнеет как корень из наклона к свету: тёмные кольца широкие, с резким краем (K101 на 10–50 %: полоса ≈70 из 1440, а не ≈50). */
export const DROPLET_SLOPE_POWER = 0.5;
/** Сила склона над серединой: до 35 % верхние кольца светлее нижних (K101: сверху ≈80–135 из 255, снизу ≈45–90), к 45 % — как нижние. */
export const DROPLET_UP: [number, number][] = [[0, 0.6], [0.35, 0.6], [0.45, 1], [1, 1]];
/** На сколько шагов волны удлиняется хвост за первым кольцом с 40 до 55 % пути. */
const DROPLET_TAIL_GROW = 0.4;
/** С какой доли пути хвост дорастает ещё на `DROPLET_TAIL_GROW` шага (K101: до 45 % за первым кольцом ряби нет). */
export const DROPLET_TAIL_GROW_FROM = 0.45;
/**
 * Линза в середине: картинка внутри первого кольца уменьшена в `1 + L` раз одинаково по всему кругу (K101 на 5–8 %:
 * плитка 80 px из 1440 видна как ≈20, вокруг светло), к фронту — от 55 до 85 % его радиуса — сжатие сходит на нет.
 */
export const DROPLET_LENS: [number, number][] = [[0, 0], [0.035, 3], [0.08, 3], [0.1, 1], [0.15, 0.15], [0.2, 0], [1, 0]];
/**
 * Степень склона снаружи фронта: до 50 % — 1,5 (слабая рябь за первым кольцом не тянется дальше, чем у K101: край на 20 % —
 * 155 из 1440), к 55 % — 0,75 (внешнее кольцо около трети ведущего, как у K101).
 */
export const DROPLET_OUTER_SLOPE_POWER: [number, number][] = [[0, 1.5], [0.5, 1.5], [0.55, 0.75], [1, 0.75]];
/** Радиус первого сильного кольца в долях полудиагонали (K101, лучи из центра влево-вверх и влево-вниз). */
/**
 * Шахматка K (замер J, Keynote 14.5): старый слайд преломляется волной — выборка сдвигается по радиусу на
 * −A·cos(фаза), A — доля полудиагонали; в начале слабее, чтобы плитка не рвалась на лепестки; к 35 % волна ровная, к концу гаснет.
 */
export const DROPLET_AMP: [number, number][] = [[0, 0], [0.04, 0.03], [0.1, 0.035], [0.15, 0.07], [0.25, 0.07], [0.35, 0.039], [0.7, 0.039], [1, 0]];
/**
 * Преломление по горизонтали сильнее, чем по вертикали, как 16:9 (K101: на 15–20 % белые окна в шаре слева и справа,
 * на 30 % две скобки по бокам плитки). Множители сдвига волны по x и y; линза — одинаково.
 */
export const DROPLET_SHIFT_X = 1.2;
export const DROPLET_SHIFT_Y = 0.675;
/** Белый блик на склоне от света (шахматка K): сверху почти белый на 15 %, к 40 % слабый. */
export const DROPLET_GLINT: [number, number][] = [[0, 0], [0.07, 0.6], [0.15, 0.95], [0.27, 0.45], [0.4, 0.14], [0.75, 0.11], [1, 0]];
/** Доля блика ниже центра от верхнего (шахматка K: до 30 % снизу блики слабее). */
export const DROPLET_GLINT_DOWN: [number, number][] = [[0, 1], [0.1, 0.55], [0.3, 0.6], [0.4, 1], [1, 1]];
/** У самой середины преломление сходит на нет в круге 0,1 полудиагонали (K: 24 px из 1440 — почти без сдвига). */
export const DROPLET_SHIFT_CORE = 0.1;
/** Преломление гаснет на хвост ряби плюс 0,25 шага за фронтом. */
export const DROPLET_SHIFT_BEYOND = 0.25;
const DROPLET_LEAD: [number, number][] = [[0, 0.05], [0.1, 0.153], [0.175, 0.196], [0.25, 0.255], [0.4, 0.36], [0.55, 0.447], [0.7, 0.524], [0.85, 0.611], [1, 0.69]];

/**
 * Узлы сетки по отрезку `size`: `steps` шагов, из них `inner` ровно на середину ±`half`, остальные поровну по краям.
 * `half` = 0 — ровная сетка.
 */
function dropletMeshLine(size: number, half: number, steps: number, inner: number): number[] {
  const mid = size / 2, edge = Math.min(half, mid), outer = (steps - inner) / 2;
  if (edge <= 0 || outer <= 0) return Array.from({ length: steps + 1 }, (_, i) => (i / steps) * size);
  return Array.from({ length: steps + 1 }, (_, i) => {
    if (i <= outer) return (i / outer) * (mid - edge);
    if (i >= steps - outer) return size - ((steps - i) / outer) * (mid - edge);
    return mid - edge + ((i - outer) / inner) * 2 * edge;
  });
}

/**
 * «Капля» (покадровый замер K101 и шахматка K): новый слайд не преломляется и проступает с долей t (над серединой на
 * 4–12 % вчетверо слабее, `dropletNewShare`). Волны — сдвиг и блик — только на старом: от середины бежит цепочка колец с шагом 0,14…0,22 полудиагонали (`DROPLET_STEP`); первое
 * сильное кольцо — по `DROPLET_LEAD`, за ним ещё полтора слабеющих витка с растущим шагом.
 * Свет сверху: склон волны к зрителю темнеет, обратный бликует белым (`DROPLET_GLINT`, отдельный белый слой поверх),
 * поэтому каждое кольцо тёмное только с одной стороны — по очереди сверху и снизу. Тень shade·(1−t) ложится на весь кадр,
 * на оба слоя одинаково: под серпом плитки нового не видно (K101), на белом темно, как у K101. Старый слайд преломляется по радиусу на
 * −A·cos(фаза) (`DROPLET_AMP`), у середины преломления нет, в начале середина — уменьшающая линза (`dropletField`).
 */
export function dropletScene(t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const droplet = dropletField(t, stage);
  // Сетка мелкая (6 px на 1920): резкий край колец не размывается сглаживанием между вершинами.
  // Пока есть тонкие кольца, чёрный серп и шар (до 28,5 %, радиус до ≈231 px из 1920), в середине ±260 px шаг ≈2,6–3 px,
  // по краям ≈14 px: иначе резкий край зубчатый, а фильм считает каждый пиксель. Точек не больше 65 536 — номера вершин 16-битные.
  // Три сетки с общими точками экрана: старый слайд (сдвиг и тень), новый (ровно), белые блики.
  const dense = t > 0 && t < Math.max(DROPLET_CRESCENT_MIX[DROPLET_CRESCENT_MIX.length - 2][0], DROPLET_BALL_MIX[DROPLET_BALL_MIX.length - 2][0]);
  // Кольца и серп растут по полудиагонали кадра — по ней же и густая середина (на 4:3 она меньше).
  const denseHalf = 260 * (Math.hypot(w, h) / Math.hypot(1920, 1080));
  const xs = dense ? dropletMeshLine(w, denseHalf, 300, 200) : dropletMeshLine(w, 0, 320, 0);
  const ys = dense ? dropletMeshLine(h, denseHalf, 210, 170) : dropletMeshLine(h, 0, 180, 0);
  const cols = xs.length - 1, rows = ys.length - 1;
  const outgoing = new Float32Array((cols + 1) * (rows + 1) * SCENE_VERTEX), incoming = new Float32Array(outgoing.length), glint = new Float32Array(outgoing.length);
  for (let r = 0, k = 0; r <= rows; r++) {
    const y = ys[r];
    for (let c = 0; c <= cols; c++, k += SCENE_VERTEX) {
      const x = xs[c];
      const { u, v, inU, inV, inShare, shade, white } = droplet.at(x, y);
      // Тень на весь кадр: старый и новый слои темнеют одинаково (шахматка K, K101 — под серпом плитки нового не видно).
      const seenShade = shade * (1 - t);
      outgoing[k] = incoming[k] = glint[k] = x / (w / 2) - 1;
      outgoing[k + 1] = incoming[k + 1] = glint[k + 1] = 1 - y / (h / 2);
      outgoing[k + 3] = incoming[k + 3] = glint[k + 3] = 1;
      outgoing[k + 4] = u;
      outgoing[k + 5] = v;
      incoming[k + 4] = inU;
      incoming[k + 5] = inV;
      glint[k + 4] = x / w;
      glint[k + 5] = y / h;
      outgoing[k + 6] = incoming[k + 6] = seenShade;
      outgoing[k + 7] = 1;
      incoming[k + 7] = inShare;
      glint[k + 7] = white;
    }
  }
  return [
    { source: "outgoing", cols, rows, vertices: outgoing },
    { source: "incoming", blend: true, cols, rows, vertices: incoming },
    { source: "color", color: [1, 1, 1], blend: true, cols, rows, vertices: glint },
  ];
}

/** Доля сжатия линзы «Капли» на расстоянии `s` радиусов фронта: 1 до 0,55, плавно к 0 на 0,85. */
/**
 * Точка кадра «Капли» в пикселях: откуда берутся старый (`u`, `v`) и новый (`inU`, `inV`) слайды (доли кадра), доля нового
 * `inShare`, тень и блик. `shade` — тень в долях 1 − t: на кадре тень `shade·(1 − t)` ложится на оба слайда.
 */
export interface DropletPoint { u: number; v: number; inU: number; inV: number; inShare: number; shade: number; white: number }

/**
 * Над серединой на 3–15 % новый слайд слабее t (K101: над плиткой белое, у нас было серое 0,1; шахматка K: цвета
 * нового над центром ×0,3–0,5 при светлом старом, сбоку ×0,6–0,7, снизу ×0,9–1). Доля ослабления по пути — `DROPLET_NEW_DIM_MIX`,
 * по радиусу — целиком до `DROPLET_NEW_DIM_CORE[0]` полудиагонали, к `[1]` нет; по углу — от света
 * (`-dy/dist`) между `DROPLET_NEW_DIM_LIGHT`: сверху целиком, сбоку вполовину, снизу нет.
 */
export const DROPLET_NEW_DIM_MIX: [number, number][] = [[0, 0], [0.025, 0], [0.042, 0.75], [0.117, 0.75], [0.15, 0], [1, 0]];
export const DROPLET_NEW_DIM_CORE: [number, number] = [0.065, 0.08];
export const DROPLET_NEW_DIM_LIGHT: [number, number] = [-0.5, 0.5];
export function dropletNewShare(t: number, rho: number, toLight: number): number {
  const mix = linear(DROPLET_NEW_DIM_MIX)(t);
  if (mix <= 0 || rho >= DROPLET_NEW_DIM_CORE[1]) return t;
  const near = 1 - smoothBetween(DROPLET_NEW_DIM_CORE[0], DROPLET_NEW_DIM_CORE[1], rho);
  return t * (1 - mix * near * smoothBetween(DROPLET_NEW_DIM_LIGHT[0], DROPLET_NEW_DIM_LIGHT[1], toLight));
}

/**
 * Поле «Капли» на долю пути `t`: одна формула для сетки показа и эталон для фильма (`transitions.rs::DropletLut`,
 * точки сверяются по `dropletProbes` в `transition_curves.json`). Старый слайд — волна и линза; тень — на оба слайда; новый не сдвигается
 * (шахматка K: цвет нового у центра на 3–12 % совпадает с несжатым, 0,87, со сжатым вчетверо — 0,0).
 */
export function dropletField(t: number, stage: Size): { at(x: number, y: number): DropletPoint } {
  const { width: w, height: h } = stage;
  const reach = Math.max(1, Math.hypot(w / 2, h / 2));
  // Хвост волн: к 55 % за первым кольцом видно ещё одно — около трети его силы (K101: 192:8 при 123:31, 219:6 при 144:20).
  const lead = linear(DROPLET_LEAD)(t) * reach, step = linear(DROPLET_STEP)(t) * reach;
  const tail = (linear(DROPLET_TAIL)(t) + DROPLET_TAIL_GROW * clamp01((t - DROPLET_TAIL_GROW_FROM) / 0.15)) * step;
  const depth = linear(DROPLET_DEPTH)(t), round = linear(DROPLET_ROUND)(t), core = linear(DROPLET_CORE)(t), innerFade = clamp01((t - 0.3) / 0.25);
  const up = linear(DROPLET_UP)(t), outerPower = linear(DROPLET_OUTER_SLOPE_POWER)(t), lens = linear(DROPLET_LENS)(t);
  const amp = linear(DROPLET_AMP)(t) * reach, glintTop = linear(DROPLET_GLINT)(t), glintDown = linear(DROPLET_GLINT_DOWN)(t);
  const waveEnd = tail + DROPLET_SHIFT_BEYOND * step, coreR = DROPLET_SHIFT_CORE * reach, under = Math.max(1e-3, 1 - t);
  const early = linear(DROPLET_EARLY_MIX)(t), crescentMix = linear(DROPLET_CRESCENT_MIX)(t), crescentOuter = linear(DROPLET_CRESCENT_OUTER)(t);
  const earlyR2 = DROPLET_EARLY_R1.r + DROPLET_EARLY_R1.speed * (t - DROPLET_EARLY_R1.at) + linear(DROPLET_EARLY_GAP)(t);
  const noPull = dropletNoPull(t);
  const ballMix = linear(DROPLET_BALL_MIX)(t), ballClear = Math.max(linear(DROPLET_BALL_R)(t), crescentOuter - DROPLET_CRESCENT_WIDTH) * reach;
  // За этим радиусом ранних колец и серпа нет.
  const haloOn = linear(DROPLET_HALO_DARK)(t) > 0;
  const arcOn = linear(DROPLET_ARC_MIX)(t) > 0, arcFar = linear(DROPLET_ARC_OUT)(t);
  const earlyFar = (Math.max(early > 0 ? earlyR2 + 0.08 : 0, crescentMix > 0 ? crescentOuter : 0, haloOn ? linear(DROPLET_HALO_R)(t) + 5 * linear(DROPLET_HALO_WIDTH)(t) : 0, arcOn ? arcFar : 0) + 0.01) * reach;
  const clampU = (px: number) => Math.min(w - 0.5, Math.max(0.5, px)) / w;
  const clampV = (py: number) => Math.min(h - 0.5, Math.max(0.5, py)) / h;
  return {
    at(x, y) {
      const dx = x - w / 2, dy = y - h / 2, dist = Math.sqrt(dx * dx + dy * dy);
      const out = dist - lead;
      let wave = 0, shade = 0, white = 0;
      if (dist >= 1e-4 && out < waveEnd) {
        // Снаружи первого кольца шаг растёт (на 55 %: ещё кольца через 30 и 69 px из 480 против 60 внутри), волна слабеет.
        const reachOut = out > 0 ? out / (1 + (0.13 * out) / step) : out;
        const phase = (2 * Math.PI * reachOut) / step, cos = Math.cos(phase);
        if (depth > 0 && out < tail) {
          const fade = out > 0 ? 1 - out / tail : 1;
          const env = fade * (1 - (1 - clamp01(dist / (0.12 * reach))) * innerFade);
          const ring = out > -step / 2 ? Math.max(0, cos) ** 2 : 0;
          const second = out <= -step / 2 && out > -1.5 * step ? Math.max(0, cos) : 0;
          const toLight = -dy / dist, facing = toLight >= 0 ? cos : -cos;
          const slope = dropletSlope(cos, toLight, clamp01(out / (0.1 * step)), outerPower);
          const waveShade = env * (depth * (dy < 0 ? up : 1) * slope + round * ring);
          const dark = core * second > 0 ? Math.max(waveShade, core * second) : waveShade;
          shade = Math.min(1, Math.max(0, dark) / under);
          // Блик — только на светлой стороне: тёмное пятно у середины и кольцо (K101) он не высветляет.
          if (facing < 0 && dark <= 0) white = glintTop * (dy < 0 ? 1 : glintDown) * -facing * Math.abs(toLight) * env;
        }
        const wenv = out <= 0 ? 1 : 1 - out / waveEnd;
        const centre = clamp01(dist / coreR), taper = centre * centre * (3 - 2 * centre);
        wave = (-amp * wenv * cos * taper) / dist;
      }
      // Пока есть шар, между ним и серпом чисто (K101 на 15–25 %): тень волн у середины не кладём.
      if (ballMix > 0 && dist < ballClear) {
        const k = ballMix * (1 - smoothBetween(ballClear - 0.01 * reach, ballClear, dist));
        shade *= 1 - k;
        white *= 1 - k;
      }
      if (dist >= 1e-4 && (early > 0 || crescentMix > 0 || haloOn || arcOn) && dist < earlyFar) {
        const rho = dist / reach, down = dy / dist;
        // Ранние кольца до R2 + 0,06, дальше — обычные дальние кольца; стык размыт на 0,02.
        const k = early * (1 - clamp01((rho - earlyR2 - 0.06) / 0.02));
        if (k > 0) {
          shade = shade * (1 - k) + Math.min(1, dropletEarlyShade(t, rho, down) / under) * k;
          white *= 1 - k;
        }
        // Дальше внешнего края серп ровно 0: точки вдали от середины не считаем.
        const c = crescentMix > 0 && rho < crescentOuter ? crescentMix * dropletCrescent(t, rho, down) : 0;
        if (c > 0) {
          shade = Math.max(shade, Math.min(1, c / under));
          white *= 1 - c;
        }
        const halo = haloOn ? dropletHalo(t, rho, down) : 0;
        if (halo > 0) shade = Math.max(shade, Math.min(1, halo / under));
        const arc = arcOn && rho < arcFar ? dropletArc(t, rho, down) : 0;
        if (arc > 0) {
          shade = Math.max(shade, Math.min(1, arc / under));
          white *= 1 - arc;
        }
      }
      const shrink = dist >= 1e-4 && lens > 0 ? lens * dropletLensFade(dist / lead) : 0;
      // Пока линза сильная, старый слайд к середине не тянется: иначе у края линзы проступает копия середины.
      const sx = DROPLET_SHIFT_X * wave + shrink, sy = DROPLET_SHIFT_Y * wave + shrink;
      let u = x + dx * (sx + noPull * Math.max(0, -sx)), v = y + dy * (sy + noPull * Math.max(0, -sy));
      const ball = dropletBall(t, dx, dy, reach);
      if (ball) {
        u += (w / 2 + ball.sx - u) * ball.mix;
        v += (h / 2 + ball.sy - v) * ball.mix;
        shade += (Math.min(1, ball.shade / under) - shade) * ball.mix;
        white += (ball.white - white) * ball.mix;
      }
      return {
        u: clampU(u),
        v: clampV(v),
        inU: x / w,
        inV: y / h,
        inShare: dropletNewShare(t, dist / reach, dist >= 1e-4 ? -dy / dist : 1),
        shade,
        white,
      };
    },
  };
}

/**
 * Ранняя «Капля» (K101 на 3–12 %, лучи из центра через 10–20°): вокруг середины два тонких резких кольца —
 * переднее R1 (бежит ≈1,04 полудиагонали за путь) и R2 за ним на `DROPLET_EARLY_GAP`, к 15 % они сливаются в одно.
 * Свет сверху: между R1 и R2 тёмный верх, белый низ; к низу оба кольца гаснут (на 30° вниз — вполовину, на 60° — нет).
 * Внутри — белый верх и чёрный низ (`dropletCrescent`). Белого блика нет: верх — просто белый слайд.
 */
export const DROPLET_EARLY_R1 = { at: 0.05, r: 0.068, speed: 1.04 };
/** Зазор R2 − R1 в долях полудиагонали (K101 сбоку: 44 px из 1440 до 8 %, 39 на 10 %, 33 на 11,7 %). */
export const DROPLET_EARLY_GAP: [number, number][] = [[0, 0.053], [0.085, 0.053], [0.117, 0.04], [0.15, 0]];
/** Доля ранних колец по пути: целиком до 11 %, к 15 % — обычные кольца. */
export const DROPLET_EARLY_MIX: [number, number][] = [[0, 1], [0.11, 1], [0.15, 0], [1, 0]];
/** Ширина тонкого кольца (11 px из 1440) и светлая нить посередине (3 px, тень 0,6). */
export const DROPLET_EARLY_RING = 0.0135;
export const DROPLET_EARLY_LINE = 0.0035;
/**
 * Чёрный низ под серединой (K101 вниз, 45–90°): до 10 % — пятно от центра, дальше — серп шириной 64 px из 1440,
 * внешний край — `DROPLET_CRESCENT_OUTER` (42 px на 5 %, 71 на 8,3 %, 118 на 15 %, 148 на 20 %). Чёрный целиком,
 * край резкий (8 px); к бокам серп сужается и у горизонта скруглённо сходит на нет.
 */
export const DROPLET_CRESCENT_OUTER: [number, number][] = [[0, 0.03], [0.05, 0.0508], [0.067, 0.069], [0.083, 0.086], [0.1, 0.1005], [0.117, 0.115], [0.133, 0.1295], [0.15, 0.143], [0.167, 0.155], [0.183, 0.167], [0.2, 0.179], [0.25, 0.21], [1, 0.21]];
export const DROPLET_CRESCENT_WIDTH = 0.0775;
/** Доля серпа по пути: целиком до 21 %, к 26 % — обычные кольца. */
export const DROPLET_CRESCENT_MIX: [number, number][] = [[0, 1], [0.21, 1], [0.26, 0], [1, 0]];

const smoothBetween = (a: number, b: number, x: number) => {
  const q = clamp01((x - a) / (b - a));
  return q * q * (3 - 2 * q);
};

/** Тень ранних колец в точке: `rho` — расстояние от центра в полудиагоналях, `down` — dy/dist (1 — вниз). */
export function dropletEarlyShade(t: number, rho: number, down: number): number {
  const r1 = DROPLET_EARLY_R1.r + DROPLET_EARLY_R1.speed * (t - DROPLET_EARLY_R1.at);
  const r2 = r1 + linear(DROPLET_EARLY_GAP)(t);
  const half = DROPLET_EARLY_RING / 2, aa = 0.0012;
  const band = (c: number) => {
    const e = clamp01((half - Math.abs(rho - c)) / aa + 0.5);
    return e * (1 - 0.4 * clamp01((DROPLET_EARLY_LINE / 2 - Math.abs(rho - c)) / aa + 0.5));
  };
  const between = rho > r1 && rho < r2 ? smoothBetween(0.1, 0.4, -down) : 0;
  const rings = Math.max(band(r1), band(r2)) * (1 - smoothBetween(0.2, 0.75, down));
  return Math.min(1, Math.max(between, rings) * smoothBetween(0, 0.02, t));
}

/** Чёрный серп под серединой в точке (`rho`, `down` — как у `dropletEarlyShade`). */
export function dropletCrescent(t: number, rho: number, down: number): number {
  const outer = linear(DROPLET_CRESCENT_OUTER)(t), inner = Math.max(0, outer - DROPLET_CRESCENT_WIDTH);
  // К бокам серп сужается и у горизонта сходит на нет скруглённо, без острых рожков.
  const side = Math.sqrt(clamp01((down + 0.1) / 0.6));
  if (side <= 0) return 0;
  const mid = (outer + inner) / 2, half = ((outer - inner) / 2) * side, edge = 0.008;
  const from = inner > 0 ? mid - half : -1;
  const e = Math.min(smoothBetween(mid + half, mid + half - edge, rho), inner > 0 ? smoothBetween(from, from + edge, rho) : 1);
  return e * smoothBetween(-0.1, 0.15, down) * smoothBetween(0, 0.02, t);
}

/**
 * Боковая дуга «Капли» (K101 на 11,7–15 %, лучи из центра): ранние кольца сливаются в одну сплошную чёрную полосу
 * `DROPLET_ARC_IN`…`DROPLET_ARC_OUT` (107–148 px из 1440 на 11,7 %, 123–152 на 13,3 %, 139–157 на 15 %). Сверху и сбоку
 * она чёрная, ниже горизонта бледнеет как 1 − 0,85·dy/dist и обрывается у `DROPLET_ARC_END` (dy/dist 0,68 → 0,52).
 * Включается скачком между 10,8 и 11,7 %, как у Keynote, к 16 % уходит.
 */
export const DROPLET_ARC_IN: [number, number][] = [[0, 0.1295], [0.117, 0.1295], [0.133, 0.149], [0.15, 0.168], [1, 0.168]];
export const DROPLET_ARC_OUT: [number, number][] = [[0, 0.179], [0.117, 0.179], [0.133, 0.184], [0.15, 0.19], [1, 0.19]];
export const DROPLET_ARC_END: [number, number][] = [[0, 0.68], [0.117, 0.68], [0.133, 0.62], [0.15, 0.52], [1, 0.52]];
export const DROPLET_ARC_MIX: [number, number][] = [[0, 0], [0.108, 0], [0.112, 1], [0.15, 1], [0.158, 0], [1, 0]];
/** Насколько дуга бледнеет к низу: тень 1 − FADE·dy/dist. */
export const DROPLET_ARC_FADE = 0.85;

/** Тень боковой дуги в точке (`rho`, `down` — как у `dropletEarlyShade`). */
export function dropletArc(t: number, rho: number, down: number): number {
  const mix = linear(DROPLET_ARC_MIX)(t);
  if (mix <= 0) return 0;
  const from = linear(DROPLET_ARC_IN)(t), to = linear(DROPLET_ARC_OUT)(t), end = linear(DROPLET_ARC_END)(t), edge = 0.004;
  const band = Math.min(smoothBetween(from, from + edge, rho), smoothBetween(to, to - edge, rho));
  const below = down > 0 ? (1 - DROPLET_ARC_FADE * down) * smoothBetween(end + 0.03, end - 0.03, down) : 1;
  return mix * band * below;
}

/**
 * Бледный ореол ранней «Капли» (K101 на 0–12 %, лучи вниз и наискось): мягкое серое кольцо за тонкими кольцами,
 * только снизу — по бокам и сверху его нет, к низу тень растёт как dy/dist. Радиус и сила — по долям пути.
 */
export const DROPLET_HALO_R: [number, number][] = [[0, 0.126], [0.02, 0.145], [0.04, 0.165], [0.07, 0.189], [0.1, 0.213], [0.13, 0.235], [1, 0.235]];
export const DROPLET_HALO_DARK: [number, number][] = [[0, 0], [0.02, 0.5], [0.04, 0.58], [0.07, 0.39], [0.1, 0.13], [0.13, 0], [1, 0]];
/** Полуширина ореола (σ гауссова профиля) в долях полудиагонали: к 10 % он сужается (K101 вниз: 40 px из 1440 на 2,5 %, 30 на 4 %, 18 на 6,7 %, 10 на 10 %). */
export const DROPLET_HALO_WIDTH: [number, number][] = [[0, 0.02], [0.025, 0.02], [0.042, 0.016], [0.067, 0.0095], [0.083, 0.0075], [0.1, 0.0055], [1, 0.0055]];

/** Тень ореола в точке (`rho`, `down` — как у `dropletEarlyShade`). */
export function dropletHalo(t: number, rho: number, down: number): number {
  const dark = linear(DROPLET_HALO_DARK)(t);
  if (dark <= 0 || down <= 0) return 0;
  const d = (rho - linear(DROPLET_HALO_R)(t)) / linear(DROPLET_HALO_WIDTH)(t);
  return dark * down * Math.exp(-0.5 * d * d);
}

/**
 * Шар «Капли» (K101 на 12–28 %): у середины стеклянный шар радиусом `DROPLET_BALL_R`. Внутри старый слайд виден
 * через шар: выборка по каждой оси s = R·(a·q − b·q³), q — доля радиуса шара по этой оси. У центра картинка уменьшена в `a` раз,
 * к краю выборка поворачивает назад и переходит за центр — у края перевёрнутый квадрат (тёмный обод) и цифра (белый
 * блик снизу). По вертикали выборка короче (`DROPLET_BALL_SQUASH_Y`), сгиб — по вытянутому радиусу
 * (`DROPLET_BALL_OVAL`): белые просветы — овалы по бокам. Верх шара в тени (`DROPLET_BALL_TOP`), низ светлеет
 * (`DROPLET_BALL_GLOW`), обод темнее. Край шара резкий.
 */
export const DROPLET_BALL_R: [number, number][] = [[0, 0.041], [0.12, 0.041], [0.13, 0.044], [0.15, 0.053], [0.17, 0.063], [0.19, 0.073], [0.21, 0.085], [0.23, 0.097], [0.25, 0.115], [0.27, 0.118], [1, 0.118]];
export const DROPLET_BALL_A: [number, number][] = [[0, 2.5], [0.12, 2.5], [0.13, 3], [0.15, 4.17], [0.17, 3.44], [0.19, 2.19], [0.21, 1.71], [0.23, 1.5], [0.25, 1.2], [0.26, 1], [0.27, 1.55], [1, 1.55]];
export const DROPLET_BALL_B: [number, number][] = [[0, 3.6], [0.12, 3.6], [0.13, 4.2], [0.15, 7.76], [0.17, 5.01], [0.19, 2.48], [0.21, 1.79], [0.23, 1.8], [0.25, 1.6], [0.26, 1], [0.27, 3], [1, 3]];
export const DROPLET_BALL_MIX: [number, number][] = [[0, 0], [0.11, 0], [0.12, 1], [0.27, 1], [0.285, 0], [1, 0]];
/** По вертикали выборка в шаре короче: белые просветы по бокам квадрата вытянуты вверх-вниз (K101 на 15–23 %). */
export const DROPLET_BALL_SQUASH_Y = 0.42;
export const DROPLET_BALL_OVAL = 0.5;
/** Ширина мягкого края шара снаружи его радиуса в долях полудиагонали (≈10 px из 1920, 3 клетки сетки): на сетке показа резкий край шёл ступеньками. */
export const DROPLET_BALL_EDGE = 0.009;
/** Низ шара светлеет (белый слой), K101 на 19–25 %. */
export const DROPLET_BALL_GLOW: [number, number][] = [[0, 0], [0.17, 0], [0.21, 0.3], [0.25, 0.45], [0.285, 0.45], [1, 0.45]];
export const DROPLET_BALL_TOP: [number, number][] = [[0, 0], [0.13, 0], [0.15, 0.9], [0.23, 0.9], [0.25, 0], [1, 0]];

/** Шар в точке: смещение выборки старого слайда (px от центра) и тень; `null` — точка вне шара. */
export function dropletBall(t: number, dx: number, dy: number, reach: number): { sx: number; sy: number; shade: number; white: number; mix: number } | null {
  const full = linear(DROPLET_BALL_MIX)(t);
  if (full <= 0) return null;
  const rb = linear(DROPLET_BALL_R)(t) * reach, edge = DROPLET_BALL_EDGE * reach, dist = Math.hypot(dx, dy);
  // Край мягкий снаружи шара: обод внутри остаётся целиком.
  if (dist >= rb + edge) return null;
  const mix = full * smoothBetween(rb + edge, rb, dist);
  // В полосе снаружи — картина с самого края шара, без продолжения формулы за ним.
  const on = dist > rb ? rb / dist : 1, ex = dx * on, ey = dy * on;
  const q = (dist * on) / rb, a = linear(DROPLET_BALL_A)(t), b = linear(DROPLET_BALL_B)(t);
  // Сгиб по «вытянутому» радиусу: по вертикали он растёт вдвое медленнее, просветы — вытянутые овалы.
  const p = Math.hypot(ex, DROPLET_BALL_OVAL * ey) / rb;
  const k = p > 1e-6 ? a - b * p * p : a;
  const rim = smoothBetween(0.75, 0.95, q) * 0.85;
  const top = linear(DROPLET_BALL_TOP)(t) * smoothBetween(0.25, 0.6, -ey / rb);
  const white = linear(DROPLET_BALL_GLOW)(t) * smoothBetween(0.3, 0.9, ey / rb) * (1 - rim);
  return { sx: ex * k, sy: ey * k * DROPLET_BALL_SQUASH_Y, shade: Math.max(rim, top), white, mix };
}

/**
 * Доля запрета тянуть старый слайд к середине на доле пути `t`: целиком до 8 % (пока линза ×4), к 10 % — нет.
 * Линза у своего края загибает картинку назад, а волна тянет к центру ещё на 0,03 полудиагонали — вместе они
 * достают до середины, и плитка проступает копией у концов колец (фильм на 3–5 %).
 */
export const DROPLET_NO_PULL: [number, number][] = [[0, 1], [0.08, 1], [0.1, 0], [1, 0]];
export function dropletNoPull(t: number): number {
  return linear(DROPLET_NO_PULL)(t);
}

function dropletLensFade(s: number): number {
  const q = clamp01((s - 0.55) / 0.3);
  return 1 - q * q * (3 - 2 * q);
}

/**
 * Склон волны «Капли». По радиусу — корень из наклона волны (`DROPLET_SLOPE_POWER` = 0,5, эталон держит её такой
 * и для фильма), снаружи фронта — степень `outerPower` (`DROPLET_OUTER_SLOPE_POWER`), между ними плавно на 0,1 шага
 * (`outside` 0…1). По углу — линейно: `toLight` = −dy/dist, к бокам кольцо бледнеет как косинус угла (K101).
 */
function dropletSlope(cos: number, toLight: number, outside: number, outerPower: number): number {
  const facing = toLight >= 0 ? cos : -cos, a = Math.abs(facing), inner = Math.sqrt(a);
  const s = (outside > 0 ? inner + (a ** outerPower - inner) * outside : inner) * Math.abs(toLight);
  return facing >= 0 ? s : -0.5 * s;
}

/** Ломаная по точкам [доля пути, значение]. */
const linear = (points: [number, number][]) => (t: number) => {
  const i = points.findIndex(([at]) => at >= t);
  if (i <= 0) return points[Math.max(0, i)][1];
  const [[t0, v0], [t1, v1]] = [points[i - 1], points[i]];
  return v0 + ((v1 - v0) * (t - t0)) / (t1 - t0);
};

const CONFETTI_COLS = 112, CONFETTI_ROWS = 63;

interface ConfettiPiece {
  delay: number;
  life: number;
  vx: number;
  vy: number;
  drop: number;
  spin: number;
  flipPhase: number;
  flip: number;
  tone: number;
  /** Кусочек виден, если `keep` меньше доли видимых (у Keynote кусочков меньше, чем клеток сетки). */
  keep: number;
}

/**
 * Случайные свойства кусочков. С фильмом общие хеш, задержка, разлёт, падение и вращение (сверка —
 * `confettiPieces` в `transition_curves.json`); срок жизни, размер и угасание у показа свои, по записи Keynote, — фильм их выровняет (G1).
 */
export const CONFETTI_PIECES: readonly ConfettiPiece[] = Array.from({ length: CONFETTI_COLS * CONFETTI_ROWS }, (_, idx) => {
  const mix = (a: number, k: number, s: number) => (Math.imul(a, k) ^ (a >>> s)) >>> 0;
  // Перемешивание битов (fmix32): без него у соседних кусочков близкие числа, и на экране видна правильная сетка.
  const fmix = (x: number) => {
    x = Math.imul(x ^ (x >>> 16), 0x85ebca6b);
    x = Math.imul(x ^ (x >>> 13), 0xc2b2ae35);
    return (x ^ (x >>> 16)) >>> 0;
  };
  const h1 = fmix((Math.imul(idx, 2654435761) ^ (Math.imul(idx, 374761393) >>> 13)) >>> 0);
  const h2 = mix(h1, 2246822519, 16), h3 = mix(h2, 3266489917, 15), h4 = mix(h3, 668265263, 14);
  const lo = (x: number) => (x & 0xffff) / 65535, hi = (x: number) => ((x >>> 16) & 0xffff) / 65535;
  const [r0, r1, r2, r3, r4, r5, r6] = [lo(h1), hi(h1), lo(h2), hi(h2), lo(h3), hi(h3), lo(h4)];
  return {
    delay: r0 * 0.08,
    // Keynote (K101): кусочки живут до конца перехода (не вымирают к 85 %) и гаснут плавно.
    life: Math.min(0.99 - r0 * 0.08, 0.86 + r4 * 0.13),
    vx: (r1 - 0.5) * 0.24,
    vy: (r2 - 0.5) * 0.24,
    drop: 0.14 + 0.9 * r2,
    spin: (r3 - 0.5) * 6 * Math.PI,
    flipPhase: r5 * Math.PI,
    flip: (2 + 3.5 * r4) * Math.PI,
    tone: r6,
    keep: hi(h4),
  };
});
/** Доля видимых кусочков, половина длины и половина ширины осколка в ширинах клетки (K101: крупные квадратнее кусочки ≈17×13 px, доля ≈0,52 сохраняет прежнюю густоту). */
export const CONFETTI_KEEP = 0.52;
const CONFETTI_LONG = 0.64, CONFETTI_THIN = 0.44;
const CONFETTI_GROW: [number, number][] = [[0, 0.88], [0.3, 0.93], [0.7, 1], [1, 1]];

/**
 * «Конфетти» (G1 по Keynote 14.5): старый слайд сразу рассыпается на тонкие щепочки (видна ≈0,8 сетки 112×63); они кувыркаются (на светлых местах слайда
 * ребром — почти чёрные, плашмя — светло-серые), мельчают, разлетаются или падают и гаснут. Под ними новый слайд вырастает из 0,88 на чёрном.
 * Затемнение кусочка — два множителя в одном числе (см. режим «Конфетти» в `sceneGl`): цвет слайда узнаёт только видеокарта.
 */
/** Буфер вершин кусочков на один переход: кадры перезаписывают его, а не выделяют заново. */
/** Номера видимых кусочков: невидимые в буфер не попадают и не рисуются. */
const CONFETTI_SHOWN = CONFETTI_PIECES.flatMap((piece, n) => (piece.keep < CONFETTI_KEEP ? [n] : []));
export const confettiBuffer = () => new Float32Array(CONFETTI_SHOWN.length * 4 * SCENE_VERTEX);

export function confettiScene(gravity: boolean, t: number, stage: Size, vertices = confettiBuffer()): SceneMesh[] {
  if (t <= 1e-4) return [screen("outgoing", stage)];
  const { width: w, height: h } = stage;
  const i = CONFETTI_GROW.findIndex(([at]) => at >= t);
  const [[t0, s0], [t1, s1]] = [CONFETTI_GROW[Math.max(0, i - 1)], CONFETTI_GROW[Math.max(0, i)]];
  const grow = t1 > t0 ? s0 + ((s1 - s0) * (t - t0)) / (t1 - t0) : s1;
  const cw = w / CONFETTI_COLS, ch = h / CONFETTI_ROWS;
  CONFETTI_SHOWN.forEach((n, slot) => {
    const piece = CONFETTI_PIECES[n];
    const gx = n % CONFETTI_COLS, gy = Math.floor(n / CONFETTI_COLS);
    const u = clamp01((t - piece.delay) / piece.life);
    const cx = (gx + 0.5) * cw + piece.vx * w * u;
    const cy = (gy + 0.5) * ch + (gravity ? piece.drop * h * u * u : piece.vy * h * u);
    // Keynote (пары R M123): тонкие тёмные щепочки ≈21 px, густо (видна ≈0,8 сетки), к концу мельчают и сереют; ребром почти чёрные.
    // Пятна у K101 в 1,6 раза крупнее прежних щепочек 19 × 5,5 px при той же черноте.
    // Мельчают быстро до 40 % жизни, потом медленно: у K101 на 80 % пятна 6,2 px², у прежних наших 4,0 (M123).
    const scale = 1 - 0.4 * Math.min(u, 0.4) - 0.15 * Math.max(0, u - 0.4);
    const flat = Math.abs(Math.cos(piece.flipPhase + piece.flip * u));
    const hw = Math.max(0.55, CONFETTI_LONG * cw * scale), hh = Math.max(0.45, CONFETTI_THIN * cw * scale * Math.max(flat, 0.25));
    const dark = flat < 0.45 ? 0.08 + flat * 0.35 : 0.28 + (flat - 0.45) * 0.65 * (0.7 + 0.3 * piece.tone);
    const bright = 0.15 + 0.5 * flat * flat * (0.8 + 0.2 * piece.tone) + 0.22 * u;
    const fade = clamp01((1 - u) / 0.15);
    const alpha = u >= 0.99 ? 0 : fade * 0.95 * (1 - 0.78 * u);
    const sin = Math.sin(piece.spin * u), cos = Math.cos(piece.spin * u);
    [[-1, -1], [1, -1], [1, 1], [-1, 1]].forEach(([sx, sy], k) => {
      const lx = sx * hw, ly = sy * hh;
      const x = cx + lx * cos - ly * sin, y = cy + lx * sin + ly * cos;
      vertices.set([x / (w / 2) - 1, 1 - y / (h / 2), 0, 1, (gx + 0.5) / CONFETTI_COLS, (gy + 0.5) / CONFETTI_ROWS, Math.round(bright * 1000) + dark, alpha], (slot * 4 + k) * SCENE_VERTEX);
    });
  });
  return [screen("incoming", stage, grow), { source: "confetti", blend: true, tiles: true, cols: CONFETTI_SHOWN.length, rows: 1, vertices }];
}

/** Радиус трубки «Перелистывания» в долях ширины слайда (K105 через 0,3…0,6 с от видимого начала: 99–112 px поперёк сгиба на 1920). */
export const PAGE_RADIUS = 0.028;
/** Вершина конуса загиба: на сгибе, в 0,1 стороны слайда от края, где сгиб кончается узким концом (K105: x ≈ 0,9 ширины для «Влево»). */
const PAGE_TIP_INSET = 0.1;
/** Край с вершиной конуса — внутренняя нормаль края. */
const PAGE_TIP_EDGE: Record<Direction, [number, number]> = { left: [-1, 0], right: [1, 0], up: [0, -1], down: [0, 1] };
/** Длина конуса от вершины до полной трубки, в долях ширины (K105: трубка в полный рост в ≈390 px от вершины). */
const PAGE_CONE = 0.2;
/**
 * Вначале загиб — широкий светлый конус (K105 на 0,50–0,55): до хода `from` трубка в `radius` раз толще,
 * конус от вершины длиннее (`cone` ширины), поднятый край откинут вперёд вдоль края с вершиной (`lean`),
 * у края с углом страницы трубки нет до `base[0]` ширины, полная — с `base[1]`; к ходу `to` — обычные
 * PAGE_RADIUS и PAGE_CONE, у края — полная трубка.
 */
const PAGE_EARLY: { from: number; to: number; radius: number; cone: number; base: [number, number]; lean: number } = { from: 0.28, to: 0.42, radius: 1.75, cone: 0.44, base: [0.045, 0.17], lean: 1.1 };

/**
 * «Перелистывание» (кадры K105): страница из угла скатывается трубкой и катится к дальнему краю.
 * Сгиб идёт под углом, который по ходу встаёт круче (как у кадров `PAGE_FLIP`); трубка поперёк — от белого переднего края
 * к тёмно-серому заднему. Вначале загиб — конус: у вершины на сгибе (в 0,1 стороны от края) трубка сходит на нет, к широкому
 * концу растёт до полной; вершина уходит за край по ходу. Под страницей — новый слайд.
 */
export function pageFlipScene(direction: Direction, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const { corner, toward } = PAGE_FLIP[direction];
  const k = pageFlipPace(t);
  const n = toward(k), c: [number, number] = [corner[0] * w, corner[1] * h];
  const early = clamp01((PAGE_EARLY.to - k) / (PAGE_EARLY.to - PAGE_EARLY.from));
  const r = PAGE_RADIUS * w * (1 + (PAGE_EARLY.radius - 1) * early);
  const far = Math.max(...[[0, 0], [w, 0], [0, h], [w, h]].map(([x, y]) => (x - c[0]) * n[0] + (y - c[1]) * n[1]));
  // К концу трубка уходит за дальний край страницы.
  const fold = k * (far + 1.3 * r);
  // Вершина конуса: точка сгиба на прямой в PAGE_TIP_INSET стороны от края; `along` — направление сгиба к вершине.
  const e = PAGE_TIP_EDGE[direction];
  const side = e[0] !== 0 ? w : h;
  let along: [number, number] = [-n[1], n[0]];
  if (along[0] * e[0] + along[1] * e[1] > 0) along = [-along[0], -along[1]];
  const reach = (PAGE_TIP_INSET * side - fold * (n[0] * e[0] + n[1] * e[1])) / (along[0] * e[0] + along[1] * e[1]);
  const cone = (PAGE_CONE + (PAGE_EARLY.cone - PAGE_CONE) * early) * w;
  // Второй конец сгиба — на краю, который проходит через угол страницы (не на краю с вершиной).
  const f: [number, number] = e[0] !== 0 ? [0, corner[1] ? -1 : 1] : [corner[0] ? -1 : 1, 0];
  const baseAt = (-fold * (n[0] * f[0] + n[1] * f[1])) / (along[0] * f[0] + along[1] * f[1]);
  const toTip = Math.sign(reach - baseAt);
  const cols = 160, rows = 90;
  const vertices = flatMesh(stage, cols, rows, (x, y) => {
    // Сколько точка страницы прошла за сгиб к углу.
    const s = fold - ((x - c[0]) * n[0] + (y - c[1]) * n[1]);
    // Доля полной трубки: от 0 у вершины конуса до 1 в PAGE_CONE от неё к широкому концу.
    const at = (x - c[0] - n[0] * fold) * along[0] + (y - c[1] - n[1] * fold) * along[1];
    const fromBase = clamp01(((at - baseAt) * toTip - PAGE_EARLY.base[0] * w) / ((PAGE_EARLY.base[1] - PAGE_EARLY.base[0]) * w));
    // У края с углом трубка вначале сходит на нет и бледнеет до цвета страницы: стянутая в сгиб бумага не даёт тёмной линии.
    const fadeIn = 1 - early * (1 - fromBase);
    // Плавный рост толщины от вершины: при линейном у полной трубки был излом (R M123, 10 %).
    const fromTip = clamp01((reach - at) / cone);
    const grown = fromTip * fromTip * (3 - 2 * fromTip) * fadeIn;
    if (s <= 0) return [x, y, 0, x / w, y / h, 0, 1];
    // За вершиной трубки нет: страница за сгибом стянута в сам сгиб (без площади) — край старого слайда идёт по всей прямой.
    if (grown <= 0) return [x + n[0] * s, y + n[1] * s, 0, x / w, y / h, 0, 1];
    // Трубка: страница наматывается на цилиндр над сгибом без плоского оборота (K105, кадры R); радиус от вершины растёт
    // до r — конус. Виток к концу чуть шире, чтобы не спорить за глубину с плоской страницей у сгиба.
    const rr = r * grown, a = s / rr;
    // Дальше одного оборота бумага скрыта в трубке; её витки выходили бы ступенями у конца трубки — стянута в линию сгиба,
    // где оборот и кончается: без скачка по высоте, иначе стенки между осью и низом трубки дают ступени у её конца.
    if (a >= 2 * Math.PI) return [x + n[0] * s, y + n[1] * s, 0, x / w, y / h, 0.325 * fadeIn, 1];
    const rho = rr * (1 + (0.02 * a) / (2 * Math.PI));
    const [back, lift] = [s - rho * Math.sin(a), rho * (1 - Math.cos(a))];
    // На раннем загибе поднятая часть конуса шире и откинута вперёд вдоль края с вершиной (K105 на 0,50–0,55; при early=0 сдвига нет).
    const shift = PAGE_EARLY.lean * early * lift;
    // Свет трубки — градиент поперёк: передний край (по ходу сгиба) почти белый, задний, у угла, тёмный — у Keynote 0,96 → 0,39
    // (срез кадра K105 на 1,6 с против M123). Вначале верхняя грань широкого конуса светлее (K105: ≈226/255).
    // Первый радиан оборота светлеет к сгибу до цвета плоской страницы: скачок цвета на сгибе, размазанный по клеткам сетки,
    // давал зубцы у конца трубки, где сгиб ничем не прикрыт (R M123, 10–40 %).
    const baseShade = (1 - (0.675 - 0.29 * Math.sin(a))) * Math.min(1, a) * fadeIn;
    const shade = early > 0 ? baseShade * (1 - 0.38 * early * clamp01((1 - Math.cos(a)) * 0.5)) : baseShade;
    return [x + n[0] * back + e[0] * shift, y + n[1] * back + e[1] * shift, lift, x / w, y / h, shade, 1];
  });
  return [screen("incoming", stage), { source: "page", cols, rows, vertices }];
}
