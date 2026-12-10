import { describe, expect, it } from "vitest";

import type { DynamicFill } from "./dynamicBackground";
import { addCustomBackground, dynamicKnobs, knobValue, withKnob } from "./dynamicKnobs";

const base = { type: "dynamic", stops: [{ offset: 0, color: "#000000" }, { offset: 1, color: "#ffffff" }], angle: 0, scale: 1, speed: 45 } as const;
const fill = (style: DynamicFill["style"], extra: Partial<DynamicFill> = {}): DynamicFill => ({ ...base, stops: [...base.stops], style, ...extra });
const labels = (f: DynamicFill) => dynamicKnobs(f).map((k) => k.label);

describe("ручки динамического фона по виду, как в панели Keynote", () => {
  it("у каждого вида свои ручки в порядке Keynote", () => {
    expect(labels(fill("blur"))).toEqual(["Масштаб", "Скорость"]);
    expect(labels(fill("mountains"))).toEqual(["Скорость", "Высота", "Пики"]);
    expect(labels(fill("mountains", { motion: -100 }))).toEqual(["Движение", "Высота", "Пики"]);
    expect(labels(fill("waves"))).toEqual(["Скорость", "Амплитуда", "Длина волны"]);
    expect(labels(fill("flow"))).toEqual(["Скорость", "Сложность", "Частота"]);
    expect(labels(fill("drops"))).toEqual(["Скорость", "Сложность", "Узор"]);
  });

  it("нет значения в файле — значение вида по умолчанию (как рисует рендер)", () => {
    expect(knobValue(fill("mountains"), "height")).toBe(3);
    expect(knobValue(fill("mountains", { height: 6.5 }), "height")).toBe(6.5);
    expect(knobValue(fill("waves"), "wavelength")).toBe(4);
  });

  it("значение в пределах ползунка, до сотых; «Движение» несёт и скорость", () => {
    expect(withKnob(fill("waves"), "amplitude", 12).amplitude).toBe(10);
    expect(withKnob(fill("drops"), "pattern", 3.456).pattern).toBe(3.46);
    const m = withKnob(fill("mountains", { motion: -100 }), "motion", -40);
    expect([m.motion, m.speed]).toEqual([-40, 40]);
    expect(withKnob(fill("mountains", { motion: -100 }), "motion", -500).motion).toBe(-100);
  });
});

describe("свои фоны (страница 4)", () => {
  it("«+» добавляет текущий фон в начало, без повторов, не больше 5", () => {
    const a = fill("waves", { amplitude: 1 });
    const b = fill("waves", { amplitude: 2 });
    expect(addCustomBackground([a], b)).toEqual([b, a]);
    expect(addCustomBackground([a, b], b)).toEqual([b, a]);
    const many = [1, 2, 3, 4, 5].map((n) => fill("drops", { pattern: n }));
    expect(addCustomBackground(many, a)).toHaveLength(5);
    expect(addCustomBackground(many, a)[0]).toEqual(a);
  });
});
