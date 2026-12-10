// Сцены переходов на WebGL: где стоят слайды и камера на доле пути. Рисует их `sceneGl`.

import type { Direction } from "../bindings/Direction";
import type { Size } from "../bindings/Size";
import type { SwooshFrom } from "../bindings/SwooshFrom";
import type { TransitionEffect } from "../bindings/TransitionEffect";
import { BLINDS_BEVEL, BLINDS_FOCAL, BLINDS_IN_LIGHT, BLINDS_PRISM_ANGLE, FLOP_TURN, PAGE_FLIP_WAIT, blindsInradius, linearCurve, flopPerspective, flopPose, smoothCurve, twistTiming } from "./effects";
import { SCENE_VERTEX, type Scene, type SceneMesh } from "./sceneGl";
import { confettiBuffer, confettiScene, dropletScene, irisScene, pageFlipScene } from "./glFlat";
import { twistScene } from "./twistGl";

type Vec = [number, number, number];

/**
 * Камера: точка в пикселях сцены (x вправо, y вниз, z к зрителю), поворот `yaw` в градусах влево.
 * Без поворота камера на `focal` перед плоскостью z = 0 видит её один к одному.
 */
interface Camera {
  at: Vec;
  yaw: number;
  focal: number;
}

/** Плоская картинка в сцене: левый верхний угол и стороны вдоль строки и столбца картинки. */
interface Quad {
  origin: Vec;
  across: Vec;
  down: Vec;
}

/** Ближе и дальше — отсекает видеокарта (камера внутри комнаты: стены уходят ей за спину). */
const NEAR = 10, FAR = 1e8;

function project(cam: Camera, stage: Size, [X, Y, Z]: Vec): [number, number, number, number] {
  const a = (cam.yaw * Math.PI) / 180, s = Math.sin(a), c = Math.cos(a);
  const dx = X - cam.at[0], dy = Y - cam.at[1], dz = Z - cam.at[2];
  const right = dx * c - dz * s, depth = -dx * s - dz * c;
  const A = (FAR + NEAR) / (cam.focal * (FAR - NEAR)), B = -NEAR / cam.focal - A * NEAR;
  return [right / (stage.width / 2), -dy / (stage.height / 2), A * depth + B, depth / cam.focal];
}

/** Сетка `cols × rows` по картинке `q`; `look(u, v)` — точка слайда, затемнение и непрозрачность в доле (u, v) картинки. */
function quadMesh(cam: Camera, stage: Size, q: Quad, cols: number, rows: number, look: (u: number, v: number) => [number, number, number, number]): Float32Array {
  const out = new Float32Array((cols + 1) * (rows + 1) * SCENE_VERTEX);
  for (let r = 0; r <= rows; r++) {
    for (let k = 0; k <= cols; k++) {
      const u = k / cols, v = r / rows;
      const p: Vec = [0, 1, 2].map((i) => q.origin[i] + q.across[i] * u + q.down[i] * v) as Vec;
      out.set([...project(cam, stage, p), ...look(u, v)], (r * (cols + 1) + k) * SCENE_VERTEX);
    }
  }
  return out;
}

/**
 * «Отражение» (видео K108): комната W×W, стены — слайды. Старый впереди, новый на боковой стене.
 * Камера с узким углом обзора (фокус 1,61 ширины) облетает середину комнаты на 90° к новой стене и к середине пути отъезжает.
 * Потолок чёрный, пол отражает стены. Облёт, отъезд и фокус подобраны по углу стен и их верху у угла и краёв экрана
 * в кадрах K108 (ошибка 0,2 px); свет стен — там же (218/150 на 30 %, 139/226 на 65 %).
 */
const REFLECTION_FOCAL = 1.611;
export const REFLECTION_TURN = smoothCurve([[0, 0], [0.1, 6.3], [0.2, 15.2], [0.3, 26.4], [0.4, 37.7], [0.5, 50.6], [0.6, 64], [0.65, 69.7], [0.7, 75.1], [0.8, 84.5], [0.9, 89.1], [1, 90]]);
/** Отъезд камеры в долях ширины сцены: на 50 % — 1411 px из 1920. */
export const REFLECTION_BACK = smoothCurve([[0, 0], [0.1, 0.157], [0.2, 0.375], [0.3, 0.593], [0.4, 0.721], [0.5, 0.735], [0.6, 0.588], [0.65, 0.484], [0.7, 0.368], [0.8, 0.137], [0.9, 0.016], [1, 0]]);
/** Свет стены, повёрнутой на `a` градусов от взгляда. */
const wallLight = (a: number) => 1 - 0.588 * Math.max(0, 1 - Math.cos((a * Math.PI) / 180)) ** 0.6;
/** Пол отражает стену: у стыка — 0,45 её света, книзу гаснет. */
const floorReflection = (below: number) => 0.45 * Math.exp(-below / 0.35);

export function reflectionScene(direction: Direction, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const sign = direction === "right" ? -1 : 1;
  const turn = REFLECTION_TURN(t), yaw = sign * turn;
  // Камера смотрит в середину комнаты (0, 0, w/2); в начале передняя стена ровно во весь экран.
  const focal = REFLECTION_FOCAL * w, radius = focal - w / 2 + w * REFLECTION_BACK(t);
  const a = (yaw * Math.PI) / 180;
  const cam: Camera = { at: [radius * Math.sin(a), 0, w / 2 + radius * Math.cos(a)], yaw, focal };
  const front: Quad = { origin: [-w / 2, -h / 2, 0], across: [w, 0, 0], down: [0, h, 0] };
  const side: Quad = sign > 0 ? { origin: [-w / 2, -h / 2, w], across: [0, 0, -w], down: [0, h, 0] } : { origin: [w / 2, -h / 2, 0], across: [0, 0, w], down: [0, h, 0] };
  const walls: [SceneMesh["source"], Quad, number][] = [["outgoing", front, wallLight(turn)], ["incoming", side, wallLight(90 - turn)]];
  const meshes: SceneMesh[] = [];
  for (const [source, q, light] of walls) {
    meshes.push({ source, cols: 8, rows: 1, vertices: quadMesh(cam, stage, q, 8, 1, (u, v) => [u, v, 1 - light, 1]) });
    // Отражение: та же стена под полом вверх ногами — верх отражения у стыка, картинка перевёрнута.
    const mirror: Quad = { origin: [q.origin[0], h / 2, q.origin[2]], across: q.across, down: [0, h, 0] };
    meshes.push({ source, mirror: true, cols: 8, rows: 12, vertices: quadMesh(cam, stage, mirror, 8, 12, (u, v) => [u, 1 - v, 1 - light * floorReflection(v), 1]) });
  }
  return meshes;
}

/**
 * «Дверь-вертушка» (видео K108, «Справа налево»): два слайда — жёсткие створки на общей петле у левого края,
 * между ними 70,6°; камера близко, как у «Отражения» (1,6 ширины). Сначала дверь отходит правой стороной вглубь
 * на 10°, затем старый поворачивается к камере и уходит влево, а новый из глубины встаёт на место; с «Отскоком»
 * дверь проскакивает на 8° и качается обратно. Старый полупрозрачный — сквозь него виден новый; пол отражает обе створки.
 * Петля, камера и угол между створками подобраны по краям слайдов и плашкам «1» и «2» в кадрах K108 (ошибка 0,6 px).
 */
const DOOR_FOCAL = 1.605;
/** Угол между створками: новый встал на место, когда старый повернулся на него. */
const DOOR_GAP = 70.6;
const DOOR_COMING: [number, number][] = [[0, 0], [0.025, -1.1], [0.041, -3], [0.067, -4.8], [0.083, -6.4], [0.1, -7.8], [0.116, -8.8], [0.141, -9.7], [0.166, -9.8], [0.183, -9.6], [0.208, -8.9], [0.225, -6.8], [0.241, -4.6], [0.258, -1.8], [0.275, 1.9], [0.291, 6], [0.308, 11.3], [0.325, 17.5], [0.341, 24.4], [0.358, 32], [0.375, 39.5], [0.4, 50.4], [0.425, 59], [0.458, 69.7]];
/** Поворот старого слайда правой стороной к камере, в градусах. */
export const DOOR_TURN = {
  bounce: smoothCurve([...DOOR_COMING, [0.492, 74], [0.533, 78.4], [0.57, 79], [0.617, 77.9], [0.65, 74.3], [0.692, 69.7], [0.725, 66.5], [0.77, 66], [0.808, 66.2], [0.841, 66.9], [0.875, 68.7], [0.9, 69.6], [0.93, DOOR_GAP], [1, DOOR_GAP]]),
  calm: smoothCurve([...DOOR_COMING, [0.49, DOOR_GAP], [1, DOOR_GAP]]),
};
/** Старый слайд пропадает, когда новый впервые встал на место. */
const DOOR_SWAP = 0.466;
/** Непрозрачность старого: белое над чёрным фоном к середине пути — 232 из 253. */
const DOOR_OLD_ALPHA = smoothCurve([[0, 1], [0.1, 0.996], [0.175, 0.988], [0.225, 0.976], [0.275, 0.96], [0.308, 0.945], [0.341, 0.933], [0.375, 0.917], [0.41, 0.909], [0.45, 0.905], [1, 0.9]]);
/** Пол под створкой: у кромки 0,44 её света, гаснет быстрее, чем у «Отражения». */
const doorFloor = (below: number) => 0.44 * Math.exp(-below / 0.125);

export function doorScene(direction: Direction, bounce: boolean, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const sign = direction === "right" ? -1 : 1;
  const focal = DOOR_FOCAL * w;
  const cam: Camera = { at: [0, 0, focal], yaw: 0, focal };
  /** Створка, повёрнутая на `turn` градусов правой стороной к камере на петле у левого края; «Слева направо» — зеркально, картинка не зеркалится. */
  const leaf = (turn: number, top: number): Quad => {
    const a = (turn * Math.PI) / 180;
    const across: Vec = [w * Math.cos(a), 0, w * Math.sin(a)];
    if (sign > 0) return { origin: [-w / 2, top, 0], across, down: [0, h, 0] };
    return { origin: [w / 2 - across[0], top, across[2]], across: [across[0], 0, -across[2]], down: [0, h, 0] };
  };
  const turn = (bounce ? DOOR_TURN.bounce : DOOR_TURN.calm)(t);
  const leaves: [SceneMesh["source"], number, number][] = [["incoming", turn - DOOR_GAP, 1]];
  if (t < DOOR_SWAP) leaves.push(["outgoing", turn, DOOR_OLD_ALPHA(t)]);
  const meshes: SceneMesh[] = [];
  for (const [source, angle, opacity] of leaves) {
    const blend = opacity < 1 || undefined;
    meshes.push({ source, blend, cols: 8, rows: 1, vertices: quadMesh(cam, stage, leaf(angle, -h / 2), 8, 1, (u, v) => [u, v, 0, opacity]) });
    meshes.push({ source, blend, mirror: true, cols: 8, rows: 12, vertices: quadMesh(cam, stage, leaf(angle, h / 2), 8, 12, (u, v) => [u, 1 - v, 1 - doorFloor(v), opacity]) });
  }
  return meshes;
}

/**
 * «Жалюзи» (K105, как фильм G1 — `render_blinds`): 7 полос — треугольные призмы, 120° между гранями, ось за гранью на радиус
 * вписанной окружности. Грань старого слайда поворачивается на `BLINDS_PRISM_ANGLE`, за ней на 120° позади — грань нового
 * со светом `BLINDS_IN_LIGHT`; старая белая. Грань, отвернувшаяся от камеры (или дальше 115°), не рисуется: при перелёте
 * до 142° между призмами чёрные щели. На 47–90 % угол призмы срезан узкой белой фаской `BLINDS_BEVEL` (доля ширины полосы) —
 * светлые рёбра K105 между всеми планками. Камера — 2667 px на 1920 у середины сцены.
 */
const BLINDS_STRIPS = 7;
const blindsAngle = linearCurve(BLINDS_PRISM_ANGLE), blindsLight = linearCurve(BLINDS_IN_LIGHT), blindsBevel = linearCurve(BLINDS_BEVEL);

export function blindsScene(direction: Direction, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  // Как `turn_axis` фильма: «Влево»/«Вправо» — вертикальные полосы вокруг вертикали, «Вверх»/«Вниз» — вокруг горизонтали.
  const vertical = direction === "left" || direction === "right";
  const sign = direction === "left" || direction === "down" ? -1 : 1;
  const focal = (BLINDS_FOCAL * w) / 1920;
  const cam: Camera = { at: [0, 0, focal], yaw: 0, focal };
  const span = (vertical ? w : h) / BLINDS_STRIPS, half = span / 2, r = blindsInradius(span);
  const a = blindsAngle(t), light = blindsLight(t), bevel = blindsBevel(t) * span;
  // Поворот точки сечения призмы (сдвиг от оси полосы `l`, высота над осью `z`) на угол — как `rotate_3d` фильма.
  const turnBy = (deg: number) => {
    const rad = (deg * Math.PI) / 180, c = Math.cos(rad), s = Math.sin(rad);
    return (l: number, z: number): [number, number] => (vertical ? [l * c + z * s, -l * s + z * c] : [l * c - z * s, l * s + z * c]);
  };
  const aOut = a * sign, aIn = (a - 120) * sign;
  const turnOut = turnBy(aOut), turnIn = turnBy(aIn);
  // Общее ребро старой и новой грани: у старой — конец `edge · half`, у новой — `−edge · half` (как `render_blinds`).
  const edge = vertical ? -sign : sign;
  const meshes: SceneMesh[] = [];
  for (let i = 0; i < BLINDS_STRIPS; i++) {
    const mid = (i + 0.5) * span - (vertical ? w : h) / 2;
    /** Плоская полоса призмы между точками сечения p0 и p1; текстура — доли f0…f1 ширины полосы своего слайда. */
    const panel = (source: SceneMesh["source"], p0: [number, number], p1: [number, number], f0: number, f1: number, normalDeg: number, lit: number) => {
      const q: Quad = vertical
        ? { origin: [mid + p0[0], -h / 2, p0[1] - r], across: [p1[0] - p0[0], 0, p1[1] - p0[1]], down: [0, h, 0] }
        : { origin: [-w / 2, mid + p0[0], p0[1] - r], across: [w, 0, 0], down: [0, p1[0] - p0[0], p1[1] - p0[1]] };
      // Лицом к камере: нормаль (поперёк полосы — вдоль `across`/`down`) смотрит на точку камеры.
      const [nx, nz] = turnBy(normalDeg)(0, 1);
      const cl = mid + (p0[0] + p1[0]) / 2, cz = (p0[1] + p1[1]) / 2 - r;
      if (-cl * nx + (focal - cz) * nz <= 0) return;
      const [u0, u1] = [(i + f0) / BLINDS_STRIPS, (i + f1) / BLINDS_STRIPS];
      meshes.push({ source, cols: 1, rows: 1, vertices: quadMesh(cam, stage, q, 1, 1, (u, v) => (vertical ? [u0 + (u1 - u0) * u, v, 1 - lit, 1] : [u, u0 + (u1 - u0) * v, 1 - lit, 1])) });
    };
    const frac = (l: number) => (l + half) / span;
    /** Грань слайда без полосы фаски у общего ребра (`shared` — знак конца с ребром). */
    const face = (source: SceneMesh["source"], turn: (l: number, z: number) => [number, number], angle: number, shared: number, lit: number) => {
      if (Math.abs(angle) >= 115) return;
      const [lo, hi] = shared > 0 ? [-half, half - bevel] : [-half + bevel, half];
      panel(source, turn(lo, r), turn(hi, r), frac(lo), frac(hi), angle, lit);
    };
    face("outgoing", turnOut, aOut, edge, 1);
    face("incoming", turnIn, aIn, -edge, light);
    // Фаска на ребре старой и новой грани (K105: светлые рёбра между всеми планками на 45–55 %) — край старого слайда, белая.
    if (bevel > 0) panel("outgoing", turnOut(edge * (half - bevel), r), turnIn(-edge * (half - bevel), r), frac(edge * (half - bevel)), frac(edge * half), (a - 60) * sign, 1);
  }
  return meshes;
}

/**
 * «Со свистом» (видео K108, «Слева»): старый слайд стоит, новый летит к нему карточкой издалека.
 * До середины пути карточка повёрнута к нам ребром стоймя и крутится в плоскости экрана (бок к свету — серая).
 * К середине она, оставаясь ребром, проворачивается в своей плоскости — видна уже тонкая линия плашки, —
 * затем ложится лицом с креном, гаснущим к 95 %. По полу под ней бежит размытая тень.
 * Ключевые точки — середина, видимый размер и наклон карточки и плашки в кадрах K108.
 */
export const SWOOSH = {
  x: smoothCurve([[0, 600], [0.05, 600], [0.12, 792], [0.16, 894], [0.24, 1125], [0.35, 1371], [0.4, 1431], [0.45, 1455], [0.5, 1461], [0.55, 1413], [0.57, 1398], [0.6, 1382], [0.65, 1293], [0.7, 1248], [0.75, 1155], [0.8, 1107], [0.85, 1020], [0.95, 960], [1, 960]]),
  y: smoothCurve([[0, 420], [0.05, 420], [0.12, 471], [0.16, 501], [0.24, 495], [0.35, 615], [0.4, 660], [0.45, 681], [0.5, 690], [0.55, 663], [0.57, 651], [0.6, 644], [0.65, 588], [0.7, 576], [0.75, 555], [0.8, 552], [0.85, 549], [0.95, 540], [1, 540]]),
  /** Видимый размер карточки в долях экрана; на 50 % ребром — линия ≈0,34 экрана, как у Keynote (M111), а не 0,44. */
  scale: smoothCurve([[0, 0.005], [0.05, 0.012], [0.12, 0.04], [0.16, 0.06], [0.24, 0.1], [0.35, 0.26], [0.4, 0.38], [0.45, 0.5], [0.5, 0.36], [0.55, 0.56], [0.63, 0.6], [0.65, 0.66], [0.67, 0.67], [0.7, 0.69], [0.75, 0.77], [0.8, 0.87], [0.85, 0.96], [0.95, 1], [1, 1]]),
  /** Ребром стоймя (до `SWOOSH_FLAT`): поворот вокруг вертикали карточки (90° — ребром) и проворот в её плоскости, крен по часовой. */
  edge: {
    yaw: smoothCurve([[0, 79], [0.24, 79], [0.35, 81], [0.45, 85], [0.5, 88]]),
    spin: smoothCurve([[0, 0], [0.45, 0], [0.5, 90]]),
    roll: smoothCurve([[0, 0], [0.24, 10], [0.35, 25], [0.45, 45], [0.48, 49], [0.5, 52]]),
    /** Освещённость боком к свету: у Keynote плашка ровно серая (115 в записи M111), к линии светлеет почти до белого (237). */
    light: smoothCurve([[0, 0.49], [0.46, 0.49], [0.48, 0.66], [0.5, 0.96]]),
  },
  /** Плашмя (с `SWOOSH_FLAT`): наклон верхом от зрителя (90° — горизонтальным ребром) и крен — наклон плашки в кадрах. */
  flat: {
    pitch: smoothCurve([[0.5, 88], [0.53, 86], [0.55, 83], [0.57, 79], [0.6, 75], [0.62, 64], [0.65, 50], [0.7, 43], [0.75, 28], [0.8, 18], [0.85, 5], [0.95, 0], [1, 0]]),
    roll: smoothCurve([[0.5, -38], [0.53, -34], [0.55, -32], [0.57, -30], [0.6, -28], [0.62, -24], [0.65, -19], [0.7, -14], [0.75, -8], [0.8, -5.5], [0.85, -2.5], [0.95, 0], [1, 0]]),
  },
};
/**
 * Фаза Keynote: кривые K108 на 0,03–0,07 пути впереди его показа (M111 против K108, от нажатия) — та же калибровка, что у фильма
 * (`k108MovieWarp.swoosh`): линия ребром на 56,7 %, а не на 50 %. Время показа → время кривых.
 */
export const SWOOSH_PHASE = smoothCurve([[0, 0], [0.3, 0.267], [0.5, 0.44], [0.567, 0.5], [0.7, 0.667], [1, 1]]);
/** Доля пути, где карточка ребром переходит из «стоймя» в «плашмя»: обе позы на ней — одна и та же линия на экране. */
const SWOOSH_FLAT = 0.5;
/** Свет падает сверху спереди: лицом к нам или верхом к свету — белая (на 55 % её не видно на белом), боком — серая (K108: 0,48 при повороте на 76° к взгляду). */
const SWOOSH_LIGHT: Vec = [0, -0.8, 0.6];
/**
 * Тень (K108, экран 1920×1080): тёмная трапеция #4a4a4a у низа экрана. Верхние углы, левый и правый край на нижней кромке
 * и половина ширины размытия: к 75 % тень сползает вниз узкой полосой, размытие к 70 % растёт вдвое.
 */
const SHADOW = {
  topLeft: [smoothCurve([[0.25, 1076], [0.3, 1218], [0.35, 1236], [0.4, 1248], [0.45, 1232], [0.5, 1168], [0.55, 1082], [0.6, 1012], [0.65, 850], [0.7, 770], [0.75, 580], [0.78, 540]]),
    smoothCurve([[0.25, 992], [0.3, 1046], [0.35, 1022], [0.4, 1032], [0.45, 1028], [0.5, 1022], [0.55, 1008], [0.6, 998], [0.65, 994], [0.7, 1008], [0.75, 1068], [0.78, 1100]])],
  topRight: [smoothCurve([[0.25, 1092], [0.3, 1272], [0.35, 1326], [0.4, 1414], [0.45, 1458], [0.5, 1568], [0.55, 1632], [0.6, 1675], [0.65, 1745], [0.7, 1760], [0.75, 1830], [0.78, 1840]]),
    smoothCurve([[0.25, 988], [0.3, 1040], [0.35, 1011], [0.4, 1010], [0.45, 1005], [0.5, 996], [0.55, 982], [0.6, 972], [0.65, 976], [0.7, 984], [0.75, 1054], [0.78, 1100]])],
  bottomLeft: smoothCurve([[0.25, 1098], [0.3, 1230], [0.35, 1227], [0.4, 1259], [0.45, 1243], [0.5, 1166], [0.55, 1069], [0.6, 992], [0.65, 790], [0.7, 698], [0.75, 480], [0.78, 440]]),
  bottomRight: smoothCurve([[0.25, 1113], [0.3, 1262], [0.35, 1371], [0.4, 1446], [0.45, 1497], [0.5, 1588], [0.55, 1646], [0.6, 1680], [0.65, 1742], [0.7, 1764], [0.75, 1850], [0.78, 1860]]),
  /** Нижняя кромка: на 25–30 % тень — маленький четырёхугольник над низом экрана, дальше уходит за экран. */
  bottom: smoothCurve([[0.25, 1017], [0.3, 1078], [0.35, 1120], [0.78, 1120]]),
  blur: smoothCurve([[0.25, 4], [0.35, 5], [0.45, 6], [0.5, 7], [0.55, 8], [0.6, 10], [0.65, 14], [0.7, 16], [0.75, 14], [0.78, 14]]),
};
/** Тень #4a4a4a на белом — непрозрачность 0,71; видна с 25 до 78 % пути. */
const SHADOW_ALPHA = 0.71, SHADOW_FROM = 0.25, SHADOW_TO = 0.78;
const BACK_DEPTH = 1 - 1e-6, SHADOW_DEPTH = 1 - 2e-6;

const rotate = ([x, y, z]: Vec, yaw: number, pitch: number, roll: number): Vec => {
  const [a, b, c] = [yaw, pitch, roll].map((d) => (d * Math.PI) / 180);
  [x, z] = [x * Math.cos(a) + z * Math.sin(a), -x * Math.sin(a) + z * Math.cos(a)];
  [y, z] = [y * Math.cos(b) - z * Math.sin(b), y * Math.sin(b) + z * Math.cos(b)];
  [x, y] = [x * Math.cos(c) - y * Math.sin(c), x * Math.sin(c) + y * Math.cos(c)];
  return [x, y, z];
};
const add = (a: Vec, b: Vec): Vec => [a[0] + b[0], a[1] + b[1], a[2] + b[2]];

export function swooshScene(from: SwooshFrom, time: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  // Карточка — по фазе Keynote; тень в записи M111 идёт вровень с кривыми и остаётся на времени показа.
  const t = SWOOSH_PHASE(time);
  const k = w / 1920;
  const mirror = from === "right" ? -1 : 1;
  // «По центру» в K108 не снят: та же траектория, но по середине экрана.
  const x = from === "center" ? w / 2 : w / 2 + mirror * (SWOOSH.x(t) * k - w / 2);
  // Камера далеко: в кадрах Keynote перспектива слабая — полоса на 35 % почти прямоугольная.
  const s = SWOOSH.scale(t), focal = 8 * w;
  const cam: Camera = { at: [0, 0, focal], yaw: 0, focal };
  // Карточка размером со слайд на расстоянии focal / s от камеры: на экране она в s раз меньше.
  const centre: Vec = [(x - w / 2) / s, (SWOOSH.y(t) * k - h / 2) / s, focal - focal / s];
  // Повороты в кадрах — относительно взгляда на карточку: сбоку от оси камеры её видно под добавочным углом.
  const deg = (r: number) => (r * 180) / Math.PI;
  // До `SWOOSH_FLAT` — ребром стоймя: вокруг вертикали, затем проворот в плоскости карточки; после — плашмя: наклон верхом от зрителя.
  const flat = t >= SWOOSH_FLAT;
  const [yawDeg, tiltDeg, rollDeg] = flat ? [0, SWOOSH.flat.pitch(t), SWOOSH.flat.roll(t)] : [SWOOSH.edge.yaw(t), SWOOSH.edge.spin(t), SWOOSH.edge.roll(t)];
  const yaw = mirror * yawDeg - deg(Math.atan2(centre[0], focal / s));
  const pitch = tiltDeg + deg(Math.atan2(centre[1], focal / s));
  const turn = (v: Vec) => rotate(v, yaw, pitch, mirror * rollDeg);
  const card: Quad = { origin: add(centre, turn([-w / 2, -h / 2, 0])), across: turn([w, 0, 0]), down: turn([0, h, 0]) };
  // Свет — от поворота и наклона к взгляду; крен в плоскости экрана его не меняет.
  const normal = rotate([0, 0, 1], yawDeg, tiltDeg, 0);
  // Лицом к камере (n·L = 0,6) — ровно 1.
  const light = flat ? Math.min(1, 1 - 1.14 * (0.6 - Math.abs(normal[0] * SWOOSH_LIGHT[0] + normal[1] * SWOOSH_LIGHT[1] + normal[2] * SWOOSH_LIGHT[2]))) : SWOOSH.edge.light(t);
  // Старый слайд — во всю сцену в самой глубине: всё остальное перед ним.
  const back = new Float32Array(4 * SCENE_VERTEX);
  [[-1, 1, 0, 0], [1, 1, 1, 0], [-1, -1, 0, 1], [1, -1, 1, 1]].forEach(([cx, cy, u, v], i) => back.set([cx, cy, BACK_DEPTH, 1, u, v, 0, 1], i * SCENE_VERTEX));
  const meshes: SceneMesh[] = [
    { source: "outgoing", cols: 1, rows: 1, vertices: back },
    { source: "incoming", cols: 2, rows: 2, vertices: quadMesh(cam, stage, card, 2, 2, (u, v) => [u, v, 1 - light, 1]) },
  ];
  if (time >= SHADOW_FROM && time <= SHADOW_TO) {
    // «По центру» — тень сдвинута вместе с карточкой.
    const place = (px: number) => (from === "center" ? px * k - SWOOSH.x(time) * k + w / 2 : from === "right" ? w - px * k : px * k);
    const [left, right] = from === "right" ? [SHADOW.topRight, SHADOW.topLeft] : [SHADOW.topLeft, SHADOW.topRight];
    const [bottomLeft, bottomRight] = from === "right" ? [SHADOW.bottomRight, SHADOW.bottomLeft] : [SHADOW.bottomLeft, SHADOW.bottomRight];
    const trapezoid: Trapezoid = {
      topLeft: [place(left[0](time)), left[1](time) * k],
      topRight: [place(right[0](time)), right[1](time) * k],
      bottom: SHADOW.bottom(time) * k,
      bottomLeft: place(bottomLeft(time)),
      bottomRight: place(bottomRight(time)),
    };
    meshes.push({ source: "color", color: [0, 0, 0], blend: true, cols: 3, rows: 3, vertices: shadowMesh(stage, trapezoid, SHADOW.blur(time) * k, SHADOW_ALPHA) });
  }
  return meshes;
}

/** Трапеция тени на экране: верхние углы, высота нижней кромки и где на ней левый и правый края. */
interface Trapezoid {
  topLeft: [number, number];
  topRight: [number, number];
  bottom: number;
  bottomLeft: number;
  bottomRight: number;
}

/**
 * Тень — трапеция с размытыми краями: сетка 3×3, внутри непрозрачность `alpha`, по внешнему кольцу 0.
 * Каждая кромка размыта на `blur` в обе стороны.
 */
function shadowMesh(stage: Size, q: Trapezoid, blur: number, alpha: number): Float32Array {
  const { width: w, height: h } = stage;
  const [[x0, y0], [x1, y1]] = [q.topLeft, q.topRight];
  // Верх — наклонная прямая y = y0 + slope·(x − x0); бока — x = top + run·(y − y_top); низ — горизонталь.
  const slope = (y1 - y0) / (x1 - x0 || 1);
  const rows: Array<{ y: number; slope: number; x: number }> = [
    { y: y0 - blur, slope, x: x0 }, { y: y0 + blur, slope, x: x0 },
    { y: q.bottom - blur, slope: 0, x: 0 }, { y: q.bottom + blur, slope: 0, x: 0 },
  ];
  const side = (top: [number, number], bottom: number) => ({ x: top[0], y: top[1], run: (bottom - top[0]) / (q.bottom - top[1] || 1) });
  const leftSide = side(q.topLeft, q.bottomLeft), rightSide = side(q.topRight, q.bottomRight);
  const cols = [{ ...leftSide, x: leftSide.x - blur }, { ...leftSide, x: leftSide.x + blur }, { ...rightSide, x: rightSide.x - blur }, { ...rightSide, x: rightSide.x + blur }];
  const out = new Float32Array(16 * SCENE_VERTEX);
  rows.forEach((row, r) => cols.forEach((col, c) => {
    // Пересечение строки y = row.y + row.slope·(x − row.x) и столбца x = col.x + col.run·(y − col.y).
    const y = (row.y + row.slope * (col.x - col.run * col.y - row.x)) / (1 - row.slope * col.run);
    const x = col.x + col.run * (y - col.y);
    const inner = (r === 1 || r === 2) && (c === 1 || c === 2);
    out.set([x / (w / 2) - 1, 1 - y / (h / 2), SHADOW_DEPTH, 1, 0, 0, 0, inner ? alpha : 0], (r * 4 + c) * SCENE_VERTEX);
  }));
  return out;
}

/**
 * «Зеркальное отображение» (запись показа K108): половина слайда поднимается по средней линии к зрителю и ложится на другую,
 * на обороте — та же половина нового. Створка не плоская: у сгиба рано поднимается (`FLOP_EARLY_LIFT` сверх поворота
 * `FLOP_TURN`) и прогибается — середина выгибается к камере и опускается к сгибу (квадратичный прогиб `s·(1−s)·sin(подъём)`).
 * Створка — 32 полосы, как в фильме (`crates/interop/src/movie/k108.rs`, `render_flop`); затемнение лица — `flopFaceKeynote`, оборота и тени — из `flopPose`.
 */
export const FLOP_EARLY_LIFT = smoothCurve([[0, 0], [0.15, 2.5], [0.3, 7.5], [0.5, 2.5], [0.66, 0], [1, 0]]);
/** Прогиб створки в долях её длины: к сгибу (`yFront`, только у лица) и к камере (`zFront` у лица, `zBack` у оборота). */
export const FLOP_FLEX = { yFront: 1.05, zFront: 0.6, zBack: 0.25 };
const FLOP_BANDS = 32;
/** Полос в тени на неподвижной половине (плюс точки самих перепадов градиента). */
const FLOP_REST_BANDS = 64;

/** Подъём створки над плоскостью слайда в градусах: до ребра — лицо старой, после — оборот новой. */
export function flopLift(t: number): number {
  const a = Math.min(180, Math.max(0, FLOP_TURN(t)));
  return a < 90 ? Math.min(89.9, a + FLOP_EARLY_LIFT(t)) : 180 - a;
}

/** Чернота градиента `stops` ([чернота, %]) в точке `at` %: как у CSS-градиента — за краями крайние значения, на совпавших точках — последняя. */
function gradientAt(stops: [number, number][], at: number): number {
  if (at < stops[0][1]) return stops[0][0];
  for (let i = stops.length - 1; i >= 0; i--) {
    const [v, x] = stops[i];
    if (at >= x) {
      const next = stops[i + 1];
      return !next || next[1] <= x ? v : v + ((next[0] - v) * (at - x)) / (next[1] - x);
    }
  }
  return stops[stops.length - 1][0];
}

/**
 * Фаза Keynote для «Зеркального»: кривые K108 на 0,02–0,04 пути впереди его показа с 60 до 90 % (M111 против K108, от нажатия) —
 * та же калибровка, что у фильма (`k108MovieWarp.flop`). Время показа → время кривых.
 */
/**
 * Чернота лица поднятой створки у Keynote по её видимой высоте (0 — сгиб, 0,25, 0,5, 0,75, 1 — дальний край) от времени кривых:
 * снята с K108 (выравнивание по нажатию с M111). Створка показа у сгиба подворачивается, и черноту по длине бумаги
 * (`flopPose().face`) на экране не повторить — у сгиба видна уже дальняя часть створки. Только для показа: фильм читает свои кривые.
 */
const FLOP_FACE_KEYNOTE: [number, number[]][] = [
  [0, [0, 0, 0, 0, 0]],
  [0.064, [0.03, 0.02, 0.01, 0, 0]],
  [0.137, [0.12, 0.07, 0.03, 0.01, 0]],
  [0.202, [0.23, 0.14, 0.07, 0.02, 0]],
  [0.28, [0.37, 0.22, 0.12, 0.04, 0.01]],
  [0.334, [0.49, 0.29, 0.16, 0.07, 0.02]],
  [0.392, [0.58, 0.35, 0.19, 0.09, 0.03]],
  [0.449, [0.72, 0.44, 0.27, 0.15, 0.07]],
  [0.5, [0.77, 0.49, 0.32, 0.19, 0.11]],
  [0.542, [0.81, 0.56, 0.4, 0.27, 0.17]],
  [0.58, [0.83, 0.64, 0.49, 0.37, 0.27]],
  [0.618, [0.85, 0.69, 0.55, 0.44, 0.36]],
  [0.66, [0.86, 0.77, 0.67, 0.58, 0.5]],
  [0.709, [0.87, 0.84, 0.8, 0.76, 0.72]],
  [0.741, [0.87, 0.86, 0.85, 0.84, 0.83]],
];
const FLOP_FACE_KEYNOTE_CURVES = [0, 1, 2, 3, 4].map((i) => smoothCurve(FLOP_FACE_KEYNOTE.map(([t, v]): [number, number] => [t, v[i]])));

/** Градиент лица створки у Keynote на время кривых `t`: [чернота, % видимой высоты]. */
export function flopFaceKeynote(t: number): [number, number][] {
  return FLOP_FACE_KEYNOTE_CURVES.map((c, i): [number, number] => [Math.max(0, Math.min(1, c(t))), i * 25]);
}

export const FLOP_PHASE = smoothCurve([[0, 0], [0.3, 0.28], [0.5, 0.5], [0.7, 0.66], [0.85, 0.82], [1, 1]]);

export function flopScene(direction: Direction, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  // Сгиб по вертикали («Влево», «Вправо») или по горизонтали; «первая» половина — верхняя или левая.
  const vertical = direction === "left" || direction === "right";
  const [length, across] = vertical ? [w, h] : [h, w];
  const hinge = Math.round(length / 2);
  const flapFirst = direction === "down" || direction === "right";
  const perspective = flopPerspective(w);
  const pose = flopPose(t, perspective, hinge), shown = pose.angle < 90;
  const cam: Camera = { at: [0, 0, perspective], yaw: 0, focal: perspective };

  /** Полоса на половине `first` от сгиба (s = 0) к краю (s = 1): `place(s)` — сдвиг от сгиба вдоль половины и высота к зрителю. */
  const strip = (source: SceneMesh["source"], first: boolean, ss: number[], place: (s: number) => [number, number], shade: (s: number) => number): SceneMesh => {
    const side = first ? hinge : length - hinge, dir = first ? -1 : 1;
    const n = ss.length - 1;
    const out = new Float32Array((n + 1) * 2 * SCENE_VERTEX);
    ss.forEach((s, i) => {
      const [along, lift] = place(s);
      const a = hinge - length / 2 + dir * side * along, z = side * lift;
      const tex = (hinge + dir * side * s) / length;
      for (const q of [0, 1]) {
        const b = (q - 0.5) * across;
        const p: Vec = vertical ? [a, b, z] : [b, a, z];
        const [u, v] = vertical ? [tex, q] : [q, tex];
        // Сетка построчно: у вертикального сгиба полосы идут по столбцам, у горизонтального — по строкам.
        const at = vertical ? q * (n + 1) + i : i * 2 + q;
        out.set([...project(cam, stage, p), u, v, shade(s), 1], at * SCENE_VERTEX);
      }
    });
    return vertical ? { source, cols: n, rows: 1, vertices: out } : { source, cols: 1, rows: n, vertices: out };
  };
  const flat = (s: number): [number, number] => [s, 0];

  // Неподвижный слой: под створкой — половина нового, на другой половине — старый в тени створки.
  const restStops = pose.rest.map(([, x]) => x / 100).filter((x) => x > 0 && x < 1);
  const restSs = [...new Set([...Array.from({ length: FLOP_REST_BANDS + 1 }, (_, i) => i / FLOP_REST_BANDS), ...restStops])].sort((a, b) => a - b);
  const meshes = [
    strip("incoming", flapFirst, [0, 1], flat, () => 0),
    strip("outgoing", !flapFirst, restSs, flat, (s) => gradientAt(pose.rest, s * 100)),
  ];

  // Створка: до ребра — лицо старой на своей половине, после — оборот новой на другой.
  const lift = flopLift(t);
  if (Math.abs(90 - lift) < 0.05) return meshes;
  const sin = Math.sin((lift * Math.PI) / 180), cos = Math.cos((lift * Math.PI) / 180);
  const [ky, kz] = shown ? [FLOP_FLEX.yFront, FLOP_FLEX.zFront] : [0, FLOP_FLEX.zBack];
  const bent = (s: number): [number, number] => {
    const bend = s * (1 - s) * sin;
    return [s * cos - ky * bend, s * sin + kz * bend];
  };
  const bands = Array.from({ length: FLOP_BANDS + 1 }, (_, i) => i / FLOP_BANDS);
  // Лицо — по видимой высоте над сгибом (как снято с Keynote), оборот — по длине бумаги.
  const seen = (s: number) => {
    const [along, z] = bent(s);
    return (along * perspective) / Math.max(perspective - hinge * z, 1e-6);
  };
  const face = flopFaceKeynote(t), farSeen = seen(1);
  const shade = shown
    ? (s: number) => gradientAt(face, farSeen > 1e-6 ? Math.max(0, Math.min(1, seen(s) / farSeen)) * 100 : 100)
    : (s: number) => gradientAt(pose.back, s * 100);
  meshes.push(strip(shown ? "outgoing" : "incoming", shown === flapFirst, bands, bent, shade));
  return meshes;
}

/**
 * «Мозаика» (замер Keynote 14.5, kn_mosaic_vid.mov): сетка 8×5 плиток с камерой 1,611·W.
 * Волна идёт по направлению перехода с детерминированным разбросом старта плиток; каждая плитка
 * переворачивается на 180° вокруг своей центральной оси (лицо — старый слайд, оборот — новый) с затемнением 0,66 + 0,34·|cos θ|.
 */
export const MOSAIC_CFG = {
  cols: 8,
  rows: 5,
  focal: 1.611,
  startOffset: 0.0,
  waveSpan: 0.44,
  jitterSpan: 0.2,
  tileDur: 0.36,
  linearMix: 0.7,
  shadeAmp: 0.34,
} as const;

/** Детерминированный 32-битный разброс старта плитки в [0, 1) — 1:1 с `crates/interop/src/movie/k108.rs`. */
export function mosaicTileJitter(col: number, row: number): number {
  let h = (Math.imul(col + 1, 374761393) + Math.imul(row + 1, 668265263) + 1544638776) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  h = (h ^ (h >>> 16)) >>> 0;
  return (h & 0xffff) / 65536;
}

/** Угол поворота плитки `(col, row)` в градусах (0…180) на доле пути `t`. */
export function mosaicTileAngle(col: number, row: number, direction: Direction, t: number): number {
  const { cols, rows, startOffset, waveSpan, jitterSpan, tileDur, linearMix } = MOSAIC_CFG;
  const wave =
    direction === "left"
      ? (cols - 1 - col) / (cols - 1)
      : direction === "right"
        ? col / (cols - 1)
        : direction === "down"
          ? row / (rows - 1)
          : (rows - 1 - row) / (rows - 1);
  const start = startOffset + waveSpan * wave + jitterSpan * mosaicTileJitter(col, row);
  const u = Math.min(1, Math.max(0, (t - start) / tileDur));
  const smooth = u * u * (3 - 2 * u);
  return (linearMix * u + (1 - linearMix) * smooth) * 180;
}

export function mosaicScene(direction: Direction, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const { cols, rows, focal: focalMul, shadeAmp } = MOSAIC_CFG;
  const focal = focalMul * w;
  const cam: Camera = { at: [0, 0, focal], yaw: 0, focal };
  const tw = w / cols, th = h / rows;
  const horizontal = direction === "left" || direction === "right";
  const sign = direction === "left" || direction === "up" ? 1 : -1;
  const outVerts: number[] = [];
  const inVerts: number[] = [];

  for (let r = 0; r < rows; r++) {
    const cy = (r + 0.5) * th - h / 2;
    const v0 = r / rows, v1 = (r + 1) / rows;
    for (let c = 0; c < cols; c++) {
      const angle = mosaicTileAngle(c, r, direction, t);
      if (Math.abs(angle - 90) < 0.2) continue;
      const incoming = angle > 90;
      const rad = (angle * Math.PI) / 180;
      const cos = Math.cos(rad), sin = Math.sin(rad);
      const shade = shadeAmp * (1 - Math.abs(cos));
      const cx = (c + 0.5) * tw - w / 2;
      const u0 = c / cols, u1 = (c + 1) / cols;
      const hw = tw / 2, hh = th / 2;
      const pt = (lx: number, ly: number): Vec =>
        horizontal
          ? [cx + lx * cos, cy + ly, sign * lx * sin]
          : [cx + lx, cy + ly * cos, sign * ly * sin];
      const uL = incoming && horizontal ? u1 : u0;
      const uR = incoming && horizontal ? u0 : u1;
      const vT = incoming && !horizontal ? v1 : v0;
      const vB = incoming && !horizontal ? v0 : v1;
      const target = incoming ? inVerts : outVerts;
      const corners: [Vec, number, number][] = [
        [pt(-hw, -hh), uL, vT],
        [pt(hw, -hh), uR, vT],
        [pt(hw, hh), uR, vB],
        [pt(-hw, hh), uL, vB],
      ];
      for (const [p, u, v] of corners) {
        const clip = project(cam, stage, p);
        target.push(clip[0], clip[1], clip[2], clip[3], u, v, shade, 1);
      }
    }
  }

  const meshes: SceneMesh[] = [];
  if (outVerts.length) meshes.push({ source: "outgoing", tiles: true, cols: outVerts.length / (4 * SCENE_VERTEX), rows: 1, vertices: new Float32Array(outVerts) });
  if (inVerts.length) meshes.push({ source: "incoming", tiles: true, cols: inVerts.length / (4 * SCENE_VERTEX), rows: 1, vertices: new Float32Array(inVerts) });
  return meshes;
}

/**
 * «Цветовые плоскости» (замер Keynote 14.5, kn_cplanes_vid.mov): три аддитивные RGB-плоскости
 * раздвигаются вдоль нормали на `±d(t)`, вся стопка отъезжает, затем наезжает к камере (фокус 1,611·W)
 * и поворачивается на 180°; на `t = 0,5` (90°) текстура переключается на новый слайд.
 */
export const COLOR_PLANES_FOCAL = 1.611;
export const COLOR_PLANES_ANGLE = smoothCurve([
  [0, 0], [0.033, 1.5], [0.067, 3.5], [0.1, 5.7], [0.133, 8.5],
  [0.167, 12.1], [0.2, 17.5], [0.233, 23.6], [0.267, 30], [0.3, 37.5],
  [0.333, 45.5], [0.367, 53.8], [0.4, 62.6], [0.433, 71.6], [0.467, 80.8],
  [0.5, 90], [0.533, 99.2], [0.567, 108.4], [0.6, 117.4], [0.633, 126.2],
  [0.667, 134.5], [0.7, 142.5], [0.733, 150], [0.767, 156.4], [0.8, 162.5],
  [0.833, 167.9], [0.867, 171.5], [0.9, 174.3], [0.933, 176.5], [0.967, 178.5],
  [1, 180],
]);
export const COLOR_PLANES_Z = smoothCurve([
  [0, 0], [0.033, -0.1], [0.067, -0.16], [0.1, -0.211], [0.133, -0.268],
  [0.167, -0.292], [0.2, -0.278], [0.233, -0.215], [0.267, -0.106], [0.3, 0.042],
  [0.333, 0.203], [0.367, 0.363], [0.4, 0.513], [0.433, 0.636], [0.467, 0.725],
  [0.5, 0.792], [0.533, 0.787], [0.567, 0.768], [0.6, 0.727], [0.633, 0.661],
  [0.667, 0.587], [0.7, 0.5], [0.733, 0.41], [0.767, 0.325], [0.8, 0.245],
  [0.833, 0.173], [0.867, 0.114], [0.9, 0.065], [0.933, 0.035], [0.967, 0.012],
  [1, 0],
]);
export const COLOR_PLANES_SEP = smoothCurve([
  [0, 0], [0.067, 0.014], [0.1, 0.021], [0.133, 0.039], [0.167, 0.063],
  [0.2, 0.085], [0.233, 0.109], [0.267, 0.136], [0.3, 0.161], [0.333, 0.184],
  [0.367, 0.206], [0.4, 0.222], [0.433, 0.236], [0.5, 0.242], [0.567, 0.236],
  [0.6, 0.222], [0.633, 0.206], [0.667, 0.184], [0.7, 0.161], [0.733, 0.136],
  [0.767, 0.109], [0.8, 0.085], [0.833, 0.063], [0.867, 0.039], [0.9, 0.021],
  [0.933, 0.014], [1, 0],
]);

export function colorPlanesScene(direction: Direction, t: number, stage: Size): SceneMesh[] {
  const { width: w, height: h } = stage;
  const focal = COLOR_PLANES_FOCAL * w;
  const cam: Camera = { at: [0, 0, focal], yaw: 0, focal };
  const angle = COLOR_PLANES_ANGLE(t);
  const rad = (angle * Math.PI) / 180;
  const cos = Math.cos(rad), sin = Math.sin(rad);
  const z0 = COLOR_PLANES_Z(t) * w;
  const horizontal = direction === "right" || direction === "left";
  const sep = COLOR_PLANES_SEP(t) * (horizontal ? w : h);
  const sign = direction === "right" || direction === "down" ? 1 : -1;
  const incoming = t >= 0.5;
  const source: SceneMesh["source"] = incoming ? "incomingTint" : "outgoingTint";
  const planes: [number, [number, number, number]][] = [
    [-1, [1, 0, 0]],
    [0, [0, 1, 0]],
    [1, [0, 0, 1]],
  ];
  const meshes: SceneMesh[] = [];
  for (const [zSign, color] of planes) {
    const zl = zSign * sep;
    const q: Quad = horizontal
      ? {
          origin: [(-w / 2) * cos + sign * zl * sin, -h / 2, z0 + sign * (w / 2) * sin + zl * cos],
          across: [w * cos, 0, -sign * w * sin],
          down: [0, h, 0],
        }
      : {
          origin: [-w / 2, (-h / 2) * cos + sign * zl * sin, z0 + sign * (h / 2) * sin + zl * cos],
          across: [w, 0, 0],
          down: [0, h * cos, -sign * h * sin],
        };
    const look = (u: number, v: number): [number, number, number, number] => [
      incoming && horizontal ? 1 - u : u,
      incoming && !horizontal ? 1 - v : v,
      0,
      1,
    ];
    meshes.push({ source, color, additive: true, cols: 4, rows: 4, vertices: quadMesh(cam, stage, q, 4, 4, look) });
  }
  return meshes;
}

/** Переход, который рисуется сценой: сама сцена, доля пути до начала движения и имя для журнала. */
export interface GlTransition {
  scene: Scene;
  lead: number;
  name: string;
}

export function glScene(effect: TransitionEffect, stage: Size): GlTransition | null {
  switch (effect.type) {
    case "twist":
      return { scene: twistScene(effect.direction, effect.tilt, stage), lead: twistTiming(effect.tilt).start, name: "кручение" };
    case "reflection":
      return { scene: (t) => reflectionScene(effect.direction, t, stage), lead: 0, name: "отражение" };
    case "swoosh":
      return { scene: (t) => swooshScene(effect.direction, t, stage), lead: 0, name: "со свистом" };
    case "revolvingDoor":
      return { scene: (t) => doorScene(effect.direction, effect.bounce, t, stage), lead: 0, name: "дверь-вертушка" };
    case "iris":
      return { scene: (t) => irisScene(effect.inward, t, stage), lead: 0, name: "диафрагма" };
    case "droplet":
      return { scene: (t) => dropletScene(t, stage), lead: 0, name: "капля" };
    case "confetti": {
      const vertices = confettiBuffer();
      return { scene: (t) => confettiScene(effect.gravity, t, stage, vertices), lead: 0, name: "конфетти" };
    }
    case "pageFlip":
      return { scene: (t) => pageFlipScene(effect.direction, t, stage), lead: PAGE_FLIP_WAIT, name: "перелистывание" };
    case "blinds":
      return { scene: (t) => blindsScene(effect.direction, t, stage), lead: 0, name: "жалюзи" };
    case "flop":
      return { scene: (t) => flopScene(effect.direction, FLOP_PHASE(t), stage), lead: 0, name: "зеркальное отображение" };
    case "mosaic":
      return { scene: (t) => mosaicScene(effect.direction, t, stage), lead: 0, name: "мозаика" };
    case "colorPlanes":
      return { scene: (t) => colorPlanesScene(effect.direction, t, stage), lead: 0, name: "цветовые плоскости" };
    default:
      return null;
  }
}

/** Рисуется ли переход сценой WebGL (тогда картинки слайдов снимаются заранее). */
const SCENE_TYPES: ReadonlySet<TransitionEffect["type"]> = new Set(["twist", "reflection", "swoosh", "revolvingDoor", "iris", "droplet", "confetti", "pageFlip", "flop", "blinds", "mosaic", "colorPlanes"] as const);
export const drawnAsScene = (type: TransitionEffect["type"] | undefined) => !!type && SCENE_TYPES.has(type);
