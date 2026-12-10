import { describe, expect, test } from "vitest";
import { rulerStep, rulerTicks, type RulerSpan } from "./rulers";

// Кадры Keynote k93: слайд 1920 × 1080 «По размеру окна» — 58 % (0,5797 точки экрана на точку слайда).
const FIT = 0.5797;
const CM = 72 / 2.54;
const span = (over: Partial<RulerSpan> = {}): RulerSpan => ({ from: 0, to: 1920, slideLength: 1920, scale: FIT, units: "points", originCentre: false, percent: false, ...over });
const labels = (s: RulerSpan) => rulerTicks(s).filter((t) => t.label !== undefined).map((t) => [Math.round(t.at * 100) / 100, t.label]);

describe("линейки: деления, как у Keynote при 58 % (k93)", () => {
  test("пункты: мелкие через 10, средние через 50, подписи через 100", () => {
    expect(rulerStep("points", FIT)).toMatchObject({ minor: 10, mid: 50, major: 100 });
  });

  test("сантиметры: мелкие через 0,5 см, подписи через 4 см; дюймы: через ⅛″, подписи через 2″", () => {
    const cm = rulerStep("centimetres", FIT);
    expect([cm.minor / CM, cm.mid / CM, cm.major / CM]).toEqual([0.5, 2, 4]);
    expect(rulerStep("inches", FIT)).toMatchObject({ minor: 9, mid: 72, major: 144 });
  });

  test("подписи от левого края слайда: 0, 100, 200 …; между ними средние и мелкие деления", () => {
    const ticks = rulerTicks(span({ to: 200 }));
    expect(ticks.map((t) => t.size)).toEqual([
      "major", "minor", "minor", "minor", "minor", "mid", "minor", "minor", "minor", "minor",
      "major", "minor", "minor", "minor", "minor", "mid", "minor", "minor", "minor", "minor", "major",
    ]);
    expect(labels(span({ to: 200 }))).toEqual([[0, "0"], [100, "100"], [200, "200"]]);
  });

  test("за краем слайда подписи без минуса: слева от слайда 100, 200", () => {
    expect(labels(span({ from: -250, to: 0 }))).toEqual([[-200, "200"], [-100, "100"], [0, "0"]]);
  });

  test("начало в центре: 0 посередине слайда, в обе стороны 100, 200 без минуса", () => {
    expect(labels(span({ from: 760, to: 1160, originCentre: true }))).toEqual([[760, "200"], [860, "100"], [960, "0"], [1060, "100"], [1160, "200"]]);
  });

  test("сантиметры: подписи 0, 4, 8 на своих местах", () => {
    expect(labels(span({ to: 300, units: "centimetres" }))).toEqual([[0, "0"], [Math.round(4 * CM * 100) / 100, "4"], [Math.round(8 * CM * 100) / 100, "8"]]);
  });

  test("проценты: от длины слайда по оси, правый край — 100", () => {
    const ticks = labels(span({ percent: true }));
    expect(ticks[0]).toEqual([0, "0"]);
    expect(ticks.at(-1)).toEqual([1920, "100"]);
  });
});

// Кадры Keynote k95: масштабы 25–400 %, верхняя линейка, слайд 1920 × 1080. Деления по длине:
// # подписанное, | среднее, : мелкое, . самое мелкое.
const IN = 72;
const PCT = 1920 / 100;
const inUnits = (units: RulerSpan["units"], u: number, scale: number, percent = false) => {
  const s = rulerStep(units, scale, percent ? 1920 : undefined);
  return [s.minor / u, s.mid / u, s.major / u];
};
/** Деления от одной подписи до следующей, знаками: # | : . */
function pattern(units: RulerSpan["units"], scale: number, percent = false): string {
  const step = rulerStep(units, scale, percent ? 1920 : undefined);
  const mark = { major: "#", mid: "|", minor: ":", fine: "." } as const;
  return rulerTicks(span({ from: step.major, to: 2 * step.major, units, scale, percent })).map((t) => mark[t.size]).join("");
}

describe("линейки: шаги делений и подписей на всех масштабах, как у Keynote (k95)", () => {
  test("пункты: подписи через 1000 при 25 %, через 100 от 50 до 400 %; мелкие — десятая часть подписи", () => {
    expect(inUnits("points", 1, 0.25)).toEqual([100, 500, 1000]);
    for (const z of [0.5, 0.75, 1, 1.25, 1.5, 2, 3, 4]) expect(inUnits("points", 1, z)).toEqual([10, 50, 100]);
    expect(pattern("points", 0.25)).toBe("#::::|::::#");
    expect(pattern("points", 4)).toBe("#::::|::::#");
  });

  test("сантиметры: подписи 8, 4, 2, 1, 1 см; мелкие 1, 0,5, 0,5, 0,1, 0,05 см при 25, 50, 100, 200, 400 %", () => {
    const got = [0.25, 0.5, 1, 2, 4].map((z) => inUnits("centimetres", CM, z).map((v) => Math.round(v * 1000) / 1000));
    expect(got).toEqual([[1, 4, 8], [0.5, 2, 4], [0.5, 1, 2], [0.1, 0.5, 1], [0.05, 0.5, 1]]);
    expect([0.25, 0.5, 1, 2, 4].map((z) => pattern("centimetres", z))).toEqual([
      "#:::|:::#", "#.:.|.:.#", "#.|.#", "#....|....#", "#.:.:.:.:.|.:.:.:.:.#",
    ]);
  });

  test("дюймы: подписи 4, 2, 1, 1, 1″; мелкие ½, ¼, ⅛, ¹⁄₁₆, ¹⁄₃₂″ при 25, 50, 100, 200, 400 %", () => {
    const got = [0.25, 0.5, 1, 2, 4].map((z) => inUnits("inches", IN, z));
    expect(got).toEqual([[0.5, 2, 4], [0.25, 1, 2], [0.125, 0.5, 1], [0.0625, 0.5, 1], [0.03125, 0.5, 1]]);
    expect([0.25, 0.5, 1, 2, 4].map((z) => pattern("inches", z))).toEqual([
      "#.:.|.:.#", "#.:.|.:.#", "#.:.|.:.#", "#.:.:.:.|.:.:.:.#", "#.:.:.:.:.:.:.:.|.:.:.:.:.:.:.:.#",
    ]);
  });

  test("проценты: подписи 20, 10, 10, 1 %; мелкие 2, 0,5, 0,5, 0,125 % при 25, 58, 100, 400 %", () => {
    const got = [0.25, FIT, 1, 4].map((z) => inUnits("points", PCT, z, true).map((v) => Math.round(v * 1000) / 1000));
    expect(got).toEqual([[2, 10, 20], [0.5, 5, 10], [0.5, 5, 10], [0.125, 0.5, 1]]);
    expect([0.25, FIT, 1, 4].map((z) => pattern("points", z, true))).toEqual([
      "#::::|::::#", "#.:.:.:.:.|.:.:.:.:.#", "#.:.:.:.:.|.:.:.:.:.#", "#.:.|.:.#",
    ]);
  });

  test("проценты слева (высота 1080): подписи 20, 10, 10, 2 %; мелкие 2, 1, 0,5, 0,125 % при 25, 58, 100, 400 %", () => {
    const left = (z: number) => rulerStep("points", z, 1080);
    expect([0.25, FIT, 1, 4].map((z) => [left(z).minor, left(z).mid, left(z).major].map((v) => Math.round((v / 10.8) * 1000) / 1000))).toEqual([
      [2, 10, 20], [1, 5, 10], [0.5, 5, 10], [0.125, 1, 2],
    ]);
    const signs = (z: number) => {
      const st = left(z);
      const mark = { major: "#", mid: "|", minor: ":", fine: "." } as const;
      return rulerTicks({ from: st.major, to: 2 * st.major, slideLength: 1080, scale: z, units: "points", originCentre: false, percent: true }).map((t) => mark[t.size]).join("");
    };
    expect([0.25, FIT, 1, 4].map(signs)).toEqual(["#::::|::::#", "#::::|::::#", "#.:.:.:.:.|.:.:.:.:.#", "#.:.:.:.|.:.:.:.#"]);
  });
});

// Кадры Keynote k96: промежуточные масштабы.
describe("линейки: промежуточные масштабы 50–300 %, как у Keynote (k96)", () => {
  const Z = [0.75, 1.25, 1.5, 3];
  const round = (v: number[]) => v.map((x) => Math.round(x * 1000) / 1000);
  test("сантиметры при 75, 125, 150, 300 %: подписи 4, 2, 2, 1 см", () => {
    expect(Z.map((z) => round(inUnits("centimetres", CM, z)))).toEqual([[0.5, 2, 4], [0.5, 1, 2], [0.5, 1, 2], [0.1, 0.5, 1]]);
    expect(Z.map((z) => pattern("centimetres", z))).toEqual(["#.:.|.:.#", "#.|.#", "#.|.#", "#....|....#"]);
  });

  test("дюймы при 75, 125, 150, 300 %: подпись 1″, мелкие ⅛, ¹⁄₁₆, ¹⁄₁₆, ¹⁄₃₂″", () => {
    expect(Z.map((z) => inUnits("inches", IN, z))).toEqual([[0.125, 0.5, 1], [0.0625, 0.5, 1], [0.0625, 0.5, 1], [0.03125, 0.5, 1]]);
    expect(Z.map((z) => pattern("inches", z))).toEqual([
      "#.:.|.:.#", "#.:.:.:.|.:.:.:.#", "#.:.:.:.|.:.:.:.#", "#.:.:.:.:.:.:.:.|.:.:.:.:.:.:.:.#",
    ]);
  });

  test("проценты сверху при 50, 75, 125, 150, 200, 300 %: подписи 10, 10, 10, 2, 2, 1 %", () => {
    const zs = [0.5, 0.75, 1.25, 1.5, 2, 3];
    expect(zs.map((z) => round(inUnits("points", PCT, z, true)))).toEqual([
      [1, 5, 10], [0.5, 5, 10], [0.25, 5, 10], [0.25, 1, 2], [0.25, 1, 2], [0.125, 0.5, 1],
    ]);
    expect(zs.map((z) => pattern("points", z, true))).toEqual([
      "#::::|::::#", "#.:.:.:.:.|.:.:.:.:.#", "#.:.:.:.:.:.:.:.:.:.|.:.:.:.:.:.:.:.:.:.#", "#.:.|.:.#", "#.:.|.:.#", "#.:.|.:.#",
    ]);
  });

  test("проценты слева (высота 1080) при 50, 75, 125, 150, 200, 300 %: подписи 10, 10, 10, 10, 10, 2 %", () => {
    const zs = [0.5, 0.75, 1.25, 1.5, 2, 3];
    const left = (z: number) => rulerStep("points", z, 1080);
    expect(zs.map((z) => round([left(z).minor, left(z).mid, left(z).major].map((v) => v / 10.8)))).toEqual([
      [1, 5, 10], [1, 5, 10], [0.5, 5, 10], [0.5, 5, 10], [0.25, 5, 10], [0.25, 1, 2],
    ]);
    const signs = (z: number) => {
      const st = left(z);
      const mark = { major: "#", mid: "|", minor: ":", fine: "." } as const;
      return rulerTicks({ from: st.major, to: 2 * st.major, slideLength: 1080, scale: z, units: "points", originCentre: false, percent: true }).map((t) => mark[t.size]).join("");
    };
    expect(zs.map(signs)).toEqual([
      "#::::|::::#", "#::::|::::#", "#.:.:.:.:.|.:.:.:.:.#", "#.:.:.:.:.|.:.:.:.:.#", "#.:.:.:.:.:.:.:.:.:.|.:.:.:.:.:.:.:.:.:.#", "#.:.|.:.#",
    ]);
  });
});
