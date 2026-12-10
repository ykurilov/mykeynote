// @vitest-environment happy-dom
// Пунктирная диагональ при изменении размера углом с сохранением пропорций, как у Keynote (замер k78):
// круглые точки 3 пт через 10 пт через противоположные углы, за углами ещё 200 пт и плавно гаснет.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { ResizeDiagonal } from "./ResizeDiagonal";

const attr = (html: string, tag: string, name: string) => html.match(new RegExp(`<${tag}[^>]*\\s${name}="([^"]*)"`))?.[1];

describe("пунктирная диагональ при пропорциональном изменении размера", () => {
  // Квадрат 302 пт в 808,438, масштаб 0,5875: углы на экране 474.7,257.3 и 652.1,434.8.
  const html = renderToStaticMarkup(<svg><ResizeDiagonal from={{ x: 808, y: 438 }} to={{ x: 1110, y: 740 }} scale={0.5875} /></svg>);

  it("идёт через оба угла и продолжается за каждым на 200 точек экрана", () => {
    const ext = 200 / Math.SQRT2;
    expect(Number(attr(html, "line", "x1"))).toBeCloseTo(808 * 0.5875 - ext, 1);
    expect(Number(attr(html, "line", "y1"))).toBeCloseTo(438 * 0.5875 - ext, 1);
    expect(Number(attr(html, "line", "x2"))).toBeCloseTo(1110 * 0.5875 + ext, 1);
    expect(Number(attr(html, "line", "y2"))).toBeCloseTo(740 * 0.5875 + ext, 1);
  });

  it("круглые точки толщиной 3 через 10 точек экрана, точка стоит на неподвижном углу", () => {
    expect(attr(html, "line", "stroke-dasharray")).toBe("0 10");
    expect(attr(html, "line", "stroke-linecap")).toBe("round");
    expect(attr(html, "line", "stroke-width")).toBe("3");
    expect(attr(html, "line", "stroke-dashoffset")).toBeUndefined();
  });

  it("между углами точки сплошные, за углами гаснут до нуля", () => {
    const total = Math.hypot(302, 302) * 0.5875 + 400;
    const offsets = [...html.matchAll(/<stop[^>]*offset="([^"]*)"/g)].map((m) => Number(m[1]));
    const opacities = [...html.matchAll(/<stop[^>]*stop-opacity="([^"]*)"/g)].map((m) => Number(m[1]));
    expect(opacities).toEqual([0, 1, 1, 0]);
    expect(offsets[0]).toBe(0);
    expect(offsets[1]).toBeCloseTo(200 / total, 3);
    expect(offsets[2]).toBeCloseTo(1 - 200 / total, 3);
    expect(offsets[3]).toBe(1);
    expect(html).toContain('gradientUnits="userSpaceOnUse"');
  });
});
