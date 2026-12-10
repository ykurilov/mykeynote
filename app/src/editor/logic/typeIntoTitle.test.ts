import { describe, expect, it } from "vitest";

import type { PlaceholderKind } from "../../bindings/PlaceholderKind";
import type { SlideObject } from "../../bindings/SlideObject";
import { plainText } from "./objects";
import { typingTarget } from "./typeIntoTitle";

const text = (id: string, body: string, placeholder?: PlaceholderKind, locked = false): SlideObject => ({
  id,
  frame: { x: 0, y: 0, width: 100, height: 50, rotation: 0 },
  opacity: 1,
  locked,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  ...(placeholder ? { placeholder } : {}),
  content: { type: "text", text: plainText("body", body), fill: { type: "none" } },
});

// Keynote (замеры 30.11): без выделения набранный текст идёт в заголовок слайда —
// новый или старый, пустой или со своим текстом (свой текст набор заменяет).
describe("набор без выделения", () => {
  it("идёт в пустой заголовок слайда", () => {
    expect(typingTarget([text("b", "", "body"), text("t", "", "title")])).toBe("t");
  });

  it("некуда, если заголовка нет или он закреплён", () => {
    expect(typingTarget([text("b", "", "body")])).toBeNull();
    expect(typingTarget([text("t", "", "title", true)])).toBeNull();
  });

  it("идёт и в заголовок, где уже свой текст", () => {
    expect(typingTarget([text("b", "Пункт", "body"), text("t", "Итоги", "title")])).toBe("t");
  });
});
