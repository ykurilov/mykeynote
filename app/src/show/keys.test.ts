import { describe, expect, it } from "vitest";

import { showKey } from "./keys";

const k = (key: string, mods: { shiftKey?: boolean; metaKey?: boolean } = {}) => ({ key, ...mods });

describe("клавиши показа как в Keynote", () => {
  // Окно «Сочетания клавиш» Keynote 14.5 и замер kctl2 (05.12): ↓ — следующая анимация, ←/↑ — к предыдущему слайду,
  // [ — предыдущая анимация, ] — вперёд без анимации, ⇧↓ — следующий слайд.
  it("вперёд по анимациям: →, ↓, пробел, Return, N, Page Down", () => {
    for (const key of ["ArrowRight", "ArrowDown", " ", "Enter", "n", "PageDown"]) expect(showKey(k(key), "", false).command).toBe("next");
  });

  it("[ — к предыдущей анимации; P, Page Up, Delete — тоже назад по анимациям", () => {
    for (const key of ["[", "p", "PageUp", "Backspace", "Delete"]) expect(showKey(k(key), "", false).command).toBe("prev");
  });

  it("← и ↑ — к предыдущему слайду (к началу текущего, если анимации уже шли)", () => {
    for (const key of ["ArrowLeft", "ArrowUp"]) expect(showKey(k(key), "", false).command).toBe("prevSlide");
    expect(showKey(k("ArrowLeft", { shiftKey: true }), "", false).command).toBe("prevSlide");
  });

  it("⇧↓ и ⇧ Page Down — к следующему слайду; ] — вперёд, пропустив анимацию", () => {
    expect(showKey(k("ArrowDown", { shiftKey: true }), "", false).command).toBe("nextSlide");
    expect(showKey(k("PageDown", { shiftKey: true }), "", false).command).toBe("nextSlide");
    expect(showKey(k("]"), "", false).command).toBe("skipNext");
  });

  it("Shift+→ — вперёд, пропустив анимацию; Z — назад по просмотренным", () => {
    expect(showKey(k("ArrowRight", { shiftKey: true }), "", false).command).toBe("skipNext");
    expect(showKey(k("z"), "", false).command).toBe("back");
    expect(showKey(k("Я"), "", false).command).toBe("back"); // русская раскладка: та же клавиша
    expect(showKey(k("ж"), "", false).command).toBe(null);
  });

  it("Home и End", () => {
    expect(showKey(k("Home"), "", false).command).toBe("first");
    expect(showKey(k("End"), "", false).command).toBe("last");
  });

  describe("навигатор слайдов: цифра открывает, номер набирается в поле", () => {
    const nav = (key: string, buffer: string, mods = {}) => showKey(k(key, mods), buffer, false, 8);
    it("цифры дописываются, Backspace стирает", () => {
      let r = nav("1", "");
      expect(r).toEqual({ command: null, buffer: "1" });
      r = nav("2", r.buffer);
      expect(r).toEqual({ command: null, buffer: "12" });
      expect(nav("Backspace", "12")).toEqual({ command: null, buffer: "1" });
    });
    it("+ и ↓ — следующий слайд в навигаторе, − и ↑ — предыдущий, в пределах колоды", () => {
      expect(nav("+", "3").buffer).toBe("4");
      expect(nav("=", "3").buffer).toBe("4");
      expect(nav("ArrowDown", "4").buffer).toBe("5");
      expect(nav("-", "5").buffer).toBe("4");
      expect(nav("ArrowUp", "4").buffer).toBe("3");
      expect(nav("+", "8").buffer).toBe("8");
      expect(nav("+", "47").buffer).toBe("8");
      expect(nav("-", "1").buffer).toBe("1");
      for (const key of ["+", "-", "ArrowDown", "ArrowUp"]) expect(nav(key, "4").command).toBe(null);
    });
    it("Return — к набранному слайду и закрыть; Esc — закрыть без перехода", () => {
      expect(nav("Enter", "12")).toEqual({ command: { goTo: 12 }, buffer: "" });
      expect(nav("Escape", "12")).toEqual({ command: null, buffer: "" });
    });
    it("пока навигатор открыт, другие клавиши показ не двигают", () => {
      for (const key of ["ArrowRight", " ", "b", "ArrowLeft"]) expect(nav(key, "4")).toEqual({ command: null, buffer: "4" });
      expect(nav("q", "5")).toEqual({ command: "end", buffer: "" });
    });
  });

  it("Esc, Q и точка заканчивают показ", () => {
    for (const key of ["Escape", "q", "."]) expect(showKey(k(key), "", false).command).toBe("end");
  });

  it("пауза: B — чёрный экран, W — белый, F — замереть; любая клавиша возобновляет", () => {
    expect(showKey(k("b"), "", false).command).toEqual({ pause: "black" });
    expect(showKey(k("w"), "", false).command).toEqual({ pause: "white" });
    expect(showKey(k("f"), "", false).command).toEqual({ pause: "freeze" });
    for (const key of ["ArrowRight", "b", "x", "Escape"]) expect(showKey(k(key), "", true).command).toBe("resume");
  });

  it("клавиши докладчика и окна", () => {
    const cases: Array<[string, unknown]> = [
      ["c", "pointer"],
      ["s", "slideNumber"],
      ["h", "hide"],
      ["x", "swap"],
      ["r", "resetTimer"],
      ["u", "notesUp"],
      ["d", "notesDown"],
      ["?", "help"],
      ["/", "help"],
      ["-", "navigator"],
    ];
    for (const [key, command] of cases) expect(showKey(k(key), "", false).command).toEqual(command);
    expect(showKey(k("=", { metaKey: true }), "", false).command).toBe("fontUp");
    expect(showKey(k("+", { metaKey: true }), "", false).command).toBe("fontUp");
    expect(showKey(k("-", { metaKey: true }), "", false).command).toBe("fontDown");
    expect(showKey(k("r", { metaKey: true }), "", false).command).toBe(null);
  });

  it("русская раскладка: клавиши по месту, как в английской", () => {
    expect(showKey(k("и"), "", false).command).toEqual({ pause: "black" });
    expect(showKey(k("я"), "", false).command).toBe("back");
    expect(showKey(k("к"), "", false).command).toBe("resetTimer");
  });
});
