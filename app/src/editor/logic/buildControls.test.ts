import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import { durationFromSlider, durationToSlider, hasTextBuildOptions, TEXT_ANIMATION_UNITS, textDeliveryOptions } from "./buildControls";

const text = (bullets: boolean): TextContent =>
  ({
    body: {
      paragraphs: [0, 1].map(() => ({ runs: [], level: 0, style: bullets ? { bullet: { type: "char", char: "•" } } : {} })),
    },
  }) as unknown as TextContent;

describe("«Процесс» и «Длительность» сборки как у Keynote (K69)", () => {
  it("подписи «Процесса»: у простых абзацев — «абзац», у списка — «пункт»", () => {
    expect(textDeliveryOptions(text(false)).map((o) => o.label)).toEqual(["Все сразу", "По абзацу", "По группе абзацев", "По выделенному абзацу"]);
    expect(textDeliveryOptions(text(true)).map((o) => o.label)).toEqual(["Все сразу", "По пункту", "По пункту с группами", "По выделенному пункту"]);
    expect(textDeliveryOptions(text(false)).map((o) => o.value)).toEqual(["allAtOnce", "byParagraph", "byParagraphGroup", "byHighlightedParagraph"]);
  });

  it("ползунок длительности: шкала ln(с + 1) от 0 до 60 с — 2 с на ~27 %, 3 с на ~34 %", () => {
    expect(durationToSlider(0)).toBe(0);
    expect(durationToSlider(60_000)).toBe(1000);
    expect(durationToSlider(2000)).toBeGreaterThanOrEqual(260);
    expect(durationToSlider(2000)).toBeLessThanOrEqual(275);
    expect(durationToSlider(3000)).toBeGreaterThanOrEqual(330);
    expect(durationToSlider(3000)).toBeLessThanOrEqual(345);
    for (const ms of [100, 500, 1500, 2000, 3000, 10_000, 60_000]) expect(durationFromSlider(durationToSlider(ms))).toBe(ms);
    expect(durationFromSlider(0)).toBe(100);
  });
});

describe("«Анимация текста» и «Процесс» как у Keynote 14 (замер K94)", () => {
  const shape = (extra: object = {}) =>
    ({ id: "o", frame: { x: 0, y: 0, width: 100, height: 100, rotation: 0 }, content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "none" }, ...extra } }) as never;

  it("пункты «Анимации текста» — Пообъектно, Пословно, Посимвольно", () => {
    expect(TEXT_ANIMATION_UNITS.map((o) => o.label)).toEqual(["Пообъектно", "Пословно", "Посимвольно"]);
  });

  it("разделы есть у надписи, у фигуры с текстом и у пустой фигуры; у линии и группы — нет", () => {
    expect(hasTextBuildOptions({ id: "t", content: { type: "text" } } as never)).toBe(true);
    expect(hasTextBuildOptions(shape({ text: { body: { paragraphs: [] } } }))).toBe(true);
    expect(hasTextBuildOptions(shape())).toBe(true);
    expect(hasTextBuildOptions(shape({ geometry: { type: "line" } }))).toBe(false);
    expect(hasTextBuildOptions({ id: "g", content: { type: "group", objects: [] } } as never)).toBe(false);
  });
});
