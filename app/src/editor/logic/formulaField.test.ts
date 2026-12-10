// Строка редактора формул, как в Keynote: ссылки — «таблетки», знаки — × и ÷.
import { describe, expect, it } from "vitest";

import { cellName, fieldToFormula, formulaParts } from "./formulaField";

describe("формула кусками для строки редактора", () => {
  it("ссылка — таблетка, умножение — ×", () => {
    expect(formulaParts("B1*2")).toEqual([
      { kind: "ref", text: "B1", range: { row: 0, col: 1, rowEnd: 0, colEnd: 1 } },
      { kind: "text", text: "×2" },
    ]);
  });

  it("диапазон — одна таблетка, деление — ÷", () => {
    expect(formulaParts("SUM(A1:B2)/2")).toEqual([
      { kind: "fn", text: "SUM(", name: "SUM" },
      { kind: "ref", text: "A1:B2", range: { row: 0, col: 0, rowEnd: 1, colEnd: 1 } },
      { kind: "end", text: ")" },
      { kind: "text", text: "÷2" },
    ]);
  });

  it("диапазон, записанный задом наперёд, выделяет те же ячейки", () => {
    expect(formulaParts("B2:A1")[0]).toEqual({ kind: "ref", text: "B2:A1", range: { row: 0, col: 0, rowEnd: 1, colEnd: 1 } });
  });

  it("строка в кавычках остаётся как есть, закреплённая ссылка — с $", () => {
    expect(formulaParts('"a*b"&$B$1')).toEqual([
      { kind: "text", text: '"a*b"&' },
      { kind: "ref", text: "$B$1", range: { row: 0, col: 1, rowEnd: 0, colEnd: 1 } },
    ]);
  });

  it("функция с цифрами в имени — не ссылка", () => {
    expect(formulaParts("LOG10(A1)")[0]).toEqual({ kind: "fn", text: "LOG10(", name: "LOG10" });
  });
});

describe("функция — плашка «ИМЯ ▾», её скобки — края плашки, как у Keynote", () => {
  const shape = (body: string) => formulaParts(body).map((p) => (p.kind === "ref" ? `[${p.text}]` : p.kind === "fn" ? `${p.name}{` : p.kind === "end" ? "}" : p.text));

  it("имя функции со скобкой — плашка, закрывающая скобка — её конец", () => {
    expect(shape("A2+СУММ(B2:C3)")).toEqual(["[A2]", "+", "СУММ{", "[B2:C3]", "}"]);
  });

  it("вложенные функции и обычные скобки: скобки без имени остаются текстом", () => {
    expect(shape("(1+2)*СУММ(A1;МАКС(B1;3))")).toEqual(["(1+2)×", "СУММ{", "[A1]", ";", "МАКС{", "[B1]", ";3", "}", "}"]);
    expect(shape("ЕСЛИ((A1+1)>2;1;0)")).toEqual(["ЕСЛИ{", "(", "[A1]", "+1)>2;1;0", "}"]);
  });

  it("в кавычках скобки и имена — просто текст; лишняя «)» — тоже текст; незакрытая функция — без конца", () => {
    expect(shape('ДЛСТР("СУММ(1)")')).toEqual(["ДЛСТР{", '"СУММ(1)"', "}"]);
    expect(shape("1)+2")).toEqual(["1)+2"]);
    expect(shape("СУММ(A1")).toEqual(["СУММ{", "[A1]"]);
  });

  it("имя с точкой и функция без аргументов", () => {
    expect(shape("БЕССЕЛЬ.J(1;2)+СЕГОДНЯ()")).toEqual(["БЕССЕЛЬ.J{", "1;2", "}", "+", "СЕГОДНЯ{", "}"]);
  });

  it("куски вместе — снова вся формула", () => {
    const body = "(1+2)*СУММ(A1;МАКС(B1;3))+ДЛСТР(\"а(б\")";
    expect(fieldToFormula(formulaParts(body).map((p) => p.text).join(""))).toBe(body);
  });
});

describe("из строки редактора — обратно в формулу", () => {
  it("× и ÷ становятся * и /, в кавычках — нет", () => {
    expect(fieldToFormula('B1×2÷A1&"×"')).toBe('B1*2/A1&"×"');
  });
});

it("имя ячейки — буквы столбца и номер строки", () => {
  expect(cellName(0, 1)).toBe("B1");
  expect(cellName(2, 27)).toBe("AB3");
});

describe("ссылки на другие таблицы слайда — тоже таблетки", () => {
  it("«Имя::B1» и «Имя::A1:B3» — таблетки с именем таблицы; регистр имени не важен, длинное имя раньше", () => {
    const names = ["Таблица 1", "Таблица 12", "Цены"];
    expect(formulaParts("СУММ(таблица 12::A1:B3)*Цены::$C$2+A1+Нет::B1", names)).toEqual([
      { kind: "fn", text: "СУММ(", name: "СУММ" },
      { kind: "ref", text: "таблица 12::A1:B3", range: { row: 0, col: 0, rowEnd: 2, colEnd: 1 }, table: "Таблица 12" },
      { kind: "end", text: ")" },
      { kind: "text", text: "×" },
      { kind: "ref", text: "Цены::$C$2", range: { row: 1, col: 2, rowEnd: 1, colEnd: 2 }, table: "Цены" },
      { kind: "text", text: "+" },
      { kind: "ref", text: "A1", range: { row: 0, col: 0, rowEnd: 0, colEnd: 0 } },
      { kind: "text", text: "+Нет::B1" },
    ]);
  });

  it("имя в кавычках — просто текст", () => {
    expect(formulaParts('"Цены::A1"', ["Цены"])).toEqual([{ kind: "text", text: '"Цены::A1"' }]);
  });
});

