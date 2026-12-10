// Выход из правки пустого текстового блока, как у Keynote (knQ29-esc): блок, пустой с самого начала,
// остаётся с подсказкой «Текст»; блок, чей текст стёрли, исчезает. Выбранным не остаётся ни один.
import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("./editorApi", () => ({ editorApi: { measureText: async () => 40 } }));
vi.mock("../core/api", async (load) => ({ ...(await load<object>()), core: new Proxy({}, { get: () => async () => {} }) }));

import type { Command } from "../bindings/Command";
import type { Slide } from "../bindings/Slide";
import type { SlideObject } from "../bindings/SlideObject";
import { useDocument } from "../core/store";
import { commitObjectText } from "./actions";
import { newTextBox, plainText } from "./logic/objects";
import { useEditor } from "./editorState";

let slide: Slide;

function open(box: SlideObject) {
  slide = { id: "s", objects: [box] } as unknown as Slide;
  useDocument.setState({
    doc: "d",
    currentSlide: "s",
    presentation: { slides: [slide], slideSize: { width: 1920, height: 1080 } },
    execute: async (c: Command) => {
      if (c.type === "updateObjects") slide = { ...slide, objects: slide.objects.map((o) => c.objects.find((n: SlideObject) => n.id === o.id) ?? o) };
      if (c.type === "deleteObjects") slide = { ...slide, objects: slide.objects.filter((o) => !c.objects.includes(o.id)) };
      useDocument.setState({ presentation: { ...useDocument.getState().presentation!, slides: [slide] } });
    },
  } as never);
  useEditor.setState({ selectedObjects: [box.id] });
}

const withText = (box: SlideObject, text: string): SlideObject =>
  box.content.type === "text" ? { ...box, content: { ...box.content, text: plainText("textBox", text) } } : box;

describe("выход из правки пустого блока", () => {
  beforeEach(() => useEditor.setState({ selectedObjects: [] }));

  it("новый блок без набора остаётся и больше не выбран", async () => {
    const box = newTextBox({ width: 1920, height: 1080 });
    open(box);
    await commitObjectText(box.id, plainText("textBox", ""), true, true);
    expect(slide.objects.map((o) => o.id)).toEqual([box.id]);
    expect(useEditor.getState().selectedObjects).toEqual([]);
  });

  it("набрал и стёр в новом блоке — блок остаётся", async () => {
    const box = newTextBox({ width: 1920, height: 1080 });
    open(box);
    await commitObjectText(box.id, plainText("textBox", "а"), false, true);
    await commitObjectText(box.id, plainText("textBox", ""), true, true);
    expect(slide.objects).toHaveLength(1);
  });

  it("стёр весь текст блока с текстом — блок исчезает", async () => {
    const box = withText(newTextBox({ width: 1920, height: 1080 }), "Раз");
    open(box);
    await commitObjectText(box.id, plainText("textBox", ""), false);
    await commitObjectText(box.id, plainText("textBox", ""), true);
    expect(slide.objects).toHaveLength(0);
    expect(useEditor.getState().selectedObjects).toEqual([]);
  });

  it("блок из одного пробела не удаляется", async () => {
    const box = withText(newTextBox({ width: 1920, height: 1080 }), "Раз");
    open(box);
    await commitObjectText(box.id, plainText("textBox", " "), true);
    expect(slide.objects).toHaveLength(1);
  });
});
