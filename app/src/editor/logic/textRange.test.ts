// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";

import { rangeOfText } from "./textRange";

const field = (html: string) => {
  const el = document.createElement("div");
  el.innerHTML = html;
  document.body.append(el);
  return el;
};

describe("rangeOfText", () => {
  it("находит кусок в абзаце из нескольких кусков стиля", () => {
    const el = field(`<div data-p="0">cat <span>Cat</span> cats</div>`);
    expect(rangeOfText(el, { start: 4, len: 3 })?.toString()).toBe("Cat");
    expect(rangeOfText(el, { start: 2, len: 4 })?.toString()).toBe("t Ca");
  });

  it("считает переход абзаца за один знак", () => {
    const el = field(`<div data-p="0">один</div><div data-p="1"><br></div><div data-p="2">два три</div>`);
    expect(rangeOfText(el, { start: 6, len: 3 })?.toString()).toBe("два");
    expect(rangeOfText(el, { start: 10, len: 3 })?.toString()).toBe("три");
  });

  it("текста меньше — null", () => {
    const el = field(`<div data-p="0">кот</div>`);
    expect(rangeOfText(el, { start: 2, len: 5 })).toBeNull();
  });
});
