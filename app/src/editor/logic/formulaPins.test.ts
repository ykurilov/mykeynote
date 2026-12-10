import { describe, expect, it } from "vitest";

import { pinInFormula, refPins, setRefPin } from "./formulaPins";

describe("закрепление строки и столбца ссылки", () => {
  it("ссылка без $ — ничего не закреплено", () => {
    expect(refPins("A2")).toEqual({ start: { row: false, col: false } });
  });

  it("$ перед буквой — столбец, перед числом — строка; у диапазона — у каждого края свои", () => {
    expect(refPins("$B1:C$2")).toEqual({ start: { row: false, col: true }, end: { row: true, col: false } });
  });

  it("имя таблицы не мешает", () => {
    expect(refPins("Цены::$A$1")).toEqual({ start: { row: true, col: true } });
  });

  it("строка закрепляется знаком $ перед номером и снимается", () => {
    expect(setRefPin("A2", "start", "row", true)).toBe("A$2");
    expect(setRefPin("A$2", "start", "row", false)).toBe("A2");
  });

  it("столбец — знаком $ перед буквами", () => {
    expect(setRefPin("AB12", "start", "col", true)).toBe("$AB12");
    expect(setRefPin("$AB$12", "start", "col", false)).toBe("AB$12");
  });

  it("у диапазона правится только свой край", () => {
    expect(setRefPin("B1:C2", "end", "row", true)).toBe("B1:C$2");
    expect(setRefPin("B1:C2", "start", "col", true)).toBe("$B1:C2");
  });

  it("с именем таблицы правится только адрес", () => {
    expect(setRefPin("Цены::A1:B3", "end", "col", true)).toBe("Цены::A1:$B3");
  });

  it("повторная установка ничего не меняет", () => {
    expect(setRefPin("$A$1", "start", "row", true)).toBe("$A$1");
  });
});

describe("закрепление в тексте формулы", () => {
  it("правит ссылку с нужным номером, остальное не трогает", () => {
    expect(pinInFormula("A1+СУММ(A1:B2)×2", [], 1, "end", "col", true)).toBe("A1+СУММ(A1:$B2)×2");
    expect(pinInFormula("A1+B1", [], 0, "start", "row", true)).toBe("A$1+B1");
  });

  it("ссылка на другую таблицу считается одной таблеткой", () => {
    expect(pinInFormula("Цены::A1+B1", ["Цены"], 1, "start", "col", true)).toBe("Цены::A1+$B1");
  });

  it("нет такой ссылки — формула как была", () => {
    expect(pinInFormula("A1", [], 3, "start", "row", true)).toBe("A1");
  });
});
