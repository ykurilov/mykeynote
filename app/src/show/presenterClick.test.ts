// @vitest-environment happy-dom
// Щелчок в окне докладчика, как у Keynote 14: панель следующего слайда — левой кнопкой вперёд,
// правой (или ⌃-щелчком) назад; по текущему слайду любым щелчком назад; элементы управления и пустое место — ничего.
import { describe, expect, test } from "vitest";

import { presenterClick } from "./presenterClick";

function page(): HTMLElement {
  const root = document.createElement("div");
  root.innerHTML = `
    <header class="presenter__toolbar"><button class="presenter__timer">0:00</button></header>
    <div class="presenter__slides">
      <figure class="presenter__pane presenter__pane--current"><figcaption>Текущий</figcaption>
        <div class="presenter__slot"><div class="slide"><span class="shape">1</span></div></div></figure>
      <figure class="presenter__pane presenter__pane--next"><figcaption>Следующий</figcaption>
        <div class="presenter__slot"><div class="slide"><span class="shape">2</span></div></div></figure>
    </div>
    <section class="presenter__notes"><div contenteditable="true">заметки</div><button class="font">A</button></section>`;
  document.body.append(root);
  return root;
}
const at = (root: HTMLElement, sel: string) => root.querySelector(sel)!;
const left = { button: 0, ctrlKey: false };
const right = { button: 2, ctrlKey: false };

describe("presenterClick", () => {
  test("левый щелчок по следующему слайду листает вперёд", () => {
    const r = page();
    expect(presenterClick(left, at(r, ".presenter__pane--next .shape"))).toBe("next");
    expect(presenterClick(left, at(r, ".presenter__pane--next .slide"))).toBe("next");
  });

  test("правый щелчок и ⌃-щелчок по следующему слайду листают назад", () => {
    const r = page();
    expect(presenterClick(right, at(r, ".presenter__pane--next .shape"))).toBe("prev");
    expect(presenterClick({ button: 0, ctrlKey: true }, at(r, ".presenter__pane--next .slide"))).toBe("prev");
  });

  test("любой щелчок по текущему слайду листает назад (как у Keynote 14)", () => {
    const r = page();
    for (const sel of [".presenter__pane--current .shape", ".presenter__pane--current .slide"]) {
      expect(presenterClick(left, at(r, sel)), sel).toBe("prev");
      expect(presenterClick(right, at(r, sel)), sel).toBe("prev");
      expect(presenterClick({ button: 0, ctrlKey: true }, at(r, sel)), sel).toBe("prev");
    }
  });

  test("надпись «Конец слайд-шоу» на текущем слайде тоже листает назад", () => {
    const r = page();
    at(r, ".presenter__pane--current .presenter__slot").innerHTML = `<div class="presenter__end">Конец слайд-шоу</div>`;
    expect(presenterClick(left, at(r, ".presenter__pane--current .presenter__end"))).toBe("prev");
  });

  test("кнопка, ссылка и видео внутри текущего слайда не листают", () => {
    const r = page();
    at(r, ".presenter__pane--current .presenter__slot").insertAdjacentHTML("beforeend", `<button class="b">x</button><a class="l" href="#">y</a><video controls></video><audio controls></audio>`);
    for (const sel of [".b", ".l", ".presenter__pane--current video", ".presenter__pane--current audio"]) expect(presenterClick(left, at(r, sel)), sel).toBeNull();
  });

  test("средняя кнопка по текущему слайду не листает", () => {
    const r = page();
    expect(presenterClick({ button: 1, ctrlKey: false }, at(r, ".presenter__pane--current .shape"))).toBeNull();
  });

  test("элементы управления, заметки, подписи и пустое место не листают", () => {
    const r = page();
    for (const sel of [".presenter__timer", ".presenter__notes [contenteditable]", ".font", "figcaption", ".presenter__slides"]) {
      expect(presenterClick(left, at(r, sel)), sel).toBeNull();
      expect(presenterClick(right, at(r, sel)), sel).toBeNull();
    }
  });

  test("средняя кнопка и щелчок без цели не листают", () => {
    const r = page();
    expect(presenterClick({ button: 1, ctrlKey: false }, at(r, ".presenter__pane--next .shape"))).toBeNull();
    expect(presenterClick(left, null)).toBeNull();
  });

  test("кнопка или поле внутри слайда (видео с элементами управления) — не листают", () => {
    const r = page();
    const slot = at(r, ".presenter__pane--next .presenter__slot");
    slot.insertAdjacentHTML("beforeend", `<button class="play">▶</button><video controls></video>`);
    expect(presenterClick(left, at(r, ".play"))).toBeNull();
    expect(presenterClick(left, at(r, "video"))).toBeNull();
  });
});
