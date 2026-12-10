import { describe, expect, it } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { labelsApply, labelState, withCaption, withTitle, withTitlePosition } from "./objectLabels";

const base = { id: "a", frame: { x: 0, y: 0, width: 10, height: 10, rotation: 0 }, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false } as const;
const shape = (geometry: object = { type: "rectangle" }): SlideObject => ({ ...base, content: { type: "shape", geometry, fill: { type: "none" } } }) as unknown as SlideObject;
const textOf = (t: { body: { paragraphs: { runs: { text: string }[] }[] } } | undefined) => t?.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n");

describe("«Заголовок» и «Подпись» объекта", () => {
  it("есть у фигур и картинок, нет у линий, текста и таблиц", () => {
    expect(labelsApply([shape()])).toBe(true);
    expect(labelsApply([{ ...base, content: { type: "image" } } as unknown as SlideObject])).toBe(true);
    expect(labelsApply([shape({ type: "line", arrowStart: false, arrowEnd: false })])).toBe(false);
    expect(labelsApply([{ ...base, content: { type: "text" } } as unknown as SlideObject])).toBe(false);
    expect(labelsApply([shape(), { ...base, content: { type: "table" } } as unknown as SlideObject])).toBe(false);
    expect(labelsApply([])).toBe(false);
  });

  it("есть у заголовка и основного текста слайда; подписи у них по центру (замер Keynote 14 k10, k11)", () => {
    const text = (placeholder: string) => ({ ...base, placeholder, content: { type: "text" } }) as unknown as SlideObject;
    expect(labelsApply([text("title")])).toBe(true);
    expect(labelsApply([text("body")])).toBe(true);
    expect(labelsApply([text("subtitle")])).toBe(true);
    const o = withCaption(withTitle(text("body"), true), true);
    expect(o.title?.text.paragraphStyle.align).toBe("center");
    expect(o.caption?.paragraphStyle.align).toBe("center");
    expect(o.title?.text.charStyle.fontSize).toBe(16);
  });

  it("флажок включает текст по умолчанию вверху, слева, 16 пт, стилем «Подпись» (замер Keynote s55)", () => {
    const o = withCaption(withTitle(shape(), true), true);
    expect(textOf(o.title?.text)).toBe("Заголовок");
    expect(o.title?.position).toBe("top");
    expect(o.title?.text.role).toBe("caption");
    expect(o.title?.text.paragraphStyle.align).toBe("left");
    expect(o.title?.text.charStyle.fontSize).toBe(16);
    expect(o.title?.text.insets).toEqual({ top: 4, right: 4, bottom: 6, left: 4 });
    expect(textOf(o.caption)).toBe("Подпись");
    expect(o.caption?.charStyle.fontSize).toBe(16);
  });

  it("выключение убирает, повторное включение не трогает свой текст", () => {
    const o = withTitle(shape(), true);
    const edited = { ...o, title: { ...o.title!, text: { ...o.title!.text, body: { paragraphs: [{ runs: [{ text: "Итоги", style: {} }], style: {}, level: 0 }] } } } };
    expect(textOf(withTitle(edited, true).title?.text)).toBe("Итоги");
    expect(withTitle(edited, false).title).toBeUndefined();
    expect(withCaption(withCaption(shape(), true), false).caption).toBeUndefined();
  });

  it("положение меняется только у включённого заголовка", () => {
    expect(withTitlePosition(withTitle(shape(), true), "bottom").title?.position).toBe("bottom");
    expect(withTitlePosition(shape(), "bottom").title).toBeUndefined();
  });

  it("состояние флажков для нескольких объектов", () => {
    const on = withTitle(shape(), true);
    expect(labelState([on, on], "title")).toBe(true);
    expect(labelState([on, shape()], "title")).toBe("mixed");
    expect(labelState([shape()], "caption")).toBe(false);
  });
});
