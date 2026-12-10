import { describe, expect, test } from "vitest";

import { capitalizeIndex } from "./autoCapitalize";

describe("заглавная в начале предложения, как у Keynote", () => {
  test("первое слово абзаца — после пробела", () => {
    expect(capitalizeIndex("helo ")).toBe(0);
  });
  test("первое слово после точки, восклицательного и вопросительного знаков", () => {
    expect(capitalizeIndex("Привет. мир ")).toBe(8);
    expect(capitalizeIndex("Ура! да ")).toBe(5);
    expect(capitalizeIndex("Как? так ")).toBe(5);
  });
  test("слово кончается знаком препинания", () => {
    expect(capitalizeIndex("helo,")).toBe(0);
    expect(capitalizeIndex("helo.")).toBe(0);
  });
  test("ведущие пробелы и кавычки не мешают", () => {
    expect(capitalizeIndex("  helo ")).toBe(2);
    expect(capitalizeIndex("«привет» ")).toBe(1);
  });
  test("не начало предложения — ничего", () => {
    expect(capitalizeIndex("Helo world ")).toBeNull();
    expect(capitalizeIndex("one, two ")).toBeNull();
  });
  test("уже заглавная, цифры, слово не закончено — ничего", () => {
    expect(capitalizeIndex("Helo ")).toBeNull();
    expect(capitalizeIndex("2024 ")).toBeNull();
    expect(capitalizeIndex("helo")).toBeNull();
    expect(capitalizeIndex(" ")).toBeNull();
  });
  test("адреса и имена файлов с точкой внутри не трогаем", () => {
    expect(capitalizeIndex("example.com ")).toBeNull();
  });
});
