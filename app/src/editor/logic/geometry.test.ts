import { describe, expect, it } from "vitest";

import {
  bendFromPoint,
  elbowEndpoints,
  elbowFromEndpoints,
  elbowSvgPath,
  curveMidpoint,
  curveSvgPath,
  frameBounds,
  handlePoints,
  resizeHandlesOnScreen,
  lineEndpoints,
  lineFrameFromEndpoints,
  pointInFrame,
  rectsIntersect,
  resizeFrame,
  rotationByHandle,
} from "./geometry";

const f = (
  x: number,
  y: number,
  width: number,
  height: number,
  rotation = 0,
) => ({ x, y, width, height, rotation });
const close = (a: number, b: number) => expect(a).toBeCloseTo(b, 6);

describe("рамка объекта", () => {
  it("габариты повёрнутой рамки шире исходной", () => {
    const b = frameBounds(f(0, 0, 100, 100, 45));
    close(b.width, Math.SQRT2 * 100);
    close(b.x + b.width / 2, 50);
  });

  it("попадание точки учитывает поворот", () => {
    const thin = f(0, 45, 100, 10, 90); // вертикальная палка с центром (50, 50)
    expect(pointInFrame({ x: 50, y: 5 }, thin)).toBe(true);
    expect(pointInFrame({ x: 5, y: 50 }, thin)).toBe(false);
    expect(pointInFrame({ x: 5, y: 50 }, f(0, 45, 100, 10))).toBe(true);
  });

  it("допуск попадания расширяет тонкую рамку", () => {
    const line = f(0, 50, 100, 0);
    expect(pointInFrame({ x: 50, y: 54 }, line)).toBe(false);
    expect(pointInFrame({ x: 50, y: 54 }, line, 6)).toBe(true);
  });

  it("пересечение прямоугольников", () => {
    expect(
      rectsIntersect(
        { x: 0, y: 0, width: 10, height: 10 },
        { x: 5, y: 5, width: 10, height: 10 },
      ),
    ).toBe(true);
    expect(
      rectsIntersect(
        { x: 0, y: 0, width: 10, height: 10 },
        { x: 11, y: 0, width: 10, height: 10 },
      ),
    ).toBe(false);
  });

  it("ручки стоят по углам и серединам сторон", () => {
    const h = handlePoints(f(10, 20, 100, 50));
    expect(h.nw).toEqual({ x: 10, y: 20 });
    expect(h.se).toEqual({ x: 110, y: 70 });
    expect(h.n).toEqual({ x: 60, y: 20 });
    expect(h.w).toEqual({ x: 10, y: 45 });
  });
});

describe("изменение размера за ручку", () => {
  it("правый нижний угол двигается за мышью, левый верхний стоит", () => {
    expect(
      resizeFrame(f(10, 10, 100, 100), "se", { x: 160, y: 130 }, {}),
    ).toEqual(f(10, 10, 150, 120));
  });

  it("левая ручка меняет только ширину", () => {
    expect(resizeFrame(f(10, 10, 100, 100), "w", { x: 0, y: 999 }, {})).toEqual(
      f(0, 10, 110, 100),
    );
  });

  it("с Shift угол сохраняет пропорции", () => {
    const r = resizeFrame(
      f(0, 0, 200, 100),
      "se",
      { x: 400, y: 120 },
      { keepAspect: true },
    );
    close(r.width / r.height, 2);
    close(r.width, 400);
  });

  // Замер k87: правая ручка с «Сохранять пропорции» — 200×200 → 250×250, высота растёт поровну от середины.
  it("с пропорциями боковая ручка меняет и другую сторону, от её середины", () => {
    expect(resizeFrame(f(700, 600, 200, 200), "e", { x: 950, y: 0 }, { keepAspect: true })).toEqual(f(700, 575, 250, 250));
    expect(resizeFrame(f(100, 100, 200, 100), "n", { x: 0, y: 50 }, { keepAspect: true })).toEqual(f(50, 50, 300, 150));
  });

  it("с Option рамка растёт от центра", () => {
    const r = resizeFrame(
      f(100, 100, 100, 100),
      "e",
      { x: 220, y: 150 },
      { fromCenter: true },
    );
    expect(r).toEqual(f(80, 100, 140, 100));
  });

  it("не даёт рамке вывернуться наизнанку", () => {
    const r = resizeFrame(
      f(100, 100, 100, 100),
      "e",
      { x: 0, y: 150 },
      { minSize: 4 },
    );
    expect(r.width).toBe(4);
    expect(r.x).toBe(100);
  });

  it("у повёрнутой рамки противоположный угол остаётся на месте", () => {
    const start = f(0, 0, 100, 50, 30);
    const anchorBefore = handlePoints(start).nw;
    const seBefore = handlePoints(start).se;
    const r = resizeFrame(
      start,
      "se",
      { x: seBefore.x + 20, y: seBefore.y + 10 },
      {},
    );
    const anchorAfter = handlePoints(r).nw;
    close(anchorAfter.x, anchorBefore.x);
    close(anchorAfter.y, anchorBefore.y);
    expect(r.rotation).toBe(30);
  });
});

describe("поворот", () => {
  it("⌘ + ручка: объект поворачивается на угол, пройденный ручкой вокруг центра", () => {
    const frame = f(0, 0, 100, 100, 10);
    // Взяли правую середину (90° от верха) и увели вниз под центр (180°): +90°.
    close(rotationByHandle(frame, { x: 100, y: 50 }, { x: 50, y: 300 }, false), 100);
    // Не сдвинули мышь — угол прежний, рывка нет.
    close(rotationByHandle(frame, { x: 100, y: 0 }, { x: 100, y: 0 }, false), 10);
  });

  it("⌘ + ручка с Shift: итоговый угол кратен 15°", () => {
    expect(rotationByHandle(f(0, 0, 100, 100, 10), { x: 100, y: 50 }, { x: 50, y: 300 }, true)).toBe(105);
  });
});

describe("линия за концы", () => {
  it("рамка линии по двум концам: центр посередине, длина и угол", () => {
    const r = lineFrameFromEndpoints({ x: 0, y: 0 }, { x: 100, y: 100 }, 40);
    close(r.width, Math.SQRT2 * 100);
    close(r.rotation, 45);
    close(r.x + r.width / 2, 50);
    close(r.y + r.height / 2, 50);
    expect(r.height).toBe(40);
  });

  it("концы линии — середины левой и правой сторон", () => {
    const ends = lineEndpoints(
      lineFrameFromEndpoints({ x: 10, y: 50 }, { x: 10, y: 150 }, 20),
    );
    close(ends.start.x, 10);
    close(ends.start.y, 50);
    close(ends.end.y, 150);
  });
});

describe("кривая линия", () => {
  it("середина кривой — над серединой хорды на величину изгиба", () => {
    const m = curveMidpoint(f(100, 90, 200, 20), 40);
    close(m.x, 200);
    close(m.y, 60);
  });

  it("у повёрнутой линии «вверх» поворачивается вместе с ней", () => {
    // Линия сверху вниз (поворот 90°): «вверх» линии смотрит вправо.
    const m = curveMidpoint(f(100, 90, 200, 20, 90), 40);
    close(m.x, 240);
    close(m.y, 100);
  });

  it("изгиб по точке — её сдвиг поперёк хорды, вдоль хорды не важен", () => {
    close(bendFromPoint(f(100, 90, 200, 20), { x: 150, y: 30 }), 70);
    close(bendFromPoint(f(100, 90, 200, 20, 90), { x: 160, y: 0 }), -40);
  });

  it("путь кривой проходит концы хорды с опорой вдвое дальше середины", () => {
    expect(curveSvgPath(f(100, 90, 200, 20), 40, 1)).toBe("M100 100Q200 20 300 100");
    expect(curveSvgPath(f(100, 90, 200, 20), 40, 0.5)).toBe("M50 50Q100 10 150 50");
  });
});

describe("угловая линия", () => {
  const e = { startRight: false, startBottom: false, vertical: true, middle: 0.5 };
  const f = { x: 100, y: 100, width: 200, height: 100, rotation: 0 };
  it("концы — в противоположных углах рамки", () => {
    expect(elbowEndpoints(f, e)).toEqual({ start: { x: 100, y: 100 }, end: { x: 300, y: 200 } });
    expect(elbowEndpoints(f, { ...e, startRight: true })).toEqual({ start: { x: 300, y: 100 }, end: { x: 100, y: 200 } });
  });
  it("конец потянули — рамка по двум концам, угол начала по их положению, путь прежний", () => {
    const moved = elbowFromEndpoints({ x: 300, y: 100 }, { x: 50, y: 400 }, e);
    expect(moved.frame).toEqual({ x: 50, y: 100, width: 250, height: 300, rotation: 0 });
    expect(moved.elbow).toEqual({ ...e, startRight: true });
  });
  it("путь в пикселях окна — ломаная через повороты", () => {
    expect(elbowSvgPath(f, e, 2)).toBe("M200 200L200 300L600 300L600 400");
  });
  it("обход через точку прохода — вершины пути в долях рамки; концы — первая и последняя", () => {
    const routed = { ...e, via: [200, 200] as [number, number], route: [[0, 0], [0.5, 0], [0.5, 1], [1, 1], [1, 0.5]] as [number, number][] };
    expect(elbowSvgPath(f, routed, 1)).toBe("M100 100L200 100L200 200L300 200L300 150");
    expect(elbowEndpoints(f, routed)).toEqual({ start: { x: 100, y: 100 }, end: { x: 300, y: 150 } });
    // Конец потянули — линия снова из трёх отрезков, без обхода.
    const moved = elbowFromEndpoints({ x: 100, y: 100 }, { x: 300, y: 300 }, routed);
    expect(moved.elbow.route).toBeUndefined();
    expect(moved.elbow.via).toBeUndefined();
  });
});

describe("ручки рамки на экране, как у Keynote 14.5", () => {
  // Замер в K: прямоугольник шириной 29 pt на экране, высота 13,9 pt — боковых
  // средних ручек нет, 14,1 pt — есть; верхняя и нижняя средние остаются.
  it("у низкого блока прячутся только боковые средние ручки", () => {
    expect(resizeHandlesOnScreen(29, 13.9)).toEqual(["nw", "n", "ne", "se", "s", "sw"]);
  });
  it("с высоты 14 pt все восемь ручек", () => {
    expect(resizeHandlesOnScreen(29, 14.1)).toHaveLength(8);
    // подзаголовок колоды агента при подгонке: 499 × 23 pt
    expect(resizeHandlesOnScreen(499, 23)).toHaveLength(8);
  });
  it("у узкого блока прячутся верхняя и нижняя средние", () => {
    expect(resizeHandlesOnScreen(13.9, 29)).toEqual(["nw", "ne", "e", "se", "sw", "w"]);
  });
  it("у крошечного блока только углы", () => {
    expect(resizeHandlesOnScreen(10, 10)).toEqual(["nw", "ne", "se", "sw"]);
  });
});
