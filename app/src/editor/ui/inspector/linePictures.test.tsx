// @vitest-environment happy-dom
// Образцы в списке «Вид линии» по замеру кадра Keynote (s66): штрих 55×5 пт,
// кисти — тёмные мазки около 9 пт высотой, каллиграфия — тонкий косой штрих.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import type { DashStyle } from "../../../bindings/DashStyle";
import { DashPicture } from "./linePictures";

const svg = (dash: DashStyle) => {
  const host = document.createElement("div");
  host.innerHTML = renderToStaticMarkup(<DashPicture dash={dash} />);
  return host.querySelector("svg")!;
};

describe("образцы вида линии, как у Keynote", () => {
  it("рисунок 55×10 пт, простые виды — штрих толщиной 5 пт с шагом Keynote", () => {
    const steps: Partial<Record<DashStyle, string | null>> = { solid: null, dot: "5 5", dash: "10 10", longDash: "30 30", roundDot: "0 15" };
    for (const [dash, step] of Object.entries(steps) as [DashStyle, string | null][]) {
      const s = svg(dash);
      expect(s.getAttribute("viewBox"), dash).toBe("0 0 55 10");
      const path = s.querySelector("path")!;
      expect(path.getAttribute("stroke-width"), dash).toBe("5");
      expect(path.getAttribute("stroke-dasharray"), dash).toBe(step);
    }
  });

  it("кисти — сплошные тёмные мазки, без прозрачности; сухая кисть — залитые рваные штрихи", () => {
    for (const dash of ["chalk", "brush", "calligraphy", "dryBrush", "pen"] as DashStyle[]) {
      const s = svg(dash);
      expect(s.getAttribute("viewBox"), dash).toBe("0 0 55 10");
      expect(s.innerHTML, dash).not.toMatch(/opacity/);
    }
    const dry = svg("dryBrush");
    expect(dry.querySelectorAll("[fill='currentColor'] path, path[fill='currentColor']").length).toBeGreaterThan(0);
    expect(dry.querySelector("[stroke-width]")).toBeNull();
  });

  /** Точки контура: верхний край — первая половина, нижний — вторая. */
  const points = (d: string) => [...d.matchAll(/[ML]([\d.]+) ([\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])]);

  it("перо — плавная лента: толще на концах, в середине не тоньше 5,5 пт, без изломов", () => {
    const pen = svg("pen");
    expect(pen.querySelector("ellipse, circle")).toBeNull();
    const paths = pen.querySelectorAll("path");
    expect(paths).toHaveLength(1);
    const pts = points(paths[0].getAttribute("d")!);
    const top = pts.slice(0, pts.length / 2);
    const bottom = pts.slice(pts.length / 2).reverse();
    const thick = (x: number) => {
      const i = top.findIndex(([px]) => px >= x);
      return bottom[i][1] - top[i][1];
    };
    for (const x of [20, 27.5, 35]) expect(thick(x), `x=${x}`).toBeGreaterThanOrEqual(5.5);
    expect(thick(5.5)).toBeGreaterThan(thick(27.5) + 2.5);
    expect(thick(49.5)).toBeGreaterThan(thick(27.5) + 2.5);
    // Без изломов: между соседними точками край не прыгает (кроме скругления у самых концов).
    for (const edge of [top, bottom])
      for (let i = 1; i < edge.length; i++) if (edge[i][0] > 3 && edge[i][0] < 52) expect(Math.abs(edge[i][1] - edge[i - 1][1])).toBeLessThan(0.6);
  });

  /** Подпути контура: каждый — многоугольник или круг из двух дуг. */
  const subpaths = (d: string) => d.split("M").slice(1).map((sp) => "M" + sp);
  const polygon = (sp: string) => points(sp);
  const inside = (poly: number[][], x: number, y: number) => {
    let hit = false;
    for (let i = 0, j = poly.length - 1; i < poly.length; j = i++) {
      const [xi, yi] = poly[i], [xj, yj] = poly[j];
      if (yi > y !== yj > y && x < ((xj - xi) * (y - yi)) / (yj - yi) + xi) hit = !hit;
    }
    return hit;
  };
  /** Закрыта ли точка: внутри любого контура с учётом дырок (evenodd: дырка — круг в подпути с дугами). */
  const inked = (paths: string[], x: number, y: number) =>
    paths.some((d) => {
      let hit = false;
      for (const sp of subpaths(d)) {
        const arc = sp.match(/^M([\d.]+) ([\d.]+)a([\d.]+)/);
        if (arc) {
          const r = Number(arc[3]);
          if ((x - Number(arc[1]) - r) ** 2 + (y - Number(arc[2])) ** 2 < r * r) hit = !hit;
        } else if (inside(polygon(sp), x, y)) hit = !hit;
      }
      return hit;
    });

  it("сухая кисть — тёмный плотный мазок с грубым зерном и рваным краем", () => {
    const dry = svg("dryBrush");
    const paths = [...dry.querySelectorAll("path")].map((p) => p.getAttribute("d")!);
    // Мазок не выше 7 пт.
    const all = paths.flatMap((d) => points(d)).map(([, y]) => y);
    expect(Math.max(...all) - Math.min(...all)).toBeLessThanOrEqual(7);
    // Плотный: середина полосы закрашена почти вся.
    let ink = 0, total = 0;
    for (let x = 5; x <= 45; x += 0.5)
      for (let y = 3.8; y <= 6.2; y += 0.3) {
        total++;
        if (inked(paths, x, y)) ink++;
      }
    expect(ink / total).toBeGreaterThanOrEqual(0.8);
    // Грубое зерно: в теле мазка светлые крапины.
    const grain = paths.flatMap(subpaths).filter((sp) => /a[\d.]/.test(sp));
    expect(grain.length).toBeGreaterThanOrEqual(20);
    // Рваный край: зубцы крупные, размах больше 1 пт.
    const body = polygon(subpaths(paths[0])[0]);
    const top = body.slice(1, body.length / 2 - 1);
    expect(top[1][0] - top[0][0]).toBeGreaterThanOrEqual(1.5);
    const ys = top.map(([, y]) => y);
    expect(Math.max(...ys) - Math.min(...ys)).toBeGreaterThan(1);
  });

  it("перьевая кисть кончается рваным хвостом из щетины", () => {
    const paths = [...svg("brush").querySelectorAll("path")].map((p) => p.getAttribute("d")!);
    // Тело и щетинки: щетинок не меньше пяти, кончаются вразнобой у правого края.
    expect(paths.length).toBeGreaterThanOrEqual(6);
    const ends = paths.slice(1).map((d) => Math.max(...points(d).map(([x]) => x)));
    for (const e of ends) expect(e).toBeGreaterThan(44);
    expect(Math.max(...ends) - Math.min(...ends)).toBeGreaterThanOrEqual(3);
    expect(Math.max(...ends)).toBeLessThanOrEqual(55);
    // Щетинки расходятся по высоте, а не сходятся в одну точку.
    const tipY = paths.slice(1).map((d) => {
      const pts = points(d);
      return pts.reduce((a, b) => (b[0] > a[0] ? b : a))[1];
    });
    expect(Math.max(...tipY) - Math.min(...tipY)).toBeGreaterThanOrEqual(2);
  });

  it("квадраты, штрихи и сплошная рисуются по пикселям, без размытой каймы", () => {
    for (const dash of ["solid", "dot", "dash", "longDash"] as DashStyle[])
      expect(svg(dash).querySelector("path")!.getAttribute("shape-rendering"), dash).toBe("crispEdges");
    expect(svg("roundDot").querySelector("path")!.getAttribute("shape-rendering")).toBeNull();
  });

  it("мел — светлое редкое зерно: в полосе много мелких круглых светлых крапин", () => {
    const path = svg("chalk").querySelector("path")!;
    expect(path.getAttribute("fill-rule")).toBe("evenodd");
    const holes = path.getAttribute("d")!.split("M").slice(2);
    expect(holes.length).toBeGreaterThanOrEqual(100);
    // Крапины круглые (дуги, без прямых сторон) и мелкие — радиус не больше 0,6 пт.
    for (const hole of holes) {
      expect(hole).not.toMatch(/[hvHVL]/);
      const r = Number(hole.match(/a([\d.]+)/)![1]);
      expect(r).toBeLessThanOrEqual(0.6);
    }
  });

  it("каллиграфия — косой штрих толщиной около 3,6 пт", () => {
    const ys = points(svg("calligraphy").querySelector("path")!.getAttribute("d")!).map(([, y]) => y);
    expect(Math.max(...ys) - Math.min(...ys)).toBeGreaterThanOrEqual(3.5);
  });

  it("подсветка пункта списка — мягкий светлый синий, как у меню Keynote", () => {
    const css = readFileSync(resolve(process.cwd(), "src/editor/editor.css"), "utf8");
    expect(css).toMatch(/\.picture-menu__item--hot \{[^}]*background: var\(--picker-hot, #638ef8\)/);
  });

  it("фон списка почти белый, как у Keynote (замер 250–253 по каналам)", () => {
    const css = readFileSync(resolve(process.cwd(), "src/editor/editor.css"), "utf8");
    const hex = css.match(/\.picture-menu \{[^}]*background: var\(--picker-bg, #([0-9a-f]{6})\)/)![1];
    for (const i of [0, 2, 4]) expect(parseInt(hex.slice(i, i + 2), 16)).toBeGreaterThanOrEqual(248);
  });
});
