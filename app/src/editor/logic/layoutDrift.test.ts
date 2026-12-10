import { describe, expect, test } from "vitest";
import type { Layout } from "../../bindings/Layout";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import { layoutChanged } from "./layoutDrift";

const ph = (id: string, kind: "title" | "body", text: string, y = 0): SlideObject =>
  ({
    id,
    frame: { x: 10, y, width: 100, height: 40, rotation: 0 },
    opacity: 1,
    locked: false,
    placeholder: kind,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    content: { type: "text", fill: { type: "none" }, text: { role: kind, body: { paragraphs: [{ runs: [{ text, style: { fontSize: 40 } }], style: { align: "left" }, level: 0 }] } } },
  }) as unknown as SlideObject;

const layout = { id: "l", name: "Заголовок", objects: [ph("lt", "title", "Заголовок слайда"), ph("lb", "body", "Текст", 100)] } as unknown as Layout;
const slide = (objects: SlideObject[]) => ({ id: "s", layout: "l", objects }) as unknown as Slide;
const fresh = () => [ph("t", "title", ""), ph("b", "body", "", 100)];
const text = (o: SlideObject) => (o.content as { text: { body: { paragraphs: { runs: { text: string; style: object }[] }[] } } }).text.body.paragraphs;

describe("повторно применить макет: изменит ли что-нибудь", () => {
  test("новый слайд из макета и набранный текст — нет", () => {
    expect(layoutChanged(slide(fresh()), layout)).toBe(false);
    const [t, b] = fresh();
    text(t)[0].runs = [{ text: "Док", style: { fontSize: 40 } }, { text: "лад", style: { fontSize: 40 } }];
    expect(layoutChanged(slide([t, b]), layout)).toBe(false);
  });

  test("сдвинутый заполнитель или своё оформление текста — да", () => {
    const [t, b] = fresh();
    t.frame = { ...t.frame, x: 50 };
    expect(layoutChanged(slide([t, b]), layout)).toBe(true);
    const [t2, b2] = fresh();
    text(b2)[0].runs[0].style = { fontSize: 40, bold: true };
    expect(layoutChanged(slide([t2, b2]), layout)).toBe(true);
  });

  test("для выбранного смотрит только на выбранные заполнители", () => {
    const [t, b] = fresh();
    b.frame = { ...b.frame, y: 300 };
    expect(layoutChanged(slide([t, b]), layout, new Set(["t"]))).toBe(false);
    expect(layoutChanged(slide([t, b]), layout, new Set(["b"]))).toBe(true);
    expect(layoutChanged(slide([t, b]), layout, new Set(["чужой"]))).toBe(false);
  });
});
