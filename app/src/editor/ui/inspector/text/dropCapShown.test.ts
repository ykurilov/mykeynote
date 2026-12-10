// Как у Keynote 14.5 (кадры ms-k/s2, mr-k/b1–b3): «Буквица» есть только у фигуры с текстом.
// У заполнителей (заголовок, подзаголовок, основной текст) и блока с кнопки «Текст» её нет — кроме случая, когда
// буквица там уже стоит (из старого документа или от агента): тогда секция видна, чтобы её можно было снять.
import { describe, expect, it } from "vitest";

import type { SlideObject } from "../../../../bindings/SlideObject";
import { dropCapShown } from "./dropCapShown";

const object = (type: string, placeholder?: string) =>
  ({ content: { type, text: { paragraphStyle: {}, body: { paragraphs: [{ style: {} }] } } }, placeholder }) as unknown as SlideObject;
const withDropCap = (own: number, paragraph: number, placeholder?: string) =>
  ({
    content: { type: "text", text: { paragraphStyle: { dropCapLines: own }, body: { paragraphs: [{ style: {} }, { style: { dropCapLines: paragraph } }] } } },
    placeholder,
  }) as unknown as SlideObject;

describe("«Буквица» во вкладке «Текст»", () => {
  it("есть у одной фигуры с текстом", () => {
    expect(dropCapShown([object("shape")])).toBe(true);
  });
  it("нет у заполнителей и текстового блока", () => {
    expect(dropCapShown([object("text", "title")])).toBe(false);
    expect(dropCapShown([object("text", "body")])).toBe(false);
    expect(dropCapShown([object("text")])).toBe(false);
  });
  it("нет у нескольких объектов и у таблицы", () => {
    expect(dropCapShown([object("shape"), object("shape")])).toBe(false);
    expect(dropCapShown([object("table")])).toBe(false);
  });
  it("есть у заполнителя и текстового блока, если буквица уже стоит — чтобы её снять", () => {
    expect(dropCapShown([withDropCap(3, 0, "body")])).toBe(true);
    expect(dropCapShown([withDropCap(0, 2)])).toBe(true);
    expect(dropCapShown([withDropCap(0, 0, "title")])).toBe(false);
    expect(dropCapShown([withDropCap(3, 0), withDropCap(3, 0)])).toBe(false);
  });
});
