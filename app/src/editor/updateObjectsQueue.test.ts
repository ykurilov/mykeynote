// Две быстрые правки из панели подряд: замер рамки асинхронный, вторая правка
// не должна взять слайд до первой и затереть её.
import { describe, expect, it, vi } from "vitest";

vi.mock("./editorApi", () => ({
  editorApi: { measureText: () => new Promise<number>((r) => setTimeout(() => r(40), 5)) },
}));

import type { Command } from "../bindings/Command";
import type { Slide } from "../bindings/Slide";
import type { SlideObject } from "../bindings/SlideObject";
import { useDocument } from "../core/store";
import { updateObjects } from "./actions";
import { newTextBox } from "./logic/objects";

describe("правки объекта по очереди", () => {
  it("вторая правка стиля блока «растёт по тексту» видит первую", async () => {
    const box = newTextBox({ width: 1920, height: 1080 });
    let slide: Slide = { id: "s", objects: [box] } as unknown as Slide;
    useDocument.setState({
      doc: "d",
      currentSlide: "s",
      presentation: { slides: [slide], slideSize: { width: 1920, height: 1080 } },
      execute: async (c: Command) => {
        if (c.type !== "updateObjects") return;
        const objects = slide.objects.map((o) => c.objects.find((n: SlideObject) => n.id === o.id) ?? o);
        slide = { ...slide, objects };
        useDocument.setState({ presentation: { ...useDocument.getState().presentation!, slides: [slide] } });
      },
    } as never);
    const style = (patch: object) => (o: SlideObject) =>
      o.content.type === "text" ? { ...o, content: { ...o.content, text: { ...o.content.text, paragraphStyle: { ...o.content.text.paragraphStyle, ...patch } } } } : o;
    const first = updateObjects(style({ spaceBefore: 20 }), { ids: [box.id] });
    const second = updateObjects(style({ spaceAfter: 10 }), { ids: [box.id] });
    await Promise.all([first, second]);
    const o = slide.objects[0];
    expect(o.content.type === "text" && o.content.text.paragraphStyle).toMatchObject({ spaceBefore: 20, spaceAfter: 10 });
  });
});
