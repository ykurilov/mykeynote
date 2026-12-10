import { describe, expect, it } from "vitest";

import type { Frame } from "../../bindings/Frame";
import {
  deleteNode,
  ellipsePoints,
  insertNodeAt,
  isSmooth as isSmoothNode,
  moveNode,
  nearestSegment,
  pathFromShape,
  setNodeKind,
  showsAsRound,
  shapeFromPath,
  type PenPath,
} from "./penPath";

const frame = (x: number, y: number, width: number, height: number, rotation = 0): Frame => ({ x, y, width, height, rotation });
const close = (a: number, b: number) => expect(a).toBeCloseTo(b, 4);

describe("контур пера", () => {
  it("открытый ломаный контур → рамка по точкам и путь в долях рамки", () => {
    const path: PenPath = { closed: false, nodes: [{ x: 100, y: 100 }, { x: 300, y: 200 }, { x: 500, y: 100 }] };
    const s = shapeFromPath(path, 0, null)!;
    expect(s.frame).toEqual(frame(100, 100, 400, 100));
    expect(s.d).toBe("M0 0L0.5 1L1 0");
  });

  it("замкнутый контур кончается Z, кривые — C с ручками", () => {
    const path: PenPath = {
      closed: true,
      nodes: [
        { x: 0, y: 0, out: { x: 50, y: -50 } },
        { x: 100, y: 0, in: { x: 50, y: -50 } },
        { x: 50, y: 100 },
      ],
    };
    const s = shapeFromPath(path, 0, null)!;
    // Кривая поднимается выше точек: рамка учитывает её.
    expect(s.frame.y).toBeLessThan(0);
    expect(s.d.endsWith("Z")).toBe(true);
    expect(s.d).toMatch(/^M0 [\d.]+C/);
  });

  it("меньше двух точек — фигуры нет", () => {
    expect(shapeFromPath({ closed: false, nodes: [{ x: 1, y: 1 }] }, 0, null)).toBeNull();
  });

  it("путь фигуры читается обратно в точки слайда", () => {
    const [p] = pathFromShape(frame(100, 100, 400, 100), "M0 0L0.5 1L1 0Z");
    expect(p.closed).toBe(true);
    expect(p.nodes).toEqual([{ x: 100, y: 100 }, { x: 300, y: 200 }, { x: 500, y: 100 }]);
  });

  it("кривые пути становятся ручками соседних точек", () => {
    const [p] = pathFromShape(frame(0, 0, 100, 100), "M0 1C0 0 1 0 1 1");
    expect(p.nodes[0]).toEqual({ x: 0, y: 100, out: { x: 0, y: 0 } });
    expect(p.nodes[1]).toEqual({ x: 100, y: 100, in: { x: 100, y: 0 } });
  });

  it("квадратичная кривая переводится в кубическую с той же формой", () => {
    const [p] = pathFromShape(frame(0, 0, 90, 90), "M0 1Q0.5 0 1 1");
    close(p.nodes[0].out!.x, 30);
    close(p.nodes[0].out!.y, 30);
    close(p.nodes[1].in!.x, 60);
  });

  it("правка повёрнутой фигуры: точки в осях рамки, центр поворота сохраняется", () => {
    const f = frame(100, 100, 200, 100, 90);
    const [p] = pathFromShape(f, "M0 0L1 0L1 1L0 1Z");
    const back = shapeFromPath(p, 90, f)!;
    close(back.frame.x, 100);
    close(back.frame.y, 100);
    expect(back.frame.rotation).toBe(90);
    // Точку сдвинули вправо на 100 в осях рамки — рамка шире, центр съехал вдоль оси рамки.
    const moved: PenPath = { ...p, nodes: p.nodes.map((n, i) => (i === 1 || i === 2 ? { ...n, x: n.x + 100 } : n)) };
    const wider = shapeFromPath(moved, 90, f)!;
    close(wider.frame.width, 300);
    // Ось рамки при 90° смотрит вниз: центр сместился вниз на 50.
    close(wider.frame.x + wider.frame.width / 2, 200);
    close(wider.frame.y + wider.frame.height / 2, 200);
  });

  it("новая точка на отрезке делит его, форма та же", () => {
    const path: PenPath = { closed: false, nodes: [{ x: 0, y: 0 }, { x: 100, y: 0 }] };
    const hit = nearestSegment(path, { x: 40, y: 3 }, 5)!;
    expect(hit.index).toBe(0);
    close(hit.t, 0.4);
    const split = insertNodeAt(path, hit.index, hit.t);
    expect(split.nodes.map((n) => [Math.round(n.x), Math.round(n.y)])).toEqual([[0, 0], [40, 0], [100, 0]]);
    expect(nearestSegment(path, { x: 40, y: 30 }, 5)).toBeNull();
  });

  it("деление кривой сохраняет её форму (де Кастельжо)", () => {
    const path: PenPath = { closed: false, nodes: [{ x: 0, y: 0, out: { x: 0, y: 100 } }, { x: 100, y: 0, in: { x: 100, y: 100 } }] };
    const split = insertNodeAt(path, 0, 0.5);
    close(split.nodes[1].x, 50);
    close(split.nodes[1].y, 75);
    close(split.nodes[0].out!.y, 50);
    close(split.nodes[2].in!.y, 50);
  });

  it("у замкнутого контура последний отрезок ведёт к первой точке", () => {
    const path: PenPath = { closed: true, nodes: [{ x: 0, y: 0 }, { x: 100, y: 0 }, { x: 100, y: 100 }] };
    expect(nearestSegment(path, { x: 50, y: 52 }, 5)?.index).toBe(2);
  });

  it("удаление точки; у фигуры остаётся хотя бы две", () => {
    const path: PenPath = { closed: false, nodes: [{ x: 0, y: 0 }, { x: 50, y: 50 }, { x: 100, y: 0 }] };
    expect(deleteNode(path, 1).nodes).toEqual([{ x: 0, y: 0 }, { x: 100, y: 0 }]);
    expect(deleteNode(deleteNode(path, 1), 0).nodes).toHaveLength(2);
  });

  it("острая вершина без ручек, округлая — ручки по соседям, вдоль их направления", () => {
    const path: PenPath = { closed: false, nodes: [{ x: 0, y: 100 }, { x: 100, y: 0, in: { x: 90, y: -10 }, out: { x: 110, y: -10 } }, { x: 200, y: 100 }] };
    expect(setNodeKind(path, 1, "sharp").nodes[1]).toEqual({ x: 100, y: 0 });
    const round = setNodeKind(path, 1, "round").nodes[1];
    // Ручки параллельны линии между соседями (горизонтально) и смотрят к ним.
    close(round.in!.y, 0);
    close(round.out!.y, 0);
    expect(round.in!.x).toBeLessThan(100);
    expect(round.out!.x).toBeGreaterThan(100);
  });

  it("округлая вершина — как у Keynote: ручка к короткой стороне круче, у вытянутой — хвост соседа", () => {
    // Кадры Keynote: прямоугольники 300×200 … 600×100 со скруглённым нижним правым углом.
    // До 1,5:1 — ручка к длинной 1,3·длинная²/(сумма длин), хвоста нет; от 3:1 — 1,02·… и хвост
    // острого соседа на длинной стороне 0,21·(длинная − 0,64·короткая); между ними — переход.
    const rounded = (w: number, h: number) =>
      setNodeKind({ closed: true, nodes: [{ x: 0, y: 0 }, { x: w, y: 0 }, { x: w, y: h }, { x: 0, y: h }] }, 2, "round").nodes;
    const rel = (p: { x: number; y: number }, w: number, h: number) => ({ x: p.x - w, y: p.y - h });
    const a = rounded(300, 200);
    // Те же числа, что в Rust-тесте pen_points.rs ("1.2311 0.48 1 1C0.4712 1.8601" в долях рамки).
    const ai = rel(a[2].in!, 300, 200), ao = rel(a[2].out!, 300, 200);
    expect(ai.x).toBeCloseTo(69.34, 1);
    expect(ai.y).toBeCloseTo(-104.0, 1);
    expect(Math.hypot(ai.x, ai.y)).toBeCloseTo(125, 2);
    expect(ao.x).toBeCloseTo(-158.63, 1);
    expect(ao.y).toBeCloseTo(172.03, 1);
    close(Math.hypot(ao.x, ao.y), (1.3 * 300 * 300) / 500);
    expect(a[3].in ?? a[3].out ?? a[1].in ?? a[1].out).toBeUndefined();
    // 400×120: хвост левого нижнего угла ≈ 67,9 пт вниз, по продолжению левой стороны.
    const c = rounded(400, 120);
    expect(c[3].out).toBeUndefined();
    close(c[3].in!.x, 0);
    close(c[3].in!.y, 120 + 0.21 * (400 - 0.64 * 120));
    close(Math.hypot(c[2].out!.x - 400, c[2].out!.y - 120), (1.02 * 400 * 400) / 520);
    // 120×400 — зеркально: хвост у верхнего правого угла, вправо по продолжению верхней стороны.
    const b = rounded(120, 400);
    close(b[1].out!.x, 120 + 0.21 * (400 - 0.64 * 120));
    close(b[1].out!.y, 0);
    // 450×200 (2,25:1) — посередине перехода: хвост вдвое короче.
    close(rounded(450, 200)[3].in!.y, 200 + 0.105 * (450 - 0.64 * 200));
  });

  it("хвост соседа уходит вместе с округлостью и показан острой точкой", () => {
    const rect: PenPath = { closed: true, nodes: [{ x: 0, y: 0 }, { x: 400, y: 0 }, { x: 400, y: 120 }, { x: 0, y: 120 }] };
    const round = setNodeKind(rect, 2, "round");
    expect(showsAsRound(round, 2)).toBe(true);
    expect(showsAsRound(round, 3)).toBe(false);
    const sharp = setNodeKind(round, 2, "sharp");
    expect(sharp.nodes).toEqual(rect.nodes);
    // Сдвиг соседа пересчитывает хвост от его нового места.
    const moved = moveNode(round, 0, { x: 0, y: -40 });
    close(moved.nodes[3].in!.x, 0);
    expect(moved.nodes[3].in!.y).toBeGreaterThan(120);
  });

  it("правка эллипса начинается с четырёх точек по диагоналям, форма та же", () => {
    const [p] = ellipsePoints(frame(100, 50, 200, 100));
    expect(p.closed).toBe(true);
    expect(p.nodes).toHaveLength(4);
    const s = Math.SQRT1_2;
    close(p.nodes[0].x, 200 + 100 * s);
    close(p.nodes[0].y, 100 + 50 * s);
    // Середина дуги между первой и второй точкой — низ эллипса.
    const shape = shapeFromPath(p, 0, null)!;
    expect(shape.frame.x).toBeCloseTo(100, 2);
    expect(shape.frame.y).toBeCloseTo(50, 2);
    expect(shape.frame.width).toBeCloseTo(200, 1);
    expect(shape.frame.height).toBeCloseTo(100, 1);
    for (const n of p.nodes) expect(isSmoothNode(n)).toBe(true);
  });

  it("точка двигается с ручками", () => {
    const path: PenPath = { closed: false, nodes: [{ x: 0, y: 0 }, { x: 100, y: 0, in: { x: 80, y: 0 }, out: { x: 140, y: 0 } }] };
    expect(moveNode(path, 1, { x: 110, y: 10 }).nodes[1]).toEqual({ x: 110, y: 10, in: { x: 90, y: 10 }, out: { x: 150, y: 10 } });
  });

  it("сдвиг соседа округлой вершины пересчитывает её ручки, как Keynote", () => {
    const rect: PenPath = { closed: true, nodes: [{ x: 0, y: 0 }, { x: 300, y: 0 }, { x: 300, y: 200 }, { x: 0, y: 200 }] };
    const round = setNodeKind(rect, 2, "round");
    const moved = moveNode(round, 1, { x: 300, y: -80 });
    expect(moved.nodes[2]).toEqual(setNodeKind({ ...round, nodes: round.nodes.map((n, i) => (i === 1 ? { x: 300, y: -80 } : n)) }, 2, "round").nodes[2]);
    // Сама округлая вершина после сдвига — тоже по правилу.
    const self = moveNode(round, 2, { x: 340, y: 220 });
    expect(self.nodes[2]).toEqual(setNodeKind({ ...round, nodes: round.nodes.map((n, i) => (i === 2 ? { x: 340, y: 220 } : n)) }, 2, "round").nodes[2]);
  });

  it("гладкие точки не по правилу (эллипс) при сдвиге соседа не меняются", () => {
    const [ell] = ellipsePoints(frame(0, 0, 200, 100));
    const moved = moveNode(ell, 0, { x: 190, y: 95 });
    expect(moved.nodes[1]).toEqual(ell.nodes[1]);
    expect(moved.nodes[3]).toEqual(ell.nodes[3]);
  });

  it("ручки, поставленные не правилом (вручную, из PPTX), при сдвиге соседа остаются", () => {
    const custom = { x: 300, y: 200, in: { x: 330, y: 120 }, out: { x: 250, y: 260 } };
    const path: PenPath = { closed: true, nodes: [{ x: 0, y: 0 }, { x: 300, y: 0 }, custom, { x: 0, y: 200 }] };
    const moved = moveNode(path, 1, { x: 300, y: -80 });
    expect(moved.nodes[2]).toEqual(custom);
  });
});
