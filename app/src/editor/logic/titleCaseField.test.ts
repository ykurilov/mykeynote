// @vitest-environment happy-dom
// «Для заголовков (англ. формат)» в поле: служебные слова не в начале абзаца строчные, как в сцене.
import { describe, expect, it } from "vitest";
import { markTitleCaseMinors } from "./titleCaseField";

const field = (html: string) => {
  const el = document.createElement("div");
  el.innerHTML = html;
  document.body.appendChild(el);
  return el;
};
const minors = (el: HTMLElement) => Array.from(el.querySelectorAll("[data-tc-minor]")).map((s) => s.textContent);

describe("служебные слова в поле «Для заголовков»", () => {
  it("of, the, and не в начале абзаца — без подъёма; первое слово поднимается", () => {
    const el = field("<div>the art of war and peace</div><div>of mice</div>");
    markTitleCaseMinors(el, "titleCase");
    expect(minors(el)).toEqual(["of", "and"]);
    expect(el.textContent).toBe("the art of war and peaceof mice");
    expect((el.querySelector("[data-tc-minor]") as HTMLElement).style.textTransform).toBe("none");
  });

  it("«Каждое слово с заглавной» и обычный регистр не трогаются", () => {
    const el = field("<div>art of war</div>");
    markTitleCaseMinors(el, "startCase");
    expect(minors(el)).toEqual([]);
    markTitleCaseMinors(el, "none");
    expect(el.innerHTML).toBe("<div>art of war</div>");
  });

  it("кусок со своим регистром и повторная разметка без двойных обёрток", () => {
    const el = field('<div>war <span data-caps="titleCase">of the worlds</span></div>');
    markTitleCaseMinors(el, "none");
    expect(minors(el)).toEqual(["of", "the"]);
    markTitleCaseMinors(el, "none");
    expect(minors(el)).toEqual(["of", "the"]);
    expect(el.textContent).toBe("war of the worlds");
  });

  it("каретка остаётся на том же знаке", () => {
    const el = field("<div>art of war</div>");
    const text = el.firstChild!.firstChild!;
    window.getSelection()!.setBaseAndExtent(text, 9, text, 9);
    markTitleCaseMinors(el, "titleCase");
    const sel = window.getSelection()!;
    const r = document.createRange();
    r.selectNodeContents(el);
    r.setEnd(sel.focusNode!, sel.focusOffset);
    expect(r.toString()).toBe("art of wa");
  });

  it("во время набора с подбором узлы не трогаются, разметка — после конца набора", () => {
    const el = field("<div>art of war</div>");
    el.contentEditable = "true";
    markTitleCaseMinors(el, "none");
    const text = el.firstChild!.firstChild!;
    text.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true }));
    markTitleCaseMinors(el, "titleCase");
    expect(el.firstChild!.firstChild).toBe(text);
    expect(minors(el)).toEqual([]);
    text.dispatchEvent(new CompositionEvent("compositionend", { bubbles: true }));
    expect(minors(el)).toEqual(["of"]);
  });
});
