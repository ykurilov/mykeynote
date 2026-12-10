// @vitest-environment happy-dom
// «Мерцание» на длинном тексте: в настоящем приложении на 520 буквах ~30 к/с (замер m72b), дорого — размытие
// (SVG-фильтр) у каждой мелкой искры. Размытие оставляем только у крупных звёзд.
import { beforeAll, expect, it } from "vitest";
import { playSparks } from "./textSparks";

const SVG = "http://www.w3.org/2000/svg";

beforeAll(() => {
  const proto = Element.prototype as unknown as { animate: unknown };
  proto.animate = () => ({ finished: new Promise(() => undefined) });
});

function letters(count: number) {
  const wrap = document.createElementNS(SVG, "g") as SVGGElement;
  const same = () => new DOMMatrix();
  Object.assign(wrap, { getCTM: same });
  const units = Array.from({ length: count }, (_, i) => {
    const glyph = document.createElementNS(SVG, "path");
    Object.assign(glyph, { getCTM: same, getBBox: () => ({ x: (i % 60) * 14, y: Math.floor(i / 60) * 30, width: 12, height: 24 }) });
    wrap.appendChild(glyph);
    return [glyph as SVGElement];
  });
  return { wrap, units };
}

it("на 520 буквах размытие только у крупных звёзд (не больше 16 × 2 луча и пятно)", () => {
  const { wrap, units } = letters(520);
  const anims = playSparks(wrap, units, { type: "shimmer" }, { startMs: 0, starts: units.map(() => 0), unitMs: 300, totalMs: 1500, phase: "in" });
  expect(anims.length).toBeGreaterThan(48);
  const blurred = wrap.querySelectorAll(".show-sparks [filter]").length;
  expect(blurred).toBeLessThanOrEqual(16 * 3);
});
