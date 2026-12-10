import { describe, expect, it } from "vitest";

import type { Layout } from "../../bindings/Layout";
import type { PlaceholderKind } from "../../bindings/PlaceholderKind";
import type { SlideObject } from "../../bindings/SlideObject";
import { plainText } from "./objects";
import { showsPlaceholderOutline } from "./placeholderOutline";

const textObject = (text: string, placeholder?: PlaceholderKind): SlideObject => ({
  id: `o-${placeholder ?? "free"}`,
  frame: { x: 0, y: 0, width: 100, height: 50, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  ...(placeholder ? { placeholder } : {}),
  content: { type: "text", text: plainText("body", text), fill: { type: "none" } },
});

const layout: Layout = {
  id: "l",
  name: "Заголовок и текст",
  objects: [textObject("Заголовок", "title"), textObject("Текст", "body"), textObject("#", "slideNumber")],
};

// Keynote обводит тонким серым контуром только пустые заполнители — те, что
// показывают подсказку макета. Заполненный текст живёт без рамки.
describe("серый контур заполнителя", () => {
  it("есть у пустого заполнителя текста", () => {
    expect(showsPlaceholderOutline(textObject("", "subtitle"), layout)).toBe(true);
  });

  it("есть у заполнителя с нетронутым текстом макета", () => {
    expect(showsPlaceholderOutline(textObject("Заголовок", "title"), layout)).toBe(true);
    expect(showsPlaceholderOutline(textObject("Текст", "body"), layout)).toBe(true);
  });

  it("нет у заполнителя, где человек написал свой текст", () => {
    expect(showsPlaceholderOutline(textObject("Итоги квартала", "title"), layout)).toBe(false);
  });

  it("нет у номера слайда и у обычного текстового блока", () => {
    expect(showsPlaceholderOutline(textObject("#", "slideNumber"), layout)).toBe(false);
    expect(showsPlaceholderOutline(textObject(""), layout)).toBe(false);
  });
});
