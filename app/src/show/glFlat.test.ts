import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

import { PAGE_FLIP, pageFlipPace } from "./effects";
import { CONFETTI_KEEP, CONFETTI_PIECES, confettiBuffer, confettiScene, dropletField, dropletScene, irisScene, pageFlipScene, PAGE_RADIUS } from "./glFlat";
import { drawnAsScene, glScene } from "./glScenes";
import { SCENE_VERTEX, tileIndices, type SceneMesh } from "./sceneGl";

const stage = { width: 1920, height: 1080 };
/** Контроль хеша «Конфетти» из общего эталона с фильмом. */
const confettiPieces: { index: number; delay: number; vx: number; drop: number }[] = JSON.parse(
  readFileSync(resolve(import.meta.dirname, "../../../crates/interop/tests/fixtures/transition_curves.json"), "utf8"),
).confettiPieces.pieces;

/** Вершина `i` сетки: точка на экране в пикселях, глубина, точка картинки, затемнение, непрозрачность. */
function at(m: SceneMesh, i: number) {
  const [x, y, z, w, u, v, shade, alpha] = m.vertices.slice(i * SCENE_VERTEX, (i + 1) * SCENE_VERTEX);
  return { px: stage.width / 2 + (x / w) * (stage.width / 2), py: stage.height / 2 - (y / w) * (stage.height / 2), z: z / w, u, v, shade, alpha };
}
const all = (m: SceneMesh) => Array.from({ length: m.vertices.length / SCENE_VERTEX }, (_, i) => at(m, i));
const grid = (m: SceneMesh, col: number, row: number) => at(m, row * (m.cols + 1) + col);
/** Узел сетки ближе всего к точке (x, y) экрана 1920×1080: сетка «Капли» на 0–15 % гуще в середине, шаг неровный. */
const near = (m: SceneMesh, x: number, y: number) => {
  let col = 0, row = 0;
  for (let c = 0; c <= m.cols; c++) if (Math.abs(grid(m, c, 0).px - x) < Math.abs(grid(m, col, 0).px - x)) col = c;
  for (let r = 0; r <= m.rows; r++) if (Math.abs(grid(m, 0, r).py - y) < Math.abs(grid(m, 0, row).py - y)) row = r;
  return grid(m, col, row);
};
const of = (meshes: SceneMesh[], source: SceneMesh["source"]) => meshes.find((m) => m.source === source)!;

describe("«Диафрагма» на WebGL (G1, Keynote 14.5): круг с мягким краем в 8 % ширины", () => {
  it("«Наружу»: новый слайд круглым окном поверх старого; в начале не виден, в конце закрывает всё", () => {
    const start = irisScene(false, 0, stage);
    expect(of(start, "outgoing").blend).toBeFalsy();
    expect(of(start, "incoming").blend).toBe(true);
    expect(Math.max(...all(of(start, "incoming")).map((p) => p.alpha))).toBe(0);
    expect(Math.min(...all(of(irisScene(false, 1, stage), "incoming")).map((p) => p.alpha))).toBe(1);
  });

  it("на середине пути: в центре новый, в углах старый, край размыт (G1: радиус −f + p·(R + 2f))", () => {
    const m = of(irisScene(false, 0.5, stage), "incoming");
    const centre = grid(m, m.cols / 2, m.rows / 2), corner = grid(m, 0, 0);
    expect(centre.alpha).toBe(1);
    expect(corner.alpha).toBe(0);
    // Радиус на середине — половина диагонали: там вершина наполовину прозрачна.
    const half = all(m).filter((p) => p.alpha > 0.05 && p.alpha < 0.95);
    expect(half.length).toBeGreaterThan(0);
    const r = Math.hypot(960, 540) / 2, f = 0.08 * 1920;
    for (const p of half) expect(Math.abs(Math.hypot(p.px - 960, p.py - 540) - r)).toBeLessThan(f + 1);
  });

  it("«Внутрь»: старый слайд кругом сжимается к середине поверх нового", () => {
    const m = of(irisScene(true, 0.5, stage), "outgoing");
    expect(m.blend).toBe(true);
    expect(grid(m, m.cols / 2, m.rows / 2).alpha).toBe(1);
    expect(grid(m, 0, 0).alpha).toBe(0);
    expect(Math.max(...all(of(irisScene(true, 1, stage), "outgoing")).map((p) => p.alpha))).toBe(0);
  });
});

/**
 * Что видно на белом при белом новом слайде: тень лежит на обоих слоях одна и та же, минус белый блик сверху.
 * Это и сверялось с K101 (белый → белый); вершины и сдвиг — старого слайда.
 */
const seenCache = new Map<number, SceneMesh>();
function seen(t: number): SceneMesh {
  // Сцена зависит только от t: густую сетку строим один раз на долю пути, а не на каждую точку луча.
  let mesh = seenCache.get(t);
  if (!mesh) seenCache.set(t, (mesh = buildSeen(t)));
  return mesh;
}
function buildSeen(t: number): SceneMesh {
  const s = dropletScene(t, stage), out = of(s, "outgoing"), glint = of(s, "color");
  const vertices = Float32Array.from(out.vertices);
  for (let k = 0; k < vertices.length; k += SCENE_VERTEX) vertices[k + 6] = out.vertices[k + 6] - glint.vertices[k + 7];
  return { ...out, vertices };
}

describe("«Капля» на WebGL (G1, Keynote 14.5): слайды смешиваются по всему кадру, от середины бегут волны", () => {
  it("в начале старый слайд без искажений, в конце новый", () => {
    const start = dropletScene(0, stage);
    expect(Math.max(...all(of(start, "incoming")).map((p) => p.alpha))).toBe(0);
    for (const p of all(of(start, "outgoing"))) {
      expect(p.u).toBeCloseTo(p.px / 1920, 3);
      expect(p.shade).toBeCloseTo(0, 6);
    }
    expect(Math.min(...all(of(dropletScene(1, stage), "incoming")).map((p) => p.alpha))).toBe(1);
  });

  it("на середине: смесь пополам, у фронта волны картинка сдвинута по радиусу, светлые и тёмные кольца", () => {
    const s = dropletScene(0.5, stage);
    const into = of(s, "incoming"), out = of(s, "outgoing");
    expect(into.blend).toBe(true);
    expect(grid(into, 0, 0).alpha).toBeCloseTo(0.5, 6);
    const shades = all(seen(0.5)).map((p) => p.shade);
    expect(Math.min(...shades)).toBeLessThan(-0.1);
    expect(Math.max(...shades)).toBeGreaterThan(0.1);
    const moved = all(out).filter((p) => Math.hypot(p.u * 1920 - p.px, p.v * 1080 - p.py) > 3);
    expect(moved.length).toBeGreaterThan(0);
    // Волна — кольцо у радиуса (0,06 + 0,78·t)·R: сдвиг только около него.
    const R = Math.hypot(960, 540), front = (0.06 + 0.78 * 0.5) * R, sigma = (0.07 + 0.28 * 0.5) * R;
    for (const p of moved) expect(Math.abs(Math.hypot(p.px - 960, p.py - 540) - front)).toBeLessThan(sigma * 4.4);
  });
});

describe("«Капля» против K101 (кадры J, 10–50 %): тёмные кольца широкие, верхние до 35 % светлее нижних", () => {
  /** Затенение по вертикали через центр, шаг 2 px из 1920: `up` — выше центра. */
  const column = (t: number, up: boolean) => {
    const out = seen(t);
    return Array.from({ length: 270 }, (_, i) => {
      const y = 540 + (up ? -1 : 1) * i * 2;
      return near(out, 960, y).shade;
    });
  };
  /** Ширина в px (из 1920) самой широкой полосы с затенением больше 0,2 (белый темнее 200 из 255), кроме пятна в самой середине. */
  const ringWidth = (shades: number[]) => {
    let best = 0, run = 0, core = true;
    shades.forEach((v) => {
      run = v > 0.2 ? run + 1 : 0;
      if (run === 0) core = false;
      if (!core) best = Math.max(best, run);
    });
    return best * 2;
  };

  it("нижнее ведущее кольцо широкое: на 20 % больше 75 px, на 45 % больше 60 px (K101: 97 и 67, было 63 и 44)", () => {
    expect(ringWidth(column(0.2, false))).toBeGreaterThan(75);
    expect(ringWidth(column(0.45, false))).toBeGreaterThan(60);
  });

  it("на 20 % верхнее кольцо заметно светлее нижнего, к 50 % — такое же (K101 на 20 %: сверху светлее на ≈15 %, у нас было темнее на 28 %)", () => {
    const peak = (t: number, up: boolean) => Math.max(...column(t, up).slice(65));
    expect(peak(0.2, true)).toBeLessThan(0.92 * peak(0.2, false));
    expect(peak(0.5, true)).toBeGreaterThan(0.85 * peak(0.5, false));
  });

  it("на 5–8 % середина — уменьшающая линза: плитка 80 px из 1440 видна как ≈20, к 20 % линзы нет (K101)", () => {
    // Вершина в 30 px правее центра (из 1920) берёт картинку в 1 + L = 4 раза дальше; на 25 % — только обычный сдвиг волны (до ≈15 px).
    const sampleAt = (t: number) => {
      const out = seen(t);
      return near(out, 990, 540).u * 1920 - 960;
    };
    expect(sampleAt(0.06)).toBeGreaterThan(100);
    expect(sampleAt(0.06)).toBeLessThan(140);
    expect(Math.abs(sampleAt(0.25) - 30)).toBeLessThan(20);
  });

  it("рябь вниз от центра кончается там же, где у K101: на 20/30/40/50 % край 207/281/337/396 px из 1920 (было 305/435/540/540)", () => {
    const edge = (t: number) => {
      const shades = column(t, false);
      let last = 0;
      shades.forEach((v, i) => v > 0.08 && (last = i * 2));
      return last;
    };
    for (const [t, k] of [[0.2, 207], [0.3, 281], [0.4, 337], [0.5, 396]]) {
      expect(edge(t)).toBeGreaterThan(k - 40);
      expect(edge(t)).toBeLessThan(k + 30);
    }
  });
});

describe("«Капля» против K101 (кольцо по углу)", () => {
  /** Самое сильное затенение на луче под углом `deg` от «прямо вниз», 120–400 px из 1920 от центра. */
  const darkestAt = (t: number, deg: number) => {
    const out = seen(t);
    const a = (deg * Math.PI) / 180;
    let best = 0;
    for (let r = 120; r <= 400; r += 2) {
      const x = 960 - r * Math.sin(a), y = 540 + r * Math.cos(a);
      best = Math.max(best, near(out, x, y).shade);
    }
    return best;
  };
  it("к бокам кольцо бледнеет пропорционально косинусу угла: на 65° ≈0,44, на 82° ≈0,16 от низа (у нас было 0,68 и 0,39 — шов по горизонтали)", () => {
    for (const t of [0.4, 0.5]) {
      const down = darkestAt(t, 0);
      expect(darkestAt(t, 65) / down).toBeGreaterThan(0.3);
      expect(darkestAt(t, 65) / down).toBeLessThan(0.58);
      expect(darkestAt(t, 82) / down).toBeLessThan(0.25);
    }
  });
});

describe("«Капля» против K101 (за фронтом)", () => {
  /** Затенение вершины ближе всего к точке (x, y) в координатах 1920×1080. */
  const shadeAt = (out: SceneMesh, x: number, y: number) => near(out, x, y).shade;
  it("до 40 % снизу за фронтом пусто: бледная рябь вниз кончается на 20 % у ≈210, на 30 % у ≈285 px из 1920 (было 313 и 402)", () => {
    // Порог как в фильме: на белом пиксель темнее 250 из 255 — затенение больше 5/255.
    for (const [t, k] of [[0.2, 209], [0.3, 285]]) {
      // Сцена строится один раз на долю пути, а не на каждую точку луча.
      const out = seen(t);
      let last = 0;
      for (let r = 0; r < 540; r += 2) if (shadeAt(out, 960, 540 + r) > 5 / 255) last = r;
      expect(last).toBeGreaterThan(k - 50);
      expect(last).toBeLessThan(k + 30);
    }
  });
});

describe("«Капля» против K101 (кадры R)", () => {
  it("на 55 % пути от середины к верхнему краю 2–3 тёмных кольца, а не 4–6", () => {
    const out = seen(0.55);
    const row = Array.from({ length: out.rows / 2 + 1 }, (_, i) => grid(out, out.cols / 2, out.rows / 2 - i).shade);
    const dark = row.filter((v, i) => i > 0 && i < row.length - 1 && v > 0.05 && v >= row[i - 1] && v > row[i + 1]).length;
    expect(dark).toBeGreaterThanOrEqual(2);
    expect(dark).toBeLessThanOrEqual(3);
  });
});

describe("«Капля» против K101 (покадровый замер по вертикали через центр)", () => {
  const reach = Math.hypot(960, 540);
  /** Затенение вершины ближе всего к точке на вертикали через центр: `r` — доля полудиагонали, `up` — выше центра. */
  const shadeAt = (t: number, r: number, up: boolean) => {
    const out = seen(t);
    const y = 540 + (up ? -1 : 1) * r * reach;
    return near(out, 960, y).shade;
  };
  const darkest = (t: number, up: boolean, from: number, to: number) => {
    let best = { r: 0, shade: -1 };
    for (let r = from; r <= to; r += 0.005) {
      const shade = shadeAt(t, r, up);
      if (shade > best.shade) best = { r, shade };
    }
    return best;
  };

  it("каждое кольцо тёмное только с одной стороны: на 40 % сверху у 0,36 и 0,16, снизу у 0,25 полудиагонали", () => {
    const top = darkest(0.4, true, 0.3, 0.42), low = darkest(0.4, false, 0.19, 0.31), inner = darkest(0.4, true, 0.08, 0.2);
    for (const [ring, at] of [[top, 0.36], [low, 0.25], [inner, 0.16]] as const) {
      expect(Math.abs(ring.r - at)).toBeLessThan(0.04);
      expect(ring.shade).toBeGreaterThan(0.2);
      expect(ring.shade).toBeLessThan(0.4);
    }
    // На той же высоте с другой стороны — светлая сторона волны: белый слайд остаётся белым.
    expect(shadeAt(0.4, top.r, false)).toBeLessThanOrEqual(0.02);
    expect(shadeAt(0.4, low.r, true)).toBeLessThanOrEqual(0.02);
  });

  /** Затенение вершины ближе всего к точке на луче из центра под углом `deg` (0 — вправо, 90 — вниз). */
  const rayShade = (t: number, r: number, deg: number) => {
    const out = seen(t);
    const x = 960 + Math.cos((deg * Math.PI) / 180) * r * reach, y = 540 + Math.sin((deg * Math.PI) / 180) * r * reach;
    return near(out, x, y).shade;
  };

  it("в начале за первым кольцом ряби нет (K101 на 10–25 %: край в 0,08–0,1 полудиагонали за ним, дальше белое)", () => {
    for (const [t, lead] of [[0.1, 0.153], [0.2, 0.215], [0.25, 0.255]]) {
      for (const deg of [-135, -90, 90, 180]) {
        for (let r = lead + 0.13; r < 0.48; r += 0.01) expect(Math.abs(rayShade(t, r, deg))).toBeLessThan(0.03);
      }
    }
  });

  it("с 15 по 30 % у середины тёмное пятно со всех сторон, потом оно уходит кольцом (K101: снизу 0,77 на 15–33 px из 480 на 25 %)", () => {
    const darkest = (t: number, deg: number, from: number, to: number) => {
      let best = -1;
      for (let r = from; r <= to; r += 0.005) best = Math.max(best, rayShade(t, r, deg));
      return best;
    };
    expect(darkest(0.15, 90, 0, 0.05)).toBeGreaterThan(0.5);
    expect(darkest(0.15, 180, 0, 0.09)).toBeGreaterThan(0.5);
    expect(darkest(0.25, 90, 0.05, 0.12)).toBeGreaterThan(0.5);
    expect(darkest(0.25, 180, 0.1, 0.18)).toBeGreaterThan(0.4);
    expect(darkest(0.3, 90, 0.08, 0.14)).toBeGreaterThan(0.4);
  });

  it("слева и справа от центра колец почти не видно", () => {
    const out = seen(0.4);
    const row = Array.from({ length: out.cols + 1 }, (_, i) => grid(out, i, out.rows / 2).shade);
    expect(Math.max(...row)).toBeLessThan(0.05);
  });

  it("на 10 % у центра густо-чёрное кольцо сверху, к 85 % волны почти гаснут", () => {
    const ring = darkest(0.1, true, 0.02, 0.25);
    expect(ring.shade).toBeGreaterThan(0.75);
    expect(Math.abs(ring.r - 0.153)).toBeLessThan(0.04);
    expect(Math.max(...all(seen(0.85)).map((p) => p.shade))).toBeLessThan(0.12);
  });

  it("на 10 % первое кольцо тёмное и сбоку, к 40 % — только сверху и снизу", () => {
    const side = (t: number) => {
      const out = seen(t);
      return Math.max(...Array.from({ length: out.cols / 2 }, (_, i) => grid(out, i, out.rows / 2).shade));
    };
    expect(side(0.1)).toBeGreaterThan(0.5);
    expect(side(0.4)).toBeLessThan(0.05);
  });

  it("за первым кольцом ещё слабые кольца с растущим шагом: на 55 % до 0,7 полудиагонали (K101: 153 и 192 px из 275)", () => {
    // Лучи из центра влево-вниз и влево-вверх (под 30° к горизонту), как в замере записи.
    const along = (up: boolean, from: number, to: number) => {
      const out = seen(0.55);
      let best = { r: 0, shade: -1 };
      for (let r = from; r <= to; r += 0.005) {
        const x = 960 - r * reach * Math.cos(Math.PI / 6), y = 540 + (up ? -1 : 1) * r * reach * Math.sin(Math.PI / 6);
        const shade = near(out, x, y).shade;
        if (shade > best.shade) best = { r, shade };
      }
      return best;
    };
    const outer = along(false, 0.5, 0.62), far = along(true, 0.62, 0.74);
    expect(Math.abs(outer.r - 0.556)).toBeLessThan(0.04);
    expect(Math.abs(far.r - 0.698)).toBeLessThan(0.05);
    expect(outer.shade).toBeGreaterThan(0.04);
    expect(far.shade).toBeGreaterThan(0.01);
    expect(far.shade).toBeLessThan(outer.shade);
  });

  it("внешнее кольцо на 55–70 % — около трети ведущего, на 40 % его нет (K101 влево-вверх: 192:8 при 123:31, 219:6 при 144:20; на 40 % за 99 px пусто)", () => {
    const along = (t: number, from: number, to: number) => {
      const out = seen(t);
      let best = { r: 0, shade: -1 };
      for (let r = from; r <= to; r += 0.005) {
        const x = 960 - r * reach * Math.cos(Math.PI / 6), y = 540 - r * reach * Math.sin(Math.PI / 6);
        const shade = near(out, x, y).shade;
        if (shade > best.shade) best = { r, shade };
      }
      return best;
    };
    for (const [t, lead] of [[0.55, 0.447], [0.7, 0.524]]) {
      const first = along(t, lead - 0.04, lead + 0.04), far = along(t, lead + 0.21, lead + 0.3);
      expect(far.shade / first.shade, `${t}`).toBeGreaterThan(0.2);
      expect(far.shade / first.shade, `${t}`).toBeLessThan(0.5);
    }
    const first = along(0.4, 0.32, 0.4), far = along(0.4, 0.57, 0.66);
    expect(far.shade / first.shade).toBeLessThan(0.15);
  });
});

describe("«Капля» по шахматке K (замер J, Keynote 14.5): преломляется только старый слайд", () => {
  const reach = Math.hypot(960, 540);
  /** Насколько дальше от центра (в долях полудиагонали) вершина берёт картинку, чем стоит. */
  const radialShift = (m: SceneMesh, i: number) => {
    const p = at(m, i), d = Math.hypot(p.px - 960, p.py - 540);
    return (Math.hypot(p.u * 1920 - 960, p.v * 1080 - 540) - d) / reach;
  };

  it("новый слайд без сдвига и линзы; доля нового — t везде, кроме места над серединой на 3–15 %", () => {
    // Одна проверка на t вместо четырёх expect на каждую из ≈58 тыс. вершин: под общей нагрузкой тест не укладывался в 5 с.
    for (const t of [0.06, 0.1, 0.3, 0.5, 0.8]) {
      const points = all(of(dropletScene(t, stage), "incoming"));
      const core = (p: { px: number; py: number }) => {
        const d = Math.hypot(p.px - 960, p.py - 540);
        return t < 0.15 && d < 0.09 * reach && p.py - 540 < 0.5 * d + 1;
      };
      const off = points.filter(
        (p) =>
          Math.abs(p.u - p.px / 1920) > 5e-5 ||
          Math.abs(p.v - p.py / 1080) > 5e-5 ||
          (!core(p) && Math.abs(p.alpha - t) > 5e-6),
      );
      expect(points.length, `t=${t}`).toBeGreaterThan(50000);
      expect(off.slice(0, 3), `t=${t}`).toEqual([]);
    }
  });

  it("с 6 по 12 % чёрная плитка 106 px остаётся одним пятном у центра, без лепестков вокруг (K: на 8 % лепестков нет)", () => {
    for (const t of [0.06, 0.08, 0.1, 0.12]) {
      const field = dropletField(t, stage);
      let farthest = 0;
      for (let x = -240; x <= 240; x += 2) {
        for (let y = -240; y <= 240; y += 2) {
          const p = field.at(960.5 + x, 540.5 + y);
          if (Math.abs(p.u * 1920 - 960) < 53 && Math.abs(p.v * 1080 - 540) < 53) farthest = Math.max(farthest, Math.hypot(x, y));
        }
      }
      // Прежняя волна тянула углы плитки лепестками на 136–150 px от центра.
      expect(farthest, `t=${t}`).toBeLessThan(60);
    }
  });

  it("на 30 % волна заворачивает картинку по бокам шире, чем сверху и снизу (K: скобки слева и справа, как 16:9)", () => {
    const field = dropletField(0.3, stage);
    const folds = (ax: number, ay: number) => {
      let last = -Infinity, n = 0;
      for (let r = 1; r < 400; r += 0.5) {
        const p = field.at(960 + ax * r, 540 + ay * r);
        const along = (p.u * 1920 - 960) * ax + (p.v * 1080 - 540) * ay;
        if (along < last - 1e-6) n++;
        last = along;
      }
      return n;
    };
    // Шаги по 0,5 px, где выборка идёт назад: по горизонтали ≈116 px, по вертикали ≈68.
    expect(folds(1, 0)).toBeGreaterThan(200);
    expect(folds(0, 1)).toBeLessThan(0.65 * folds(1, 0));
  });

  it("старый слайд на 50 % сдвинут волной до ≈0,039 полудиагонали, по горизонтали в 1,2 раза сильнее, по вертикали — в 0,675", () => {
    const out = of(dropletScene(0.5, stage), "outgoing");
    const centreRow = (out.rows / 2) * (out.cols + 1), centreCol = out.cols / 2;
    const across = Array.from({ length: out.cols + 1 }, (_, c) => Math.abs(radialShift(out, centreRow + c)));
    const down = Array.from({ length: out.rows + 1 }, (_, r) => Math.abs(radialShift(out, r * (out.cols + 1) + centreCol)));
    expect(Math.max(...across)).toBeGreaterThan(0.04);
    expect(Math.max(...across)).toBeLessThan(0.0475);
    expect(Math.max(...down)).toBeGreaterThan(0.022);
    expect(Math.max(...down)).toBeLessThan(0.0265);
    // Ведущее кольцо на 50 %: 0,418 полудиагонали (DROPLET_LEAD), там cos фазы = 1.
    const row = Math.round(((540 + 0.418 * reach) / 1080) * out.rows);
    expect(radialShift(out, row * (out.cols + 1) + out.cols / 2)).toBeLessThan(-0.018);
  });

  it("в самой середине старый слайд не сдвигается волной (K: у центра сдвиг сходит на нет)", () => {
    const out = of(dropletScene(0.5, stage), "outgoing");
    expect(Math.abs(radialShift(out, (out.rows / 2) * (out.cols + 1) + out.cols / 2 + 1))).toBeLessThan(0.002);
  });

  it("тень на весь кадр: старый и новый слайды темнеют одинаково (шахматка K: в тёмных кольцах цвета нового в 2–5 раз меньше t; K101 на 11,7 %: под серпом плитки нового не видно)", () => {
    for (const t of [0.083, 0.117, 0.4]) {
      const s = dropletScene(t, stage);
      const out = of(s, "outgoing").vertices, into = of(s, "incoming").vertices;
      let differ = 0, darkest = 0;
      for (let k = 0; k < out.length; k += SCENE_VERTEX) {
        if (Math.abs(out[k + 6] - into[k + 6]) > 1e-6) differ++;
        darkest = Math.max(darkest, out[k + 6]);
      }
      expect(differ, `t=${t}`).toBe(0);
      expect(darkest, `t=${t}`).toBeGreaterThan(0.2);
      // Чёрный на белом не чернее, чем было: 1 − t (K101 чёрный ≈0,88 на 11,7 %).
      expect(darkest, `t=${t}`).toBeLessThanOrEqual(1 - t + 1e-6);
    }
  });

  it("над серединой на 4–12 % новый слайд вчетверо слабее t (K101: над плиткой белое; шахматка K: цвета нового ×0,3–0,5), под серединой и вдали — t", () => {
    const share = (t: number, x: number, y: number) => near(of(dropletScene(t, stage), "incoming"), x, y).alpha;
    for (const t of [0.05, 0.083, 0.1]) {
      expect(share(t, 960, 500), `t=${t} сверху`).toBeLessThan(0.3 * t);
      expect(share(t, 935, 515), `t=${t} сверху наискось`).toBeLessThan(0.3 * t);
      expect(share(t, 960, 580), `t=${t} снизу`).toBeCloseTo(t, 4);
      expect(share(t, 960, 380), `t=${t} вдали сверху`).toBeCloseTo(t, 4);
    }
    expect(share(0.2, 960, 500)).toBeCloseTo(0.2, 4);
  });

  it("блики — белый слой поверх: сверху у центра на 15 % почти белые, снизу слабее, в начале и конце их нет", () => {
    const glint = (t: number) => of(dropletScene(t, stage), "color");
    const g = glint(0.15);
    expect(g.blend).toBe(true);
    expect(g.color).toEqual([1, 1, 1]);
    const half = (up: boolean) => Math.max(...all(g).filter((p) => (up ? p.py < 540 : p.py > 540)).map((p) => p.alpha));
    expect(half(true)).toBeGreaterThan(0.7);
    expect(half(false)).toBeLessThan(0.8 * half(true));
    for (const t of [0, 1]) expect(Math.max(...all(glint(t)).map((p) => p.alpha))).toBe(0);
  });
});

describe("«Капля» на 5–20 % против K101 (замер J, лучи из центра, 1440 px)", () => {
  it("на 3–7 % старый слайд у колец не тянется к середине: у концов колец нет копии плитки (фильм j-drop60 на 5 %)", () => {
    for (const t of [0.03, 0.04, 0.05, 0.07]) {
      const f = dropletField(t, stage);
      for (let deg = 0; deg < 360; deg += 10) for (let r = 60; r <= 140; r += 4) {
        const a = (deg * Math.PI) / 180, p = f.at(960 + r * Math.cos(a), 540 + r * Math.sin(a));
        expect(Math.hypot(p.u * 1920 - 960, p.v * 1080 - 540), `t=${t} ${deg}° r=${r}`).toBeGreaterThan(r - 0.01);
      }
    }
  });

  it("показ: пока есть тонкие кольца, серп и шар (до 28,5 %), сетка в середине ±260 px не реже 3,1 px, по краям не реже 15 px — край не зубчатый, как в фильме", () => {
    for (const t of [0.05, 0.1, 0.14, 0.2, 0.25, 0.28]) {
      const out = of(dropletScene(t, stage), "outgoing");
      // Номера вершин 16-битные: больше 65 536 точек рвут кадр.
      expect((out.cols + 1) * (out.rows + 1)).toBeLessThanOrEqual(65536);
      const xs = Array.from({ length: out.cols + 1 }, (_, c) => grid(out, c, 0).px);
      const ys = Array.from({ length: out.rows + 1 }, (_, r) => grid(out, 0, r).py);
      const steps = (line: number[], mid: number, near: boolean) =>
        line.slice(1).map((v, i) => [v - line[i], Math.abs((v + line[i]) / 2 - mid)]).filter(([, d]) => (near ? d < 260 : d >= 260)).map(([s]) => s);
      for (const [line, mid] of [[xs, 960], [ys, 540]] as const) {
        expect(Math.max(...steps(line, mid, true)), `t=${t}`).toBeLessThan(3.1);
        expect(Math.max(...steps(line, mid, false)), `t=${t}`).toBeLessThan(15);
      }
    }
    const late = of(dropletScene(0.3, stage), "outgoing");
    expect(late.cols * late.rows).toBeLessThanOrEqual(320 * 180);
  });

  const reach = Math.hypot(960, 540), px = (p: number) => (p / 826) * reach;
  const fields = new Map<number, ReturnType<typeof dropletField>>();
  const field = (t: number) => fields.get(t) ?? fields.set(t, dropletField(t, stage)).get(t)!;
  /** Тень по лучу из центра под углом `deg` (0 — вправо, 90 — вниз) на расстоянии `r` px из 1440. */
  const along = (t: number, deg: number, r: number) => {
    const a = (deg * Math.PI) / 180;
    return field(t).at(960 + px(r) * Math.cos(a), 540 + px(r) * Math.sin(a));
  };
  const dark = (t: number, deg: number, r: number) => along(t, deg, r).shade > 0.8;
  const light = (t: number, deg: number, r: number) => along(t, deg, r).shade < 0.15;

  /** Откуда в старом слайде берётся точка луча, px из 1440 от центра (квадрат слайда K101 — ±38 px). */
  const source = (t: number, deg: number, r: number) => {
    const p = along(t, deg, r);
    return (Math.hypot(p.u * 1920 - 960, p.v * 1080 - 540) / reach) * 826;
  };
  /** Видимая тень на белом под полупрозрачным новым слайдом. */
  const seen = (t: number, deg: number, r: number) => along(t, deg, r).shade * (1 - t);

  it("на 11–15 % ранние кольца сливаются в сплошную чёрную дугу: сверху и сбоку чёрная, книзу бледнеет и под 40–45° обрывается (K101, лучи 1440 px)", () => {
    // 10 %: между тонкими кольцами сбоку ещё белое (K 0,04).
    expect(seen(0.1, 180, 115)).toBeLessThan(0.1);
    // 11,7 %: сбоку чёрная полоса 107–148 px (K 0,89), на 20° ниже горизонта 0,6.
    expect(seen(0.117, 180, 112)).toBeGreaterThan(0.8);
    expect(seen(0.117, 180, 140)).toBeGreaterThan(0.8);
    expect(seen(0.117, 160, 125)).toBeGreaterThan(0.5);
    expect(seen(0.117, 160, 125)).toBeLessThan(0.75);
    // 13,3–14,2 %: полоса 123–152 px сбоку и сверху чёрная (K 0,88), на 40° ниже горизонта её уже нет.
    expect(seen(0.14, 180, 140)).toBeGreaterThan(0.8);
    expect(seen(0.14, 210, 135)).toBeGreaterThan(0.8);
    expect(seen(0.14, 220, 145)).toBeGreaterThan(0.8);
    expect(seen(0.14, 140, 132)).toBeLessThan(0.1);
    // 16,7 %: сплошной дуги сбоку уже нет (остаётся бледное кольцо волн — у K там белое, см. список отличий).
    expect(seen(0.167, 180, 150)).toBeLessThan(0.2);
  });

  it("ореол к 10 % сужается: 30 px из 1440 на 4 %, 18 на 6,7 %, 10 на 10 % (K101 вниз; сила та же)", () => {
    expect(seen(0.067, 90, 156)).toBeGreaterThan(0.3);
    expect(seen(0.067, 90, 136)).toBeLessThan(0.08);
    expect(seen(0.067, 90, 176)).toBeLessThan(0.08);
    expect(seen(0.1, 90, 176)).toBeGreaterThan(0.08);
    expect(seen(0.1, 90, 160)).toBeLessThan(0.05);
    expect(seen(0.1, 90, 192)).toBeLessThan(0.05);
  });

  it("на 0–12 % за кольцами бледный серый ореол — только снизу и наискось, сбоку его нет (K101: 4 % вниз 0,58 на 136 px)", () => {
    expect(seen(0.04, 90, 136)).toBeGreaterThan(0.45);
    expect(seen(0.04, 90, 136)).toBeLessThan(0.7);
    expect(seen(0.04, 135, 136)).toBeGreaterThan(0.3);
    expect(seen(0.04, 135, 136)).toBeLessThan(0.55);
    expect(seen(0.04, 180, 136)).toBeLessThan(0.05);
    expect(seen(0.04, 90, 175)).toBeLessThan(0.05);
    expect(seen(0.07, 90, 156)).toBeGreaterThan(0.25);
    expect(seen(0.07, 90, 156)).toBeLessThan(0.5);
    expect(seen(0.14, 90, 190)).toBeLessThan(0.05);
  });

  it("на 15–19 % у середины шар: квадрат уменьшен, по бокам белые просветы, тёмный обод, верх в тени, за шаром чисто (K101)", () => {
    // 15 %: шар 44 px, квадрат до 10 px, белое 12–26.
    expect(source(0.15, 0, 6)).toBeLessThan(38);
    expect(source(0.15, 0, 18)).toBeGreaterThan(38);
    // 19 %: шар 60 px, квадрат до 20, белое 20–44, обод 44–60, за шаром белый зазор до серпа.
    expect(source(0.19, 0, 10)).toBeLessThan(38);
    expect(source(0.19, 0, 32)).toBeGreaterThan(38);
    expect(along(0.19, 0, 52).shade).toBeGreaterThan(0.5);
    expect(seen(0.19, 270, 40)).toBeGreaterThan(0.7);
    expect(along(0.19, 0, 66).shade).toBeLessThan(0.15);
    // Мягкий край шара — 7 px снаружи (до 67), дальше выборка уже вне квадрата.
    expect(source(0.19, 0, 70)).toBeGreaterThan(38);
  });

  it("край шара мягкий на несколько px: на сетке показа он не зубчатый, как в фильме (пара R на 25–28 %)", () => {
    // 25 %: шар 95 px из 1440; внутри у края выборка за центром, снаружи — на месте. Резкий край — скачок ≈130 px за 1 px.
    for (const t of [0.19, 0.25, 0.27]) {
      let jump = 0;
      for (let r = 40; r < 110; r += 1) jump = Math.max(jump, Math.abs(source(t, 0, r + 1) - source(t, 0, r)));
      expect(jump, `t=${t}`).toBeLessThan(45);
    }
  });

  it("на 8,3 % сбоку два тонких резких кольца — 77–87 и 121–131 px, между ними и за ними светло (у нас было одно широкое)", () => {
    // Посередине кольца светлая нить, как у K (107 из 255), поэтому — по краям.
    for (const r of [80, 88, 124]) expect(dark(0.083, 180, r), `r=${r}`).toBe(true);
    for (const r of [70, 95, 105, 115, 140]) expect(light(0.083, 180, r), `r=${r}`).toBe(true);
  });

  it("на 5 и 10 % кольца там же, где у K (49–64 и 94–107; 91–102 и 129–141 px)", () => {
    for (const r of [53, 59, 96, 104]) expect(dark(0.05, 180, r), `5 % r=${r}`).toBe(true);
    for (const r of [78, 120]) expect(light(0.05, 180, r), `5 % r=${r}`).toBe(true);
    for (const r of [96, 135]) expect(dark(0.1, 180, r), `10 % r=${r}`).toBe(true);
    for (const r of [115, 150]) expect(light(0.1, 180, r), `10 % r=${r}`).toBe(true);
  });

  it("на 8,3 % на 20° вверх между кольцами темно, а внизу кольца гаснут", () => {
    for (const r of [90, 105, 118]) expect(dark(0.083, 200, r), `вверх r=${r}`).toBe(true);
    for (const r of [84, 126]) expect(light(0.083, 90, r), `вниз r=${r}`).toBe(true);
  });

  it("на 5–10 % под серединой чёрное пятно до 42/71/83 px, над серединой белый слайд без тени и блика (не серый квадрат)", () => {
    for (const [t, edge] of [[0.05, 42], [0.083, 71], [0.1, 83]]) {
      for (const r of [t < 0.1 ? 15 : 25, edge - 8]) expect(dark(t, 90, r), `t=${t} r=${r}`).toBe(true);
      expect(light(t, 90, edge + 8), `t=${t} за краем`).toBe(true);
      for (const r of [15, 40]) {
        const p = along(t, 270, r);
        expect(p.shade + p.white, `t=${t} верх r=${r}`).toBeLessThan(0.02);
      }
    }
  });

  it("на 15–20 % снизу чёрный серп шириной 64 px: 54–118 на 15 %, 86–148 на 20 % (у нас был серый и мягкий)", () => {
    for (const [t, inner, outer] of [[0.15, 54, 118], [0.2, 86, 148]]) {
      for (const deg of [60, 90]) {
        for (const r of [inner + 8, (inner + outer) / 2, outer - 8]) expect(along(t, deg, r).shade, `t=${t} ${deg}° r=${r}`).toBeGreaterThan(0.95);
        expect(light(t, deg, outer + 10), `t=${t} ${deg}° за краем`).toBe(true);
      }
    }
  });
});

describe("«Конфетти»: хеш кусочков и буфер вершин", () => {
  it("задержка, разлёт и падение кусочков совпадают с эталоном confettiPieces (тот же сверяет фильм)", () => {
    expect(confettiPieces.length).toBeGreaterThan(0);
    for (const { index, delay, vx, drop } of confettiPieces) {
      const piece = CONFETTI_PIECES[index];
      expect(piece.delay).toBeCloseTo(delay, 5);
      expect(piece.vx).toBeCloseTo(vx, 5);
      expect(piece.drop).toBeCloseTo(drop, 5);
    }
  });

  it("кадры одного перехода пишут в один буфер, а не выделяют новый", () => {
    const buffer = confettiBuffer();
    const first = of(confettiScene(false, 0.3, stage, buffer), "confetti").vertices;
    const second = of(confettiScene(false, 0.6, stage, buffer), "confetti").vertices;
    expect(first).toBe(buffer);
    expect(second).toBe(buffer);
    expect(Array.from(buffer.slice(0, SCENE_VERTEX))).toEqual(Array.from(of(confettiScene(false, 0.6, stage), "confetti").vertices.slice(0, SCENE_VERTEX)));
  });
});

describe("«Конфетти» на WebGL (G1, Keynote 14.5): старый слайд рассыпается кувыркающимися кусочками", () => {
  it("под крошками новый слайд вырастает из 0,88 на чёрном", () => {
    const back = (t: number) => {
      const m = of(confettiScene(false, t, stage), "incoming");
      return [grid(m, 0, 0), grid(m, 1, 1)];
    };
    const [a, b] = back(0.0002);
    expect(a.px).toBeCloseTo(960 - 0.88 * 960, 1);
    expect(b.py).toBeCloseTo(540 + 0.88 * 540, 1);
    expect(back(0.8)[0].px).toBeCloseTo(0, 1);
  });

  it("в самом начале — старый слайд целиком", () => {
    const s = confettiScene(true, 0, stage);
    expect(s.map((m) => m.source)).toEqual(["outgoing"]);
  });

  it("крошки — видимые кусочки сетки 112×63: только они в буфере, четыре вершины на кусочек, цвет из его середины", () => {
    const m = of(confettiScene(false, 0.02, stage), "confetti");
    expect(m.tiles).toBe(true);
    const shown = CONFETTI_PIECES.filter((p) => p.keep < CONFETTI_KEEP).length;
    expect(m.cols * m.rows).toBe(shown);
    expect(m.vertices.length).toBe(shown * 4 * SCENE_VERTEX);
    const first = CONFETTI_PIECES.findIndex((p) => p.keep < CONFETTI_KEEP);
    const corners = [0, 1, 2, 3].map((i) => at(m, i));
    for (const c of corners) {
      expect(c.u).toBeCloseTo(((first % 112) + 0.5) / 112, 6);
      expect(c.v).toBeCloseTo((Math.floor(first / 112) + 0.5) / 63, 6);
    }
    // Кусочек ещё у своего места.
    const cx = corners.reduce((s, c) => s + c.px, 0) / 4;
    expect(cx).toBeCloseTo(((first % 112) + 0.5) * (1920 / 112), -1.5);
  });

  it("с тяжестью крошки падают вниз, без неё — разлетаются почти на месте; к концу гаснут все", () => {
    const drop = (gravity: boolean) => {
      const m = of(confettiScene(gravity, 0.3, stage), "confetti");
      const n = m.cols * m.rows;
      let sum = 0;
      for (let i = 0; i < n; i++) {
        const row = Math.round(at(m, i * 4).v * 63 - 0.5);
        const cy = [0, 1, 2, 3].reduce((s, k) => s + at(m, i * 4 + k).py, 0) / 4;
        sum += cy - (row + 0.5) * (1080 / 63);
      }
      return sum / n;
    };
    expect(drop(true)).toBeGreaterThan(40);
    expect(Math.abs(drop(false))).toBeLessThan(10);
    expect(Math.max(...all(of(confettiScene(true, 1, stage), "confetti")).map((p) => p.alpha))).toBe(0);
  });

  // Целая часть оттенка / 1000 — множитель цвета светлых мест слайда (яркость кусочка на белом).
  const livePieces = (t: number) => {
    const m = of(confettiScene(false, t, stage), "confetti");
    return Array.from({ length: m.cols * m.rows }, (_, i) => [0, 1, 2, 3].map((k) => at(m, i * 4 + k))).filter((c) => c[0].alpha > 0);
  };
  const pieceArea = (c: ReturnType<typeof livePieces>[number]) => Math.hypot(c[1].px - c[0].px, c[1].py - c[0].py) * Math.hypot(c[2].px - c[1].px, c[2].py - c[1].py);
  const pieceBright = (c: ReturnType<typeof livePieces>[number]) => Math.floor(c[0].shade + 0.0005) / 1000;

  it("кусочки как у Keynote (K101, пара R): крупные кувыркающиеся квадратики ≈18×12 px (не тонкие иглы), густота и тон как у K101", () => {
    const early = livePieces(0.1);
    expect(early.length / (112 * 63)).toBeGreaterThan(0.45);
    expect(early.length / (112 * 63)).toBeLessThan(0.65);
    const side = (c: ReturnType<typeof livePieces>[number], k: number) => Math.hypot(c[k + 1].px - c[k].px, c[k + 1].py - c[k].py);
    // Длинная сторона ≈21 px вначале; при кувыркании есть и квадратные/широкие грани (>=0,45), и тонкие ребром (<0,25).
    for (const c of early) expect(side(c, 0)).toBeGreaterThan(14);
    const late = livePieces(0.7);
    const ratios = late.map((c) => side(c, 1) / side(c, 0)).sort((a, b) => a - b);
    const medianAspect = ratios[Math.floor(ratios.length / 2)];
    const chunky = ratios.filter((r) => r >= 0.45).length / ratios.length;
    const edgeOn = ratios.filter((r) => r < 0.25).length / ratios.length;
    // При прежних 0,62×0,21 медиана отношения сторон была 0,25 и 0 % кусочков >= 0,45.
    expect(medianAspect).toBeGreaterThan(0.42);
    expect(medianAspect).toBeLessThan(0.65);
    expect(chunky).toBeGreaterThan(0.45);
    expect(edgeOn).toBeGreaterThan(0.1);
    expect(late.reduce((s, c) => s + pieceArea(c), 0) / late.length).toBeGreaterThan(115);
    // Тон: в среднем тёмно-серые, ребром почти чёрные.
    const bright = early.map(pieceBright);
    expect(bright.reduce((a, b) => a + b, 0) / bright.length).toBeLessThan(0.45);
    expect(Math.min(...bright)).toBeLessThan(0.25);
  });

  it("к концу кусочки мельчают и бледнеют, как у Keynote (K101: доля кусочков 0,46 на 10 % → 0,18 на 70 %)", () => {
    const meanAlpha = (t: number) => { const l = livePieces(t); return l.reduce((s, c) => s + c[0].alpha, 0) / l.length; };
    const meanArea = (t: number) => { const l = livePieces(t); return l.reduce((s, c) => s + pieceArea(c), 0) / l.length; };
    expect(meanAlpha(0.7) / meanAlpha(0.1)).toBeLessThan(0.75);
    expect(meanArea(0.7) / meanArea(0.1)).toBeLessThan(0.7);
  });

  it("на 40–85 % кусочки крупные и серые, как у Keynote (K101 против M123: пятна в 1,6 раза крупнее, чернота та же)", () => {
    const meanArea = (t: number) => { const l = livePieces(t); return l.reduce((s, c) => s + pieceArea(c), 0) / l.length; };
    const meanBright = (t: number) => { const l = livePieces(t); return l.reduce((s, c) => s + pieceBright(c), 0) / l.length; };
    // Прежние щепочки: 47 px² на 40 %, 27 px² на 85 %, светлота 0,37.
    expect(meanArea(0.4)).toBeGreaterThan(65);
    expect(meanArea(0.85)).toBeGreaterThan(38);
    expect(meanBright(0.7)).toBeGreaterThan(0.42);
  });

  it("на 70–85 % кусочки мельчают медленнее и светлее, как у Keynote (K101 против M123: на 80 % пятна 6,2 против 4,0 px², на 40 % равны)", () => {
    const meanArea = (t: number) => { const l = livePieces(t); return l.reduce((s, c) => s + pieceArea(c), 0) / l.length; };
    const meanBright = (t: number) => { const l = livePieces(t); return l.reduce((s, c) => s + pieceBright(c), 0) / l.length; };
    expect(meanArea(0.8) / meanArea(0.4)).toBeGreaterThan(0.75);
    expect(meanArea(0.8) / meanArea(0.4)).toBeLessThan(0.95);
    expect(meanBright(0.8)).toBeGreaterThan(0.53);
  });

  it("клочки темнят белое плавно до конца, как у Keynote (K101: 0,081 на 40 %, 0,045 на 70 %, 0,031 на 85 %)", () => {
    const darkening = (t: number) => livePieces(t).reduce((sum, c) => sum + c[0].alpha * (1 - pieceBright(c)) * pieceArea(c), 0) / (1920 * 1080);
    const d40 = darkening(0.4);
    expect(d40).toBeGreaterThan(0.05);
    expect(d40).toBeLessThan(0.12);
    expect(darkening(0.7) / d40).toBeGreaterThan(0.4);
    expect(darkening(0.7) / d40).toBeLessThan(0.85);
    expect(darkening(0.85) / d40).toBeGreaterThan(0.18);
    expect(darkening(0.85) / d40).toBeLessThan(0.5);
    // На 85 % большинство кусочков ещё живы (у K101 поле не редеет вдвое, как при life 0,72..0,96).
    expect(livePieces(0.85).length / livePieces(0.4).length).toBeGreaterThan(0.85);
  });

  it("кусочки разлетаются вразнобой, без правильной сетки (пары R M123: диагонали на 10 %, столбики на 70 %)", () => {
    const [C, R] = [112, 63];
    for (const t of [0.1, 0.7]) {
      const m = of(confettiScene(false, t, stage), "confetti");
      // Сдвиг кусочка от своего места по x — случайная величина; у правильной сетки в спектре есть острый пик.
      // Невидимых кусочков в буфере нет: их клетки — среднее, то есть нуль в спектре.
      const cell = new Map<number, number>();
      for (let i = 0; i < m.cols * m.rows; i++) {
        const c = at(m, i * 4), gx = Math.round(c.u * C - 0.5), gy = Math.round(c.v * R - 0.5);
        cell.set(gy * C + gx, [0, 1, 2, 3].reduce((s, k) => s + at(m, i * 4 + k).px, 0) / 4 - (gx + 0.5) * (1920 / C));
      }
      const mean = [...cell.values()].reduce((a, b) => a + b, 0) / cell.size;
      const dx = Array.from({ length: C * R }, (_, i) => cell.get(i) ?? mean);
      // Двумерный спектр по строкам, затем по столбцам.
      const re1 = new Float64Array(C * R), im1 = new Float64Array(C * R);
      for (let y = 0; y < R; y++) for (let k = 0; k < C; k++) {
        let a = 0, b = 0;
        for (let x = 0; x < C; x++) { const v = dx[y * C + x] - mean, f = (-2 * Math.PI * k * x) / C; a += v * Math.cos(f); b += v * Math.sin(f); }
        re1[y * C + k] = a; im1[y * C + k] = b;
      }
      const power: number[] = [];
      for (let k = 0; k < C; k++) for (let l = 0; l < R; l++) {
        let a = 0, b = 0;
        for (let y = 0; y < R; y++) { const f = (-2 * Math.PI * l * y) / R, c = Math.cos(f), s = Math.sin(f); a += re1[y * C + k] * c - im1[y * C + k] * s; b += re1[y * C + k] * s + im1[y * C + k] * c; }
        if (k || l) power.push(a * a + b * b);
      }
      const avg = power.reduce((a, b) => a + b, 0) / power.length;
      // У белого шума на 7 тыс. частот наибольший пик — около ln(7000) ≈ 9 средних.
      expect(Math.max(...power) / avg).toBeLessThan(20);
    }
  });

  it("индексы кусочков: два треугольника на четыре вершины", () => {
    expect([...tileIndices(2)]).toEqual([0, 1, 3, 1, 2, 3, 4, 5, 7, 5, 6, 7].map((n) => n));
  });
});

describe("«Перелистывание» на WebGL (кадры K105): страница скручивается трубкой из угла", () => {
  const page = (dir: "left" | "right" | "up" | "down", t: number) => of(pageFlipScene(dir, t, stage), "page");

  it("до 45 % пути страница лежит ровно; новый слайд под ней", () => {
    const s = pageFlipScene("left", 0.3, stage);
    expect(s.map((m) => m.source)).toEqual(["incoming", "page"]);
    const m = page("left", 0.3);
    for (const p of all(m)) expect(p.z).toBeCloseTo(0, 6);
    const br = grid(m, m.cols, m.rows);
    expect([br.px, br.py]).toEqual([expect.closeTo(1920, 3), expect.closeTo(1080, 3)]);
  });

  it("«Влево»: правый нижний угол поднят и перевёрнут, левый верхний на месте; трубка не выше 2,2r (без плоского оборота; дальше одного витка бумага стянута в линию сгиба)", () => {
    const m = page("left", 0.7);
    const tl = grid(m, 0, 0), br = grid(m, m.cols, m.rows);
    expect([tl.px, tl.py, tl.z]).toEqual([expect.closeTo(0, 3), expect.closeTo(0, 3), expect.closeTo(0, 6)]);
    // Угол дальше одного витка — в трубке, стянут в линию сгиба; рядом по нижнему краю бумага поднята.
    expect(br.z).toBeLessThanOrEqual(0);
    expect(br.px).toBeLessThan(1900);
    expect(Math.min(...Array.from({ length: m.cols + 1 }, (_, col) => grid(m, col, m.rows).z))).toBeLessThan(0);
    const r = PAGE_RADIUS * 1920;
    // Глубина — к зрителю: чем выше над страницей, тем меньше z.
    expect(Math.min(...all(m).map((p) => p.z))).toBeGreaterThanOrEqual(-2.2 * r / 1920 - 1e-6);
  });

  it("вначале трубка толще, к 25 % обычная (K105 против M123, R)", () => {
    const r = PAGE_RADIUS * 1920;
    const top = (t: number) => Math.max(...all(page("left", t)).map((p) => -p.z * 1920));
    expect(top(0.55)).toBeGreaterThan(2.5 * r);
    expect(top(0.7)).toBeLessThan(2.2 * r);
  });

  it("вначале конус короткий и острый с обоих концов: толще всего посередине, у нижнего угла сходит на нет (K105 через 0,1 и 0,2 с от видимого начала)", () => {
    // Ширина загиба по строке кадра: от левого до правого края поднятой или затенённой бумаги.
    const width = (t: number, y: number) => {
      const xs = all(page("left", t)).filter((p) => (p.z < -1e-6 || Math.abs(p.shade) > 0.03) && Math.abs(p.py - y) <= 8).map((p) => p.px);
      return xs.length ? Math.max(...xs) - Math.min(...xs) : 0;
    };
    // K105 через 0,1 с: 85 → 210 → 174 → 5 px на строках 660, 780, 900, 1020; через 0,2 с: 166 на 660, 9 у низа.
    expect(width(0.5, 780)).toBeGreaterThan(160);
    expect(width(0.5, 1020)).toBeLessThan(30);
    expect(width(0.55, 660)).toBeGreaterThan(140);
    expect(width(0.55, 1020)).toBeLessThan(40);
  });

  it("на 10 % загиб — гладкий конус, широкий книзу: узкий у вершины, самый широкий на 780–900 (K105: 14 → 85 → 210 → 174 на строках 540–900; у нас было веретено 35 → 136 → 195 → 141)", () => {
    const width = (t: number, y: number) => {
      const xs = all(page("left", t)).filter((p) => (p.z < -1e-6 || Math.abs(p.shade) > 0.03) && Math.abs(p.py - y) <= 8).map((p) => p.px);
      return xs.length ? Math.max(...xs) - Math.min(...xs) : 0;
    };
    expect(width(0.5, 540)).toBeLessThan(25);
    expect(width(0.5, 660)).toBeLessThan(110);
    expect(width(0.5, 780)).toBeGreaterThan(180);
    expect(width(0.5, 900)).toBeGreaterThan(160);
    // На 0,55 у основания конус широкий (K105 на y=840: ≈282 px; раньше без откидывания было ≈130 px).
    expect(width(0.55, 840)).toBeGreaterThan(220);
  });

  it("в трубке один виток: край страницы не выходит из неё ступенями (у Keynote конец трубки гладкий; R M123 — зубцы у широкого конца)", () => {
    const r = PAGE_RADIUS * 1920;
    for (const dir of ["left", "right", "up", "down"] as const) {
      const m = page(dir, 0.71);
      for (const row of [0, m.rows]) {
        // Сколько раз край страницы вдоль строки снова поднимается над трубкой выше 1,2r — столько витков видно.
        let turns = 0, up = false;
        for (let col = 0; col <= m.cols; col++) {
          const lift = -grid(m, col, row).z * 1920;
          if (!up && lift > 1.2 * r) [up, turns] = [true, turns + 1];
          if (up && lift < 0.1 * r) up = false;
        }
        expect(turns, `${dir}, строка ${row}`).toBeLessThanOrEqual(1);
      }
    }
  });

  it("конец трубки гладкий: соседние точки сетки не прыгают по высоте (R M123 — ступеньки ≈10 px у нижнего края на 10–40 %)", () => {
    const r = PAGE_RADIUS * 1920;
    for (const dir of ["left", "right", "up", "down"] as const) {
      for (const t of [0.5, 0.6, 0.71]) {
        const m = page(dir, t);
        let worst = 0;
        for (let row = 0; row <= m.rows; row++) {
          for (let col = 0; col <= m.cols; col++) {
            const z = grid(m, col, row).z;
            if (col < m.cols) worst = Math.max(worst, Math.abs(grid(m, col + 1, row).z - z));
            if (row < m.rows) worst = Math.max(worst, Math.abs(grid(m, col, row + 1).z - z));
          }
        }
        expect(worst * 1920, `${dir}, t=${t}`).toBeLessThan(0.5 * r);
      }
    }
  });

  it("у сгиба оборот светлеет до плоской страницы: без скачка цвета, который у конца трубки шёл зубцами по клеткам (R M123)", () => {
    const r = PAGE_RADIUS * 1920;
    // Нижняя четверть — у широкого конца трубки, где она в полный радиус (узкий конус — у верхнего края).
    for (const dir of ["left", "right"] as const) {
      // Соседи по строке: плоская точка страницы и первая точка за сгибом — цвет почти один.
      const m = page(dir, 0.55), jumps: number[] = [];
      for (let row = Math.ceil(0.75 * m.rows); row <= m.rows; row++)
        for (let col = 0; col < m.cols; col++) {
          const [a, b] = [grid(m, col, row), grid(m, col + 1, row)];
          const [flat, bent] = a.z === 0 && a.shade === 0 ? [a, b] : [b, a];
          if (flat.z === 0 && flat.shade === 0 && bent.z < 0 && -bent.z * 1920 < 0.2 * r) jumps.push(bent.shade);
        }
      expect(jumps.length).toBeGreaterThan(0);
      expect(Math.max(...jumps), dir).toBeLessThan(0.15);
    }
  });

  it("трубка поперёк — градиент: передний край почти белый, задний у угла тёмно-серый (срез K105: 0,96 → 0,39)", () => {
    const k = pageFlipPace(0.7);
    const [nx, ny] = PAGE_FLIP.left.toward(k);
    const lifted = all(page("left", 0.7)).filter((p) => p.z < -1e-6);
    // Видимый слой — самый высокий: по нему свет переднего (дальше по ходу) и заднего края.
    const zmin = Math.min(...lifted.map((p) => p.z));
    const top = lifted.filter((p) => p.z < 0.5 * zmin);
    const along = (p: { px: number; py: number }) => p.px * nx + p.py * ny;
    const lead = top.reduce((a, b) => (along(b) > along(a) ? b : a)), trail = top.reduce((a, b) => (along(b) < along(a) ? b : a));
    expect(1 - lead.shade).toBeGreaterThan(0.85);
    expect(1 - trail.shade).toBeLessThan(0.55);
    expect(Math.max(...lifted.map((p) => p.shade))).toBeLessThanOrEqual(0.62 + 1e-6);
  });

  it("плоского оборота нет: вся поднятая страница — узкая трубка у сгиба (K105)", () => {
    const k = pageFlipPace(0.7);
    const [nx, ny] = PAGE_FLIP.left.toward(k);
    const lifted = all(page("left", 0.7)).filter((p) => p.z < -1e-6).map((p) => p.px * nx + p.py * ny);
    expect(lifted.length).toBeGreaterThan(100);
    expect(Math.max(...lifted) - Math.min(...lifted)).toBeLessThan(2.2 * PAGE_RADIUS * 1920);
  });

  it("сгиб с первого кадра под 45° и встаёт круче по ходу (замер линии сгиба K105 от видимого начала: 45°, 46°, 48°, 51°, 53°, 55°, 60° через 0,05…0,6 с; к концу ≈80°)", () => {
    const tilt = (k: number) => {
      const [nx, ny] = PAGE_FLIP.left.toward(k);
      return (Math.atan2(-nx, -ny) * 180) / Math.PI;
    };
    expect(tilt(0)).toBeCloseTo(44, 3);
    expect(tilt(0.246)).toBeCloseTo(46.3, 3);
    expect(tilt(0.332)).toBeCloseTo(51.3, 3);
    expect(tilt(0.507)).toBeCloseTo(60.4, 3);
    expect(tilt(1)).toBeCloseTo(80, 3);
    for (let k = 0.05; k <= 1; k += 0.05) expect(tilt(k)).toBeGreaterThanOrEqual(tilt(k - 0.05));
  });

  it("ход сгиба как у Keynote (K105 против M123): угол отрывается быстро, дальше почти ровно, трубка уходит в самом конце", () => {
    expect(pageFlipPace(0.45)).toBe(0);
    // K105: на первом видимом кадре сгиб уже на 0,22 хода (вершина конуса ещё внутри слайда), дальше ход как у Keynote по замеру линии сгиба.
    expect(pageFlipPace(0.465)).toBeCloseTo(0.2, 3);
    expect(pageFlipPace(0.5)).toBeCloseTo(0.246, 3);
    expect(pageFlipPace(0.6)).toBeCloseTo(0.332, 3);
    expect(pageFlipPace(0.75)).toBeCloseTo(0.507, 3);
    expect(pageFlipPace(0.8)).toBeCloseTo(0.6, 3);
    expect(pageFlipPace(0.95)).toBeCloseTo(0.8, 3);
    expect(pageFlipPace(1)).toBe(1);
    // Сгиб на 0,8 пути ещё у середины кадра: середина сцены по ходу не пройдена.
    const lifted = all(page("left", 0.8)).filter((p) => p.z < -1e-6);
    expect(Math.min(...lifted.map((p) => p.px))).toBeGreaterThan(300);
  });

  it("трубка ≈107 px в поперечнике на 1920 (K105 через 0,3…0,6 с от видимого начала: 99–112 px поперёк сгиба)", () => {
    expect(2 * PAGE_RADIUS * 1920).toBeGreaterThan(100);
    expect(2 * PAGE_RADIUS * 1920).toBeLessThan(112);
  });

  it("в начале загиб — конус: широкий ниже середины, острый к вершине на 0,9 ширины; правый край страницы ещё не тронут (K105 через 0,1 с: вершина (1725, 500))", () => {
    const m = page("left", 0.5);
    const lifted = all(m).filter((p) => p.z < -1e-6);
    expect(lifted.length).toBeGreaterThan(50);
    // Острый конец — у вершины: правее 0,9 ширины страница не поднята.
    expect(Math.max(...lifted.map((p) => p.px))).toBeLessThan(1760);
    const top = lifted.reduce((a, b) => (b.py < a.py ? b : a));
    expect(top.py).toBeGreaterThan(430);
    expect(top.py).toBeLessThan(570);
    // У вершины трубка тонкая, ниже середины кадра — в полный рост.
    const near = lifted.filter((p) => Math.hypot(p.px - 1728, p.py - 500) < 120);
    const wide = lifted.filter((p) => p.py > 700 && p.py < 900);
    const r = PAGE_RADIUS * 1920;
    expect(Math.min(...near.map((p) => p.z)) * 1920).toBeGreaterThan(-0.8 * r);
    expect(Math.min(...wide.map((p) => p.z)) * 1920).toBeLessThan(-1.6 * r);
  });

  it("вершина конуса — у края, где сгиб кончается узким концом, для всех направлений", () => {
    const edge = { left: (p: { px: number }) => p.px > 1760, right: (p: { px: number }) => p.px < 160, up: (p: { py: number }) => p.py > 1000, down: (p: { py: number }) => p.py < 80 };
    for (const dir of ["left", "right", "up", "down"] as const) {
      const lifted = all(page(dir, 0.5)).filter((p) => p.z < -1e-6);
      expect(lifted.length, dir).toBeGreaterThan(50);
      expect(lifted.filter(edge[dir]).length, dir).toBe(0);
    }
  });

  it("в конце страницы на сцене нет: вся ушла за край", () => {
    const m = page("left", 1);
    for (const p of all(m)) expect(p.z < -1e-6 || p.px < 0 || p.py < 0).toBe(true);
    // Последний кадр — только новый слайд: страница целиком за левым или верхним краем.
    const inside = all(m).filter((p) => p.px > 1 && p.px < 1919 && p.py > 1 && p.py < 1079);
    expect(inside.length).toBe(0);
  });

  it("«Вправо» — зеркально: левый нижний угол уходит в трубку", () => {
    const m = page("right", 0.7);
    expect(grid(m, 0, m.rows).px).toBeGreaterThan(20);
    expect(Math.min(...Array.from({ length: m.cols + 1 }, (_, col) => grid(m, col, m.rows).z))).toBeLessThan(0);
    expect(grid(m, m.cols, 0).z).toBeCloseTo(0, 6);
  });
});

describe("сценой рисуются и переходы на плоскости", () => {
  it("«Диафрагма», «Капля», «Конфетти» и «Перелистывание»", () => {
    for (const type of ["iris", "droplet", "confetti", "pageFlip"] as const) expect(drawnAsScene(type)).toBe(true);
    expect(glScene({ type: "iris", inward: false }, stage)?.name).toBe("диафрагма");
    expect(glScene({ type: "droplet" }, stage)?.name).toBe("капля");
    expect(glScene({ type: "confetti", gravity: true }, stage)?.name).toBe("конфетти");
    expect(glScene({ type: "pageFlip", direction: "left" }, stage)?.name).toBe("перелистывание");
  });
});
