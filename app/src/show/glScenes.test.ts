import { describe, expect, it } from "vitest";

import { FLOP_TURN, flopPerspective, flopPose } from "./effects";
import { COLOR_PLANES_ANGLE, COLOR_PLANES_SEP, COLOR_PLANES_Z, FLOP_PHASE, MOSAIC_CFG, SWOOSH_PHASE, blindsScene, colorPlanesScene, doorScene, drawnAsScene, flopLift, flopScene, glScene, mosaicScene, mosaicTileAngle, reflectionScene, swooshScene } from "./glScenes";
import { SCENE_VERTEX, type SceneMesh } from "./sceneGl";

const stage = { width: 1920, height: 1080 };

/** Вершина сетки (col, row) на экране в пикселях сцены; `ahead` — перед камерой. */
function vertex(m: SceneMesh, col: number, row: number) {
  const i = (row * (m.cols + 1) + col) * SCENE_VERTEX;
  const [x, y, z, w, u, v, shade, alpha] = m.vertices.slice(i, i + SCENE_VERTEX);
  return { px: stage.width / 2 + (x / w) * (stage.width / 2), py: stage.height / 2 - (y / w) * (stage.height / 2), depth: z / w, ahead: w > 0, u, v, shade, alpha };
}
const corners = (m: SceneMesh) => [vertex(m, 0, 0), vertex(m, m.cols, 0), vertex(m, 0, m.rows), vertex(m, m.cols, m.rows)];
const wall = (meshes: SceneMesh[], source: SceneMesh["source"], mirrored = false) => meshes.find((m) => m.source === source && !!m.mirror === mirrored)!;

describe("«Отражение» на WebGL (кадры K108): камера в комнате из двух стен-слайдов", () => {
  it("в начале старая стена — ровно экран, без тени; в конце — новая", () => {
    const start = reflectionScene("left", 0, stage);
    const [tl, tr, bl, br] = corners(wall(start, "outgoing"));
    expect([tl.px, tl.py, tr.px, br.py, bl.px]).toEqual([0, 0, 1920, 1080, 0].map((n) => expect.closeTo(n, 3)));
    expect(tl.shade).toBeCloseTo(0, 6);
    const end = reflectionScene("left", 1, stage);
    const [a, b, , d] = corners(wall(end, "incoming"));
    expect([a.px, a.py, b.px, d.py]).toEqual([0, 0, 1920, 1080].map((n) => expect.closeTo(n, 3)));
    expect(a.shade).toBeCloseTo(0, 6);
  });

  it("«Слева»: новая стена слева, угол между стенами проходит экран слева направо (как в K108)", () => {
    // Угол — общая кромка стен: правый край новой (u = 1) и левый край старой (u = 0).
    const cornerX = (t: number) => vertex(wall(reflectionScene("left", t, stage), "outgoing"), 0, 0).px;
    expect(cornerX(0.1)).toBeCloseTo(210, -2);
    expect(cornerX(0.3)).toBeCloseTo(666, -2);
    expect(cornerX(0.5)).toBeCloseTo(1044, -2);
    expect(cornerX(0.8)).toBeCloseTo(1734, -2);
    const s = reflectionScene("left", 0.5, stage);
    expect(vertex(wall(s, "incoming"), wall(s, "incoming").cols, 0).px).toBeCloseTo(vertex(wall(s, "outgoing"), 0, 0).px, 3);
    // «Справа» — зеркально.
    expect(vertex(wall(reflectionScene("right", 0.3, stage), "outgoing"), wall(reflectionScene("right", 0.3, stage), "outgoing").cols, 0).px).toBeCloseTo(1920 - 666, -2);
  });

  it("к середине камера отъезжает: угол стен ниже экрана на треть (K108: 687 из 1080)", () => {
    const s = reflectionScene("left", 0.5, stage);
    const top = vertex(wall(s, "outgoing"), 0, 0), bottom = vertex(wall(s, "outgoing"), 0, wall(s, "outgoing").rows);
    expect(bottom.py - top.py).toBeGreaterThan(650);
    expect(bottom.py - top.py).toBeLessThan(720);
  });

  it("перспектива слабая, как у Keynote: верх стен у краёв экрана на 50 % — y ≈ 102 слева и ≈ 85 справа (потолок — узкая полоса)", () => {
    const s = reflectionScene("left", 0.5, stage);
    /** y верхней кромки стены на экране в точке x: кромка — прямая между соседними вершинами верхнего ряда. */
    const topAt = (m: SceneMesh, x: number) => {
      const row = Array.from({ length: m.cols + 1 }, (_, c) => vertex(m, c, 0)).filter((v) => v.ahead).sort((p, q) => p.px - q.px);
      const i = row.findIndex((v) => v.px >= x);
      const [p, q] = i <= 0 ? [row[0], row[1]] : [row[i - 1], row[i]];
      return p.py + ((q.py - p.py) * (x - p.px)) / (q.px - p.px);
    };
    expect(topAt(wall(s, "incoming"), 0)).toBeCloseTo(102, -1.3);
    expect(topAt(wall(s, "outgoing"), 1919)).toBeCloseTo(85, -1.3);
  });

  it("свет стены по углу к взгляду: на 30 % старая светлее новой, на 65 % наоборот (K108: 218/150, 139/226)", () => {
    const light = (t: number, source: SceneMesh["source"]) => 255 * (1 - vertex(wall(reflectionScene("left", t, stage), source), 1, 1).shade);
    expect(light(0.3, "outgoing")).toBeCloseTo(218, -0.7);
    expect(light(0.3, "incoming")).toBeCloseTo(150, -0.7);
    expect(light(0.65, "outgoing")).toBeCloseTo(139, -0.7);
    expect(light(0.65, "incoming")).toBeCloseTo(226, -0.7);
  });

  it("пол — отражение стен: под стеной, вдвое темнее у стыка и гаснет книзу", () => {
    const s = reflectionScene("left", 0.5, stage);
    const w = wall(s, "outgoing"), m = wall(s, "outgoing", true);
    // Верх отражения — у стыка стены с полом; картинка в нём перевёрнута.
    expect(vertex(m, 3, 0).px).toBeCloseTo(vertex(w, 3, w.rows).px, 3);
    expect(vertex(m, 3, 0).py).toBeCloseTo(vertex(w, 3, w.rows).py, 3);
    expect(vertex(m, 3, 0).v).toBeCloseTo(1, 6);
    const wallLight = 1 - vertex(w, 3, w.rows).shade, nearLight = 1 - vertex(m, 3, 0).shade, farLight = 1 - vertex(m, 3, 2).shade;
    expect(nearLight / wallLight).toBeGreaterThan(0.38);
    expect(nearLight / wallLight).toBeLessThan(0.5);
    expect(farLight).toBeLessThan(nearLight);
  });

  it("сценой рисуются «Кручение», «Отражение», «Со свистом» и «Дверь-вертушка»", () => {
    expect(glScene({ type: "reflection", direction: "left" }, stage)).not.toBeNull();
    expect(glScene({ type: "revolvingDoor", direction: "left", bounce: true }, stage)).not.toBeNull();
    expect(glScene({ type: "swoosh", direction: "left" }, stage)).not.toBeNull();
    expect(glScene({ type: "dissolve" }, stage)).toBeNull();
  });
});

describe("«Со свистом» на WebGL (кадры K108): новый слайд летит карточкой, по полу бежит тень", () => {
  /** Время показа, на котором карточка в позе `u` кривых K108: фаза Keynote `SWOOSH_PHASE` отстаёт от них, как в фильме. */
  const showTime = (u: number) => {
    let [lo, hi] = [0, 1];
    for (let i = 0; i < 40; i++) [lo, hi] = SWOOSH_PHASE((lo + hi) / 2) < u ? [(lo + hi) / 2, hi] : [lo, (lo + hi) / 2];
    return hi;
  };
  const card = (u: number, from: "left" | "right" | "center" = "left") => swooshScene(from, showTime(u), stage).find((m) => m.source === "incoming")!;
  /** Середина карточки, её ширина и высота на экране и свет. */
  function look(t: number, from: "left" | "right" | "center" = "left") {
    const m = card(t, from);
    // Размер — через середину: в кадрах мерили квадрат в середине слайда.
    const c = m.cols / 2, r = m.rows / 2, mid = vertex(m, c, r);
    const dist = (a: { px: number; py: number }, b: { px: number; py: number }) => Math.hypot(a.px - b.px, a.py - b.py);
    return { x: mid.px, y: mid.py, width: dist(vertex(m, 0, r), vertex(m, m.cols, r)), height: dist(vertex(m, c, 0), vertex(m, c, m.rows)), light: 255 * (1 - mid.shade) };
  }

  it("в конце карточка — ровно экран без тени; старый слайд стоит под ней на весь экран", () => {
    const [tl, tr, bl, br] = corners(card(1));
    expect([tl.px, tl.py, tr.px, bl.py, br.px, br.py]).toEqual([0, 0, 1920, 1080, 1920, 1080].map((n) => expect.closeTo(n, 2)));
    expect(tl.shade).toBeCloseTo(0, 6);
    const back = corners(swooshScene("left", 0.4, stage).find((m) => m.source === "outgoing")!);
    expect(back.map((v) => [Math.round(v.px), Math.round(v.py)])).toEqual([[0, 0], [1920, 0], [0, 1080], [1920, 1080]]);
  });

  it("путь середины карточки — по кадрам K108", () => {
    for (const [t, x, y] of [[0.24, 1125, 495], [0.35, 1371, 615], [0.5, 1461, 690], [0.7, 1248, 576], [0.85, 1020, 549]]) {
      expect(look(t).x).toBeCloseTo(x, -1.5);
      expect(look(t).y).toBeCloseTo(y, -1.5);
    }
  });

  it("на 35 % — узкая серая полоса стоймя (≈80×285, оборот к свету боком), на 70 % — светлая, сплюснутая по высоте", () => {
    const bar = look(0.35);
    expect(bar.width).toBeGreaterThan(55);
    expect(bar.width).toBeLessThan(110);
    expect(bar.height).toBeGreaterThan(240);
    expect(bar.height).toBeLessThan(330);
    expect(bar.light).toBeGreaterThan(95);
    expect(bar.light).toBeLessThan(150);
    const late = look(0.7);
    expect(late.width / 1920).toBeCloseTo(0.69, 1);
    expect(late.height / late.width / (1080 / 1920)).toBeGreaterThan(0.5);
    expect(late.height / late.width / (1080 / 1920)).toBeLessThan(0.8);
    expect(late.light).toBeGreaterThan(240);
  });

  it("«Справа» — зеркально", () => {
    expect(look(0.35, "right").x).toBeCloseTo(1920 - 1371, -1.5);
    expect(look(0.35, "right").y).toBeCloseTo(615, -1.5);
  });

  /** Плашка в середине карточки (98 px у слайда): ширина, высота и наклон её верхней кромки к горизонту (минус — вверх вправо). */
  function plate(t: number, from: "left" | "right" | "center" = "left") {
    const m = card(t, from);
    const at = (u: number, v: number) => {
      const [a, b, c, d] = corners(m);
      return [0, 1].map((k) => { const key = k ? "py" : "px"; return (1 - u) * (1 - v) * a[key] + u * (1 - v) * b[key] + (1 - u) * v * c[key] + u * v * d[key]; });
    };
    const du = 49 / 1920, dv = 49 / 1080;
    const tl = at(0.5 - du, 0.5 - dv), tr = at(0.5 + du, 0.5 - dv), bl = at(0.5 - du, 0.5 + dv);
    return { width: Math.hypot(tr[0] - tl[0], tr[1] - tl[1]), height: Math.hypot(bl[0] - tl[0], bl[1] - tl[1]), angle: (Math.atan2(tr[1] - tl[1], tr[0] - tl[0]) * 180) / Math.PI };
  }

  it("с 50 % карточка лежит почти плашмя: видна тонкая линия плашки, наклон вверх вправо гаснет с −38° до −5° (K108)", () => {
    for (const [t, angle] of [[0.5, -38], [0.55, -32], [0.6, -28], [0.65, -20], [0.7, -14], [0.75, -8]]) expect(plate(t).angle).toBeCloseTo(angle, -0.6);
    expect(plate(0.55).height / plate(0.55).width).toBeLessThan(0.2);
    expect(plate(0.65).height / plate(0.65).width).toBeCloseTo(0.6, 1);
    expect(plate(0.75).height / plate(0.75).width).toBeCloseTo(0.88, 1);
    // «Справа» — зеркально.
    expect(plate(0.55, "right").angle).toBeCloseTo(32, -0.6);
  });

  it("показ M111 против Keynote: карточка в позе кривых K108 на 0,03–0,07 позже — ребром линия на 56,7 %, а не на 50 %", () => {
    for (const [t, u] of [[0, 0], [0.3, 0.267], [0.5, 0.44], [0.567, 0.5], [0.7, 0.667], [1, 1]]) expect(SWOOSH_PHASE(t)).toBeCloseTo(u, 2);
  });

  it("плашка ребром светлее — #7d, как у Keynote (115 в записи), к линии светлеет почти до белого; линия ≈0,34 экрана, а не 0,44", () => {
    for (const u of [0.3, 0.4, 0.45]) {
      expect(look(u).light).toBeGreaterThan(118);
      expect(look(u).light).toBeLessThan(132);
    }
    expect(look(0.499).light).toBeGreaterThan(225);
    const line = plate(0.5);
    expect(line.width * (1920 / 98) / 1920).toBeGreaterThan(0.3);
    expect(line.width * (1920 / 98) / 1920).toBeLessThan(0.38);
  });

  it("к 65 % карточка закрывает середину старого слайда (у Keynote «4» пропадает на 65 %)", () => {
    const [a, b, c, d] = corners(card(0.65));
    const quad = [a, b, d, c];
    const inside = (x: number, y: number) => quad.every((p, i) => { const q = quad[(i + 1) % 4]; return (q.px - p.px) * (y - p.py) - (q.py - p.py) * (x - p.px) >= 0; });
    for (const [x, y] of [[911, 490], [1009, 490], [911, 588], [1009, 588]]) expect(inside(x, y)).toBe(true);
  });

  it("тень у Keynote — тёмная трапеция одной темноты: верх наклонён вверх вправо, левый край расходится книзу, к 75 % — узкая тёмная полоса, размытие к 70 % шире вдвое", () => {
    const shadow = (t: number) => swooshScene("left", t, stage).find((m) => m.source === "color")!;
    /** Кромка — посередине размытия: между внешней и внутренней вершиной. */
    const edge = (s: SceneMesh, outer: [number, number], inner: [number, number]) => {
      const o = vertex(s, ...outer), i = vertex(s, ...inner);
      return { x: (o.px + i.px) / 2, y: (o.py + i.py) / 2, blur: Math.abs(o.py - i.py) / 2 };
    };
    const s = shadow(0.55);
    const tl = edge(s, [0, 0], [1, 1]), tr = edge(s, [3, 0], [2, 1]), bl = edge(s, [0, 3], [1, 2]);
    expect(tl.x).toBeCloseTo(1082, -1.5);
    expect(tl.y).toBeCloseTo(1008, -1.3);
    expect(tr.x).toBeCloseTo(1632, -1.5);
    expect(tr.y).toBeCloseTo(982, -1.3);
    // Левый край ниже экрана — левее верхнего угла.
    const leftAt = (y: number) => tl.x + ((bl.x - tl.x) * (y - tl.y)) / (bl.y - tl.y);
    expect(leftAt(1080)).toBeCloseTo(1069, -1.3);
    const late = shadow(0.75);
    expect(edge(late, [0, 0], [1, 1]).y).toBeGreaterThan(1040);
    expect(vertex(late, 1, 1).alpha).toBeCloseTo(0.71, 2);
    expect(edge(shadow(0.7), [0, 0], [1, 1]).blur).toBeGreaterThan(1.8 * tl.blur);
    // На 25 % — маленький четырёхугольник целиком над низом экрана.
    const early = shadow(0.25);
    expect(edge(early, [0, 3], [1, 2]).y).toBeCloseTo(1017, -1);
    expect(edge(early, [0, 0], [1, 1]).y).toBeCloseTo(992, -1);
    // «Справа» — зеркально.
    expect(edge(shadow(0.55), [3, 0], [2, 1]).x).toBeCloseTo(1920 - edge(swooshScene("right", 0.55, stage).find((m) => m.source === "color")!, [0, 0], [1, 1]).x, 3);
  });

  it("тень: размытая тёмная полоса внизу экрана с 25 до 75 %, к 80 % её нет", () => {
    const shadow = (t: number) => swooshScene("left", t, stage).find((m) => m.source === "color");
    const s = shadow(0.65)!;
    expect(s.blend).toBe(true);
    const inner = [vertex(s, 1, 1), vertex(s, 2, 1), vertex(s, 1, 2), vertex(s, 2, 2)];
    expect(Math.max(...inner.map((v) => v.alpha))).toBeGreaterThan(0.6);
    expect(vertex(s, 0, 0).alpha).toBe(0);
    expect(Math.min(...inner.map((v) => v.py))).toBeGreaterThan(900);
    expect(Math.max(...inner.map((v) => v.px)) - Math.min(...inner.map((v) => v.px))).toBeGreaterThan(500);
    expect(shadow(0.85)?.vertices.every((x, i) => i % SCENE_VERTEX !== 7 || x === 0) ?? true).toBe(true);
  });
});

describe("«Дверь-вертушка» на WebGL (кадры K108): две жёсткие створки на петле у левого края, камера близко", () => {
  const K = 1920 / 1438; // кадры K108 сняты в ширину 1438
  const slide = (meshes: SceneMesh[], source: SceneMesh["source"], mirrored = false) => meshes.find((m) => m.source === source && !!m.mirror === mirrored)!;
  /** Середина слайда на экране (средний столбец сетки) и высота слайда там. */
  const centre = (m: SceneMesh) => {
    const top = vertex(m, m.cols / 2, 0), bottom = vertex(m, m.cols / 2, m.rows);
    return { px: (top.px + bottom.px) / 2, height: bottom.py - top.py };
  };

  it("в начале старый слайд — ровно экран, в конце — новый", () => {
    const [tl, tr, , br] = corners(slide(doorScene("left", true, 0, stage), "outgoing"));
    expect([tl.px, tl.py, tr.px, br.py]).toEqual([0, 0, 1920, 1080].map((n) => expect.closeTo(n, 3)));
    const [a, b, , d] = corners(slide(doorScene("left", true, 1, stage), "incoming"));
    expect([a.px, a.py, b.px, d.py]).toEqual([0, 0, 1920, 1080].map((n) => expect.closeTo(n, 3)));
  });

  it("сначала старый слайд отходит правой стороной вглубь (K108 на 15 %: край x 1351, верх 39 из 1438×809)", () => {
    const [, tr] = corners(slide(doorScene("left", true, 0.15, stage), "outgoing"));
    expect(tr.px).toBeCloseTo(1351 * K, -1.3);
    expect(tr.py).toBeCloseTo(39 * K, -1);
  });

  it("новый приходит из глубины слева правым краем вперёд (K108 на 34 %: край x 909, верх 126)", () => {
    const [, tr] = corners(slide(doorScene("left", true, 0.341, stage), "incoming"));
    expect(tr.px).toBeCloseTo(909 * K, -1.3);
    expect(tr.py).toBeCloseTo(126 * K, -1);
  });

  it("старый уходит к камере и влево ребром (K108 на 41 %: середина x 326, плашка крупнее в 1,36 раза)", () => {
    const c = centre(slide(doorScene("left", true, 0.408, stage), "outgoing"));
    expect(c.px).toBeCloseTo(326 * K, -1.3);
    expect(c.height / 1080).toBeCloseTo(1.356, 1);
  });

  it("старый слайд полупрозрачный (сквозь него виден новый, K108: 0,92 к 37 %), новый — нет", () => {
    const s = doorScene("left", true, 0.375, stage);
    const old = slide(s, "outgoing");
    expect(old.blend).toBe(true);
    expect(vertex(old, 0, 0).alpha).toBeCloseTo(0.917, 2);
    expect(slide(s, "incoming").blend).toBeFalsy();
    expect(vertex(slide(doorScene("left", true, 0, stage), "outgoing"), 0, 0).alpha).toBeCloseTo(1, 3);
  });

  it("«Отскок»: новый проскакивает на 10° и качается обратно (K108 на 56 %: середина x 711); без отскока стоит ровно", () => {
    expect(centre(slide(doorScene("left", true, 0.56, stage), "incoming")).px).toBeCloseTo(711 * K, -1);
    const [tl, tr] = corners(slide(doorScene("left", false, 0.56, stage), "incoming"));
    expect([tl.px, tl.py, tr.px]).toEqual([0, 0, 1920].map((n) => expect.closeTo(n, 3)));
  });

  it("пол отражает створки: у кромки 0,44 света, на 9 % высоты ниже — вдвое тусклее (K108)", () => {
    const m = slide(doorScene("left", true, 0.15, stage), "outgoing", true);
    expect(1 - vertex(m, 0, 0).shade).toBeCloseTo(0.44, 2);
    // Строка сетки отражения на 9 % высоты ниже кромки (или чуть ниже).
    const below = vertex(m, 0, Math.ceil(0.088 * m.rows));
    expect((1 - below.shade) / 0.44).toBeLessThan(0.6);
  });

  it("старый пропадает, когда новый встал на место (K108: после 47 % плашки «1» нет)", () => {
    expect(slide(doorScene("left", true, 0.45, stage), "outgoing")).toBeDefined();
    expect(slide(doorScene("left", true, 0.5, stage), "outgoing")).toBeUndefined();
  });

  it("«Слева направо» — зеркально", () => {
    const [tl] = corners(slide(doorScene("right", true, 0.15, stage), "outgoing"));
    expect(tl.px).toBeCloseTo(1920 - 1351 * K, -1.3);
    expect(tl.u).toBe(0);
  });
});

describe("«Зеркальное отображение» на WebGL (запись показа K108): створка у сгиба рано поднимается и прогибается", () => {
  const flap = (meshes: SceneMesh[]) => meshes[meshes.length - 1];
  const points = (m: SceneMesh) => Array.from({ length: (m.cols + 1) * (m.rows + 1) }, (_, i) => vertex(m, i % (m.cols + 1), Math.floor(i / (m.cols + 1))));
  /** Точки левого края створки «Вниз» от сгиба (v = 0,5) к дальнему краю (v = 0). */
  const leftEdge = (m: SceneMesh) => points(m).filter((p) => p.u === 0).sort((a, b) => Math.abs(a.v - 0.5) - Math.abs(b.v - 0.5));
  /** На сколько пикселей середина створки отходит от прямой «сгиб — дальний край»: у плоской створки 0. */
  const bow = (m: SceneMesh) => {
    const e = leftEdge(m), [a, mid, b] = [e[0], e[Math.floor(e.length / 2)], e[e.length - 1]];
    return Math.abs((b.px - a.px) * (mid.py - a.py) - (b.py - a.py) * (mid.px - a.px)) / Math.hypot(b.px - a.px, b.py - a.py);
  };

  it("показ рисует «Зеркальное отображение» сценой WebGL", () => {
    expect(drawnAsScene("flop")).toBe(true);
    expect(glScene({ type: "flop", direction: "down" }, stage)?.name).toBe("зеркальное отображение");
  });

  it("подъём створки — поворот и ранний подъём из эталона (на 0,30: 2° + 7,5°), после ребра — оборот без подъёма", () => {
    expect(flopLift(0.3)).toBeCloseTo(9.5, 3);
    expect(flopLift(0.5)).toBeCloseTo(FLOP_TURN(0.5) + 2.5, 3);
    expect(flopLift(0.9)).toBeCloseTo(180 - FLOP_TURN(0.9), 3);
  });

  it("«Вниз»: в начале старая верхняя половина лежит ровно, в конце оборот новой — на нижней", () => {
    const start = flap(flopScene("down", 0, stage));
    expect(start.source).toBe("outgoing");
    expect(Math.min(...points(start).map((p) => p.py))).toBeCloseTo(0, 3);
    expect(Math.max(...points(start).map((p) => p.py))).toBeCloseTo(540, 3);
    const end = flap(flopScene("down", 1, stage));
    expect(end.source).toBe("incoming");
    expect(Math.min(...points(end).map((p) => p.py))).toBeCloseTo(540, 3);
    expect(Math.max(...points(end).map((p) => p.py))).toBeCloseTo(1080, 3);
    expect(points(end).every((p) => p.v >= 0.5 - 1e-6)).toBe(true);
  });

  it("показ M111 против Keynote: створка в позе кривых K108 на 0,02–0,04 позже с 60 до 90 % — фаза та же, что у фильма", () => {
    for (const [t, u] of [[0, 0], [0.3, 0.28], [0.5, 0.5], [0.7, 0.66], [0.85, 0.82], [1, 1]]) expect(FLOP_PHASE(t)).toBeCloseTo(u, 2);
    const flat = (meshes: SceneMesh[]) => meshes.flatMap((m) => Array.from(m.vertices));
    const shown = flat(glScene({ type: "flop", direction: "down" }, stage)!.scene(0.7));
    expect(shown).toEqual(flat(flopScene("down", FLOP_PHASE(0.7), stage)));
    expect(shown).not.toEqual(flat(flopScene("down", 0.7, stage)));
  });

  it("на 0,30 / 0,50 / 0,70 створка гнётся: середина отходит от прямой сгиб — край; сгиб стоит на месте", () => {
    for (const t of [0.3, 0.5, 0.7]) {
      const m = flap(flopScene("down", t, stage));
      expect(m.source).toBe("outgoing");
      expect(m.rows * m.cols).toBe(32);
      expect(leftEdge(m)[0].py).toBeCloseTo(540, 3);
      // У плоской створки 0; на 0,30 подъём ещё мал (9,5°) — прогиб на экране ≈5 px.
      expect(bow(m)).toBeGreaterThan(4);
    }
  });

  it("лицо створки темнеет по видимой высоте, как у Keynote (K108 против M111): у сгиба темно, к краю ровно светлеет", () => {
    /** Чернота лица на доле видимой высоты створки `f` (0 — сгиб, 1 — дальний край). */
    const shadeAt = (u: number, f: number) => {
      const e = leftEdge(flap(flopScene("down", u, stage)));
      const far = e[e.length - 1].py;
      const pts = e.map((p) => ({ f: (540 - p.py) / (540 - far), shade: p.shade })).filter((p) => p.f >= 0).sort((a, b) => a.f - b.f);
      const i = Math.max(1, pts.findIndex((p) => p.f >= f));
      const [a, b] = [pts[i - 1], pts[i]];
      return a.shade + ((b.shade - a.shade) * (f - a.f)) / (b.f - a.f || 1);
    };
    // На 60 % пути показа (кривые 0,58): у Keynote 0,84 → 0,48 → 0,27, а не ровная серая полоса.
    expect(shadeAt(0.58, 0.03)).toBeCloseTo(0.83, 1);
    expect(shadeAt(0.58, 0.5)).toBeCloseTo(0.49, 1);
    expect(shadeAt(0.58, 0.97)).toBeCloseTo(0.27, 1);
    expect(shadeAt(0.58, 0.03) - shadeAt(0.58, 0.97)).toBeGreaterThan(0.5);
    // На 0,66: у сгиба 0,86, у края 0,5.
    expect(shadeAt(0.66, 0.03)).toBeCloseTo(0.86, 1);
    expect(shadeAt(0.66, 0.97)).toBeCloseTo(0.5, 1);
  });

  it("затемнение тени на неподвижной половине — из позы flopPose", () => {
    const t = 0.5, s = flopScene("down", t, stage), pose = flopPose(t, flopPerspective(1920), 540);
    const rest = s.find((m) => m.source === "outgoing" && m !== flap(s))!;
    const restPoints = points(rest);
    const at = (py: number) => restPoints.filter((p) => Math.abs(p.py - py) < 1e-3)[0].shade;
    expect(at(540)).toBeCloseTo(pose.rest[0][0] > 0 ? pose.rest[0][0] : pose.rest[1][0], 2);
    expect(at(540)).toBeGreaterThan(0.5);
    expect(at(1080)).toBeCloseTo(0, 4);
  });

  it("«Влево»: створка — правая половина старого, сгиб по вертикали посередине", () => {
    const m = flap(flopScene("left", 0.5, stage));
    expect(m.source).toBe("outgoing");
    expect(m.cols * m.rows).toBe(32);
    expect(points(m).every((p) => p.u >= 0.5 - 1e-6)).toBe(true);
    expect(Math.min(...points(m).map((p) => p.px))).toBeCloseTo(960, 3);
  });
});

describe("«Жалюзи» на WebGL (K105, как фильм G1): 7 треугольных призм 120°, камера 2667 на 1920", () => {
  const faces = (dir: "left" | "right" | "up" | "down", t: number, source: SceneMesh["source"]) => blindsScene(dir, t, stage).filter((m) => m.source === source);

  it("рисуется сценой WebGL", () => {
    expect(drawnAsScene("blinds")).toBe(true);
    expect(glScene({ type: "blinds", direction: "left" }, stage)?.name).toBe("жалюзи");
  });

  it("в начале — 7 полос старого во весь экран, грань нового сзади не рисуется; в конце — 7 полос нового во весь экран", () => {
    const start = faces("left", 0, "outgoing");
    expect(start).toHaveLength(7);
    expect(faces("left", 0, "incoming")).toHaveLength(0);
    start.forEach((m, i) => {
      const [tl, , bl, br] = corners(m);
      expect([tl.px, tl.py, br.px, br.py]).toEqual([(i * 1920) / 7, 0, ((i + 1) * 1920) / 7, 1080].map((n) => expect.closeTo(n, 2)));
      expect([tl.u, bl.v, br.u]).toEqual([i / 7, 1, (i + 1) / 7].map((n) => expect.closeTo(n, 6)));
      expect(tl.shade).toBeCloseTo(0, 6);
    });
    const end = faces("left", 1, "incoming");
    expect(end).toHaveLength(7);
    const [tl, , , br] = corners(end[3]);
    expect([tl.px, tl.py, br.px, br.py]).toEqual([(3 * 1920) / 7, 0, (4 * 1920) / 7, 1080].map((n) => expect.closeTo(n, 2)));
    expect(tl.shade).toBeCloseTo(0, 6);
  });

  it("на 35 % (66,5° — призмы повёрнуты дальше, как K105 в записях M123) видны обе грани: старая белая, новая со светом blindsInLight 0,49", () => {
    const out = faces("left", 0.35, "outgoing"), inc = faces("left", 0.35, "incoming");
    expect(out).toHaveLength(7);
    // Крайняя новая грань со стороны поворота уже отвёрнута от камеры (перспектива) — её, как и фильм, не рисуем.
    expect(inc.length).toBeGreaterThanOrEqual(5);
    const third = (ms: SceneMesh[]) => ms.find((m) => Math.abs(vertex(m, 0, 0).u - 3 / 7) < 1e-6)!;
    expect(vertex(third(out), 0, 0).shade).toBeCloseTo(0, 6);
    expect(vertex(third(inc), 0, 0).shade).toBeCloseTo(0.51, 3);
    // На 50 % новая грань светло-серая (≈0,83 света), как у Keynote, а не 0,68.
    // (на 50 % у новой грани срезана фаска у общего ребра — её край сдвинут на долю фаски, ищем полосу с допуском)
    const half = faces("left", 0.5, "incoming").find((m) => Math.abs(vertex(m, 0, 0).u - 3 / 7) < 0.01)!;
    expect(vertex(half, 0, 0).shade).toBeCloseTo(0.17, 3);
    // Призма: старая и новая грани полосы сходятся на общем ребре.
    const o = corners(third(out)), n = corners(third(inc));
    const shared = Math.min(...o.flatMap((a) => n.map((b) => Math.hypot(a.px - b.px, a.py - b.py))));
    expect(shared).toBeLessThan(0.5);
  });

  it("на 70 % (142°) старая грань не рисуется — от неё только узкие фаски рёбер, между новыми — чёрные щели (призма перевернулась дальше 120°)", () => {
    for (const m of faces("left", 0.7, "outgoing")) {
      const xs = corners(m).map((c) => c.px);
      expect(Math.max(...xs) - Math.min(...xs)).toBeLessThan(12);
    }
    const inc = faces("left", 0.7, "incoming");
    expect(inc).toHaveLength(7);
    const xs = corners(inc[3]).map((c) => c.px);
    expect(Math.max(...xs) - Math.min(...xs)).toBeLessThan(1920 / 7 - 5);
    expect(vertex(inc[3], 0, 0).shade).toBeCloseTo(0, 3);
  });

  it("на 50–75 % на ребре старой и новой грани каждой призмы — узкая белая фаска (светлые рёбра K105 между всеми планками); в начале и в конце её нет", () => {
    const narrow = (dir: "left" | "down", t: number) =>
      faces(dir, t, "outgoing").filter((m) => {
        const c = corners(m);
        const span = dir === "left" ? c.map((p) => p.px) : c.map((p) => p.py);
        return Math.max(...span) - Math.min(...span) < 12;
      });
    expect(narrow("left", 0)).toHaveLength(0);
    expect(faces("left", 0, "outgoing")).toHaveLength(7);
    expect(faces("left", 1, "outgoing")).toHaveLength(0);
    for (const dir of ["left", "down"] as const) {
      const mid = narrow(dir, 0.6);
      expect(mid.length).toBeGreaterThanOrEqual(5);
      for (const m of mid) expect(vertex(m, 0, 0).shade).toBeCloseTo(0, 6);
    }
    // Фаска срезает угол призмы: на 60 % (136°) старая грань уже не видна — всё, что от неё осталось, это фаски.
    expect(faces("left", 0.6, "outgoing")).toHaveLength(narrow("left", 0.6).length);
  });

  it("на 55 % пути (≈125°, середина K105 по видимому началу) между новыми гранями — чёрные швы у нескольких планок подряд", () => {
    const inc = faces("left", 0.55, "incoming");
    expect(inc).toHaveLength(7);
    const xs = (m: SceneMesh) => corners(m).map((c) => c.px);
    const gaps = inc.slice(1).map((m, i) => Math.min(...xs(m)) - Math.max(...xs(inc[i])));
    const wide = [...gaps].sort((a, b) => b - a);
    expect(wide[0]).toBeGreaterThan(6);
    expect(wide[2]).toBeGreaterThan(2); // K105 на середине: 7, 5 и 3 px из 1440 — третий шов ещё виден
  });

  it("«Сверху вниз» — горизонтальные полосы, поворот вокруг горизонтали; «Вправо» — в другую сторону, чем «Влево»", () => {
    const d = faces("down", 0, "outgoing");
    expect(d).toHaveLength(7);
    const [tl, , , br] = corners(d[0]);
    expect([tl.px, tl.py, br.px, br.py]).toEqual([0, 0, 1920, 1080 / 7].map((n) => expect.closeTo(n, 2)));
    const mid = corners(faces("down", 0.35, "outgoing")[3]).map((c) => c.px);
    expect(Math.min(...mid)).toBeLessThan(5);
    const l = vertex(faces("left", 0.35, "outgoing")[3], 0, 0), r = vertex(faces("right", 0.35, "outgoing")[3], 0, 0);
    expect(l.px).not.toBeCloseTo(r.px, 0);
  });
});

describe("«Мозаика» на WebGL (замер Keynote 14.5): сетка 8×5 переворачивающихся плиток", () => {
  it("в начале все 40 плиток старые, в конце все 40 новые, в середине идут волной справа налево", () => {
    expect(drawnAsScene("mosaic")).toBe(true);
    expect(glScene({ type: "mosaic", direction: "left" }, stage)).not.toBeNull();
    const s0 = mosaicScene("left", 0, stage);
    expect(s0).toHaveLength(1);
    expect(s0[0].source).toBe("outgoing");
    expect(s0[0].tiles).toBe(true);
    expect(s0[0].cols).toBe(MOSAIC_CFG.cols * MOSAIC_CFG.rows);
    const s1 = mosaicScene("left", 1, stage);
    expect(s1).toHaveLength(1);
    expect(s1[0].source).toBe("incoming");
    expect(s1[0].cols).toBe(40);
    // При «Справа налево» правый столбец (c=7) опережает левый (c=0).
    expect(mosaicTileAngle(7, 2, "left", 0.35)).toBeGreaterThan(mosaicTileAngle(0, 2, "left", 0.35));
    // При «Слева направо» — наоборот.
    expect(mosaicTileAngle(0, 2, "right", 0.35)).toBeGreaterThan(mosaicTileAngle(7, 2, "right", 0.35));
    // При «Сверху вниз» верхняя строка (r=0) опережает нижнюю (r=4).
    expect(mosaicTileAngle(3, 0, "down", 0.35)).toBeGreaterThan(mosaicTileAngle(3, 4, "down", 0.35));
  });
});

describe("«Цветовые плоскости» на WebGL (замер Keynote 14.5): три аддитивные RGB-плоскости", () => {
  it("три аддитивные плоскости R/G/B, на 0 и 1 — ровно экран, на 50 % угол 90° и смена слайда", () => {
    expect(drawnAsScene("colorPlanes")).toBe(true);
    expect(glScene({ type: "colorPlanes", direction: "right" }, stage)).not.toBeNull();
    const s0 = colorPlanesScene("right", 0, stage);
    expect(s0).toHaveLength(3);
    expect(s0.every((m) => m.additive && m.source === "outgoingTint")).toBe(true);
    expect(s0.map((m) => m.color)).toEqual([[1, 0, 0], [0, 1, 0], [0, 0, 1]]);
    const [tl0, tr0, , br0] = corners(s0[1]);
    expect([tl0.px, tl0.py, tr0.px, br0.py]).toEqual([0, 0, 1920, 1080].map((n) => expect.closeTo(n, 2)));

    const sMid = colorPlanesScene("right", 0.5, stage);
    expect(sMid.every((m) => m.source === "incomingTint")).toBe(true);
    expect(COLOR_PLANES_ANGLE(0.5)).toBeCloseTo(90, 2);
    expect(COLOR_PLANES_Z(0.167)).toBeLessThan(-0.25);
    expect(COLOR_PLANES_Z(0.5)).toBeGreaterThan(0.75);
    expect(COLOR_PLANES_SEP(0.5)).toBeCloseTo(0.242, 3);

    // На 70 % при «Слева направо»: красная плоскость слева, зелёная посередине, синяя справа.
    const s70 = colorPlanesScene("right", 0.7, stage);
    const midX = (m: SceneMesh) => vertex(m, m.cols / 2, m.rows / 2).px;
    expect(midX(s70[0])).toBeLessThan(midX(s70[1]));
    expect(midX(s70[1])).toBeLessThan(midX(s70[2]));

    // В конце все три сходятся в экран, картинка не зеркальная (левый край экрана u=0).
    const s1 = colorPlanesScene("right", 1, stage);
    const cs1 = corners(s1[1]);
    const leftCorner = cs1.reduce((a, b) => (a.px < b.px ? a : b));
    expect(leftCorner.px).toBeCloseTo(0, 2);
    expect(leftCorner.u).toBeCloseTo(0, 4);
  });
});
