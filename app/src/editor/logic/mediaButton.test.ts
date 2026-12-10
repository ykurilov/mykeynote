import { expect, it } from "vitest";

import type { SlideObject } from "../../bindings/SlideObject";
import { showsMediaButton } from "./mediaButton";

const placeholder = (content: SlideObject["content"]): SlideObject => ({
  id: "ph-media",
  frame: { x: 0, y: 0, width: 1920, height: 1080, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  placeholder: "media",
  content,
});

// Замер Keynote 14.5 (k73): у заполнителя с образцом темы значок есть, а когда в него
// поставили свою картинку — значка нет ни без наведения, ни при наведении, ни у выбранного.
it("значок есть у заполнителя с образцом темы", () => {
  expect(showsMediaButton(placeholder({ type: "shape" } as SlideObject["content"]))).toBe(true);
});

it("у заполнителя со своей картинкой или видео значка нет", () => {
  expect(showsMediaButton(placeholder({ type: "image" } as SlideObject["content"]))).toBe(false);
  expect(showsMediaButton(placeholder({ type: "video" } as SlideObject["content"]))).toBe(false);
});

it("у обычной фигуры значка нет", () => {
  expect(showsMediaButton({ ...placeholder({ type: "shape" } as SlideObject["content"]), placeholder: undefined })).toBe(false);
});
