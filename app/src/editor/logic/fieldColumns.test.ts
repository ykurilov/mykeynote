// @vitest-environment happy-dom
// Раскладка колонок снимает со своих полей и абзацев только то, что ставила сама.
import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import { layoutColumns } from "./fieldColumns";

const content = (columns: number): TextContent => ({
  body: { paragraphs: [{ runs: [{ text: "Раз", style: {} }], style: {}, level: 0 }] },
  role: "body",
  charStyle: {},
  paragraphStyle: {},
  insets: { top: 0, right: 0, bottom: 0, left: 0 },
  columns,
  columnGap: 18,
  verticalAlign: "top",
  autofit: "none",
});

function field() {
  const box = document.createElement("div");
  const el = document.createElement("div");
  el.appendChild(document.createElement("div"));
  box.appendChild(el);
  document.body.appendChild(box);
  return el;
}

describe("свойства раскладки колонок", () => {
  it("при одной колонке чужие стили поля и абзаца остаются", () => {
    const el = field();
    const div = el.firstElementChild as HTMLElement;
    el.style.setProperty("height", "40px");
    el.style.setProperty("top", "3px");
    div.style.setProperty("margin-bottom", "5px");
    layoutColumns(el, content(1));
    expect(el.style.getPropertyValue("height")).toBe("40px");
    expect(el.style.getPropertyValue("top")).toBe("3px");
    expect(div.style.getPropertyValue("margin-bottom")).toBe("5px");
  });

  it("свои свойства колонок снимаются, когда колонка снова одна", () => {
    const el = field();
    el.style.setProperty("color", "red");
    layoutColumns(el, content(2));
    expect(el.style.getPropertyValue("column-fill")).toBe("auto");
    expect(el.style.getPropertyValue("height")).not.toBe("");
    layoutColumns(el, content(1));
    expect(el.style.getPropertyValue("column-fill")).toBe("");
    expect(el.style.getPropertyValue("height")).toBe("");
    expect(el.style.getPropertyValue("orphans")).toBe("");
    expect(el.style.getPropertyValue("color")).toBe("red");
  });

  it("текст фигуры не влез: интервал после абзаца уцелел и при повторной раскладке", () => {
    const el = field();
    const div = el.firstElementChild as HTMLElement;
    Object.defineProperty(el, "scrollHeight", { configurable: true, value: 500 });
    // Как layoutField: перед каждой раскладкой колонок абзацу заново ставится его интервал.
    for (let pass = 0; pass < 2; pass++) {
      div.style.setProperty("padding-bottom", "6px");
      layoutColumns(el, content(1), true);
    }
    expect(div.style.getPropertyValue("padding-bottom")).toBe("0px");
    expect(div.style.getPropertyValue("margin-bottom")).toBe("6px");
  });
});
