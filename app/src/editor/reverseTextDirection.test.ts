// @vitest-environment happy-dom
// «Изменить направление текста» ждёт ответ ядра, но ложится одним шагом отмены:
// из меню (объект) — одна команда с подписью, из поля (⌃⌘← / ⌃⌘→) — одна правка поля.
import { afterEach, describe, expect, test, vi } from "vitest";

vi.mock("./editorApi", () => ({ editorApi: { measureText: async () => 40 } }));

import type { Command } from "../bindings/Command";
import type { Slide } from "../bindings/Slide";
import type { SlideObject } from "../bindings/SlideObject";
import type { TextContent } from "../bindings/TextContent";
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { newTextBox } from "./logic/objects";
import { setTextDirectionSource } from "./logic/textDirections";
import { testDirectionAnswer } from "./logic/testTextDirections";
import { testTheme } from "./logic/testTheme";
import { reverseTextDirection } from "./textFormat";
import { textEditing } from "./ui/textEditing";

/** Ядро отвечает не сразу — как настоящее. */
const slowCore = async (texts: string[]) => (await new Promise((r) => setTimeout(r, 20)), texts.map(testDirectionAnswer));

function withText(box: SlideObject, text: string): SlideObject {
  if (box.content.type !== "text") throw new Error("не текст");
  const t = box.content.text;
  return { ...box, content: { ...box.content, text: { ...t, body: { paragraphs: [{ runs: [{ text, style: {} }], style: {}, level: 0 }] } } } };
}

function slideWith(box: SlideObject) {
  const commands: Command[] = [];
  let slide = { id: "s", objects: [box] } as unknown as Slide;
  useDocument.setState({
    doc: "d",
    currentSlide: "s",
    presentation: { slides: [slide], slideSize: { width: 1920, height: 1080 }, theme: testTheme },
    execute: async (c: Command) => {
      commands.push(c);
      const inner = c.type === "batch" ? c.commands[0] : c;
      if (inner.type !== "updateObjects") return;
      slide = { ...slide, objects: slide.objects.map((o) => inner.objects.find((n: SlideObject) => n.id === o.id) ?? o) };
      useDocument.setState({ presentation: { ...useDocument.getState().presentation!, slides: [slide] } });
    },
  } as never);
  useEditor.setState({ selectedObjects: [box.id] });
  return { commands, slide: () => slide };
}

afterEach(() => {
  for (const el of document.querySelectorAll("[data-test-field]")) textEditing.detach(el as HTMLElement);
});

describe("«Изменить направление текста» — один шаг отмены", () => {
  test("из меню: одна команда с подписью после ответа ядра", async () => {
    setTextDirectionSource(slowCore);
    const box = withText(newTextBox({ width: 1920, height: 1080 }), "שלום");
    const s = slideWith(box);
    await reverseTextDirection();
    expect(s.commands).toHaveLength(1);
    expect(s.commands[0]).toMatchObject({ type: "batch", label: "изменение направления текста", commands: [{ type: "updateObjects" }] });
    const o = s.slide().objects[0];
    expect(o.content.type === "text" && o.content.text.body.paragraphs[0].style.direction).toBe("ltr");
  });

  test("из поля: одна правка поля, команды объектов нет", async () => {
    setTextDirectionSource(slowCore);
    const box = withText(newTextBox({ width: 1920, height: 1080 }), "abc");
    const s = slideWith(box);
    let content = (box.content.type === "text" && box.content.text) as TextContent;
    const applyContent = vi.fn((patch: (c: TextContent) => TextContent) => void (content = patch(content)));
    const el = document.createElement("div");
    el.dataset.testField = "";
    textEditing.attach(el, { scale: 1, commit: vi.fn(), applyContent, read: () => content });
    await reverseTextDirection("rtl");
    expect(applyContent).toHaveBeenCalledTimes(1);
    expect(s.commands).toHaveLength(0);
    expect(content.body.paragraphs[0].style.direction).toBe("rtl");
  });

  test("поле закрыли, пока ждали ядро, — объект целиком не меняется", async () => {
    setTextDirectionSource(slowCore);
    const box = withText(newTextBox({ width: 1920, height: 1080 }), "abc");
    const s = slideWith(box);
    const el = document.createElement("div");
    const content = (box.content.type === "text" && box.content.text) as TextContent;
    textEditing.attach(el, { scale: 1, commit: vi.fn(), applyContent: vi.fn(), read: () => content });
    const done = reverseTextDirection("rtl");
    textEditing.detach(el);
    await done;
    expect(s.commands).toHaveLength(0);
  });
});
