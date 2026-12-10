import { describe, expect, it } from "vitest";

import { sceneAntialias } from "./sceneGl";
import { TWIST_VERTEX, twistIndices, twistMesh } from "./twistGl";

const stage = { width: 1920, height: 1080 };
const grid = { cols: 16, rows: 4 };

/** Вершина сетки (col, row): точка на экране в пикселях, глубина и затемнение. */
function vertex(m: Float32Array, col: number, row: number) {
  const i = (row * (grid.cols + 1) + col) * TWIST_VERTEX;
  const [x, y, z, w, u, v, shade] = m.slice(i, i + TWIST_VERTEX);
  return { px: stage.width / 2 + (x / w) * (stage.width / 2), py: stage.height / 2 - (y / w) * (stage.height / 2), depth: z / w, u, v, shade };
}

describe("«Кручение» сеткой", () => {
  it("в начале лента лежит плоско: каждая вершина на своём месте слайда, без тени", () => {
    const m = twistMesh("left", 3.3, 0, stage, grid);
    for (const [col, row] of [[0, 0], [5, 2], [16, 4]]) {
      const p = vertex(m, col, row);
      expect(p.px).toBeCloseTo((col / grid.cols) * 1920, 3);
      expect(p.py).toBeCloseTo((row / grid.rows) * 1080, 3);
      expect(p.u).toBeCloseTo(col / grid.cols, 6);
      expect(p.v).toBeCloseTo(row / grid.rows, 6);
      expect(p.shade).toBeCloseTo(0, 6);
    }
  });

  it("в конце лента перевёрнута: верх слайда внизу экрана, оборот смотрит на зрителя", () => {
    const m = twistMesh("right", 3.3, 1, stage, grid);
    const p = vertex(m, 3, 1);
    expect(p.px).toBeCloseTo((3 / 16) * 1920, 2);
    expect(p.py).toBeCloseTo(1080 - (1 / 4) * 1080, 2);
    expect(p.shade).toBeCloseTo(0, 6);
  });

  it("в середине пути: ближний к началу край уже повернулся, дальний ещё нет; столбец сетки — прямая", () => {
    const m = twistMesh("left", 3.3, 0.45, stage, grid);
    // «Влево»: первым крутится правый край.
    const right = vertex(m, 16, 0), left = vertex(m, 0, 0);
    expect(right.py).toBeGreaterThan(left.py);
    // Точки одного столбца лежат на одной прямой (поворот вокруг горизонтали — прямая остаётся прямой).
    const col = [0, 1, 2, 3, 4].map((r) => vertex(m, 8, r));
    const k = (col[4].px - col[0].px) / (col[4].py - col[0].py);
    for (const p of col) expect(p.px - col[0].px).toBeCloseTo(k * (p.py - col[0].py), 2);
    // Ребро ленты темнее лица.
    expect(Math.max(...[...Array(17)].map((_, c) => vertex(m, c, 0).shade))).toBeGreaterThan(0.3);
  });

  it("ближняя к зрителю половина ленты ближе по глубине", () => {
    const m = twistMesh("left", 3.3, 0.45, stage, grid);
    // В столбце, повёрнутом на угол между 0 и 180, нижний край выходит к зрителю.
    const c = [...Array(17).keys()].find((col) => {
      const a = vertex(m, col, 0), b = vertex(m, col, 4);
      return Math.abs(a.depth - b.depth) > 0.05;
    })!;
    expect(vertex(m, c, 4).depth).toBeLessThan(vertex(m, c, 0).depth);
  });

  it("сетка из треугольников покрывает каждую клетку двумя треугольниками", () => {
    const ix = twistIndices(grid);
    expect(ix.length).toBe(grid.cols * grid.rows * 6);
    expect(Math.max(...ix)).toBe((grid.cols + 1) * (grid.rows + 1) - 1);
  });

  it("«Наклон» не числом не даёт NaN", () => {
    const m = twistMesh("left", Number.NaN, 0.5, stage, grid);
    expect(m.every(Number.isFinite)).toBe(true);
  });
});

describe("Сглаживание холста сцены", () => {
  it("на обычном экране — сглаживание видеокартой; на ретине во весь экран — без него: там ступенька края в полпикселя, а буферы сглаживания — сотни мегабайт", () => {
    expect(sceneAntialias({ width: 1920, height: 1080 }, 1)).toBe(true);
    expect(sceneAntialias({ width: 1440, height: 900 }, 2)).toBe(false);
    expect(sceneAntialias({ width: 2240, height: 1260 }, 2)).toBe(false);
    expect(sceneAntialias({ width: 480, height: 270 }, 2)).toBe(true);
  });
});
