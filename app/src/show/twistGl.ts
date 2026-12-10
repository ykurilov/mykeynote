// «Кручение» на WebGL: лента слайда — частая сетка, каждая её вершина поворачивается на свой угол вокруг горизонтали.
// Кусками страницы (CSS) такую скрученную поверхность не нарисовать без излома кромки; сетке хватает мелких клеток.

import type { Direction } from "../bindings/Direction";
import { twistAngle, twistTiming } from "./effects";
import { gridIndices, releaseSceneGl, SCENE_VERTEX, sceneGlAvailable, sceneView, type Scene, type SceneView } from "./sceneGl";

type Size = { width: number; height: number };

/** Чисел на вершину — как у любой сетки сцены: положение (x, y, z, w), точка картинки (u, v), затемнение, непрозрачность. */
export const TWIST_VERTEX = SCENE_VERTEX;
/** Клеток сетки: угол меняется только поперёк ленты, поэтому столбцов много, а строк хватает немногих. */
export const TWIST_GRID = { cols: 160, rows: 24 };
/** Глубина перспективы — та же, что у кусков (`effects.ts`). */
const PERSPECTIVE = 2500;

/** Вершины ленты на доле пути `t`. Видеокарта сама делит x, y, z на w: так картинка внутри клетки ложится с честной перспективой. */
export function twistMesh(direction: Direction, tilt: number, t: number, stage: Size, grid = TWIST_GRID): Float32Array {
  const { width: w, height: h } = stage;
  const timing = twistTiming(tilt);
  const out = new Float32Array((grid.cols + 1) * (grid.rows + 1) * TWIST_VERTEX);
  for (let c = 0; c <= grid.cols; c++) {
    const u = c / grid.cols;
    const a = (twistAngle(u, t, direction, timing) * Math.PI) / 180;
    const cos = Math.cos(a), sin = Math.sin(a);
    const shade = 0.55 * (1 - Math.abs(cos));
    for (let r = 0; r <= grid.rows; r++) {
      const v = r / grid.rows;
      const dy = (v - 0.5) * h;
      const y = h / 2 + dy * cos, z = dy * sin;
      const i = (r * (grid.cols + 1) + c) * TWIST_VERTEX;
      out[i] = (u * w - w / 2) / (w / 2);
      out[i + 1] = -(y - h / 2) / (h / 2);
      out[i + 2] = -z / PERSPECTIVE;
      out[i + 3] = (PERSPECTIVE - z) / PERSPECTIVE;
      out[i + 4] = u;
      out[i + 5] = v;
      out[i + 6] = shade;
      out[i + 7] = 1;
    }
  }
  return out;
}

/** Две треугольника на клетку. */
export function twistIndices(grid = TWIST_GRID): Uint16Array {
  return gridIndices(grid.cols, grid.rows);
}

/** Отпустить контекст WebGL (выход из показа). */
export const releaseTwistGl = releaseSceneGl;

/** Есть ли WebGL для «Кручения»: проверить до того, как снимать слайды в картинки. */
export const twistGlAvailable = sceneGlAvailable;

export type TwistView = SceneView;

/** Сцена «Кручения»: одна двусторонняя лента. */
export function twistScene(direction: Direction, tilt: number, stage: Size): Scene {
  return (t) => [{ source: "twoSided", vertices: twistMesh(direction, tilt, t, stage), cols: TWIST_GRID.cols, rows: TWIST_GRID.rows }];
}

/**
 * Холст «Кручения» поверх `host`: `outgoing` и `incoming` — картинки слайдов размером `size × scale`.
 * `null` — WebGL недоступен или картинку не загрузить: тогда переход идёт кусками.
 */
export function twistView(
  host: HTMLElement,
  outgoing: TexImageSource,
  incoming: TexImageSource,
  direction: Direction,
  tilt: number,
  size: Size,
  scale: number,
  onLost?: () => void,
): TwistView | null {
  return sceneView(host, outgoing, incoming, twistScene(direction, tilt, { width: size.width, height: size.height }), size, scale, onLost);
}
