// @vitest-environment happy-dom
// Комментарии на холсте и из панели: квадратик открывает стикер, ввод и «Удалить» идут в документ,
// «Комментарий» ставит пустой стикер у выбранного объекта, «Скрыть комментарии» прячет слой.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import type { Command } from "../../bindings/Command";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";

const sent: { command: Command; coalesce?: string }[] = [];
const rect = { id: "o_1", frame: { x: 700, y: 200, width: 100, height: 50, rotation: 0 }, content: { type: "shape" } } as unknown as SlideObject;
const leftRect = { id: "o_left", frame: { x: 160, y: 200, width: 100, height: 50, rotation: 0 }, content: { type: "shape" } } as unknown as SlideObject;
let slide: Slide;
let view: Record<string, unknown> = {};
let picked: SlideObject[] = [];
let other: Slide;
const opened: string[] = [];

vi.mock("@tauri-apps/api/core", () => ({ invoke: () => Promise.resolve("Анна Иванова") }));
vi.mock("../actions", () => ({
  currentSlide: () => slide,
  selectedObjects: () => picked,
  execute: (command: Command, coalesce?: string) => {
    sent.push({ command, coalesce });
    return Promise.resolve();
  },
  seal: () => Promise.resolve(),
  goToSlide: (id: string) => opened.push(id),
}));
vi.mock("../../core/store", () => {
  const state = () => ({
    presentation: { slides: [slide, other], slideSize: { width: 1920, height: 1080 } },
    documentPresentation: { view },
    layoutMode: false,
    execute: (command: Command) => {
      sent.push({ command });
      return Promise.resolve();
    },
  });
  const useDocument = (sel: (s: unknown) => unknown) => sel(state());
  useDocument.getState = state;
  return { useDocument };
});

import { useEditor } from "../editorState";
import { addComment, setCommentsHidden } from "../commentActions";
import { CommentLayer } from "./CommentLayer";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
async function mount() {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(CommentLayer, { slide, scale: 0.5 })));
}
beforeEach(() => {
  sent.length = 0;
  view = {};
  picked = [];
  opened.length = 0;
  other = { id: "s_2", objects: [], comments: [] } as unknown as Slide;
  useEditor.setState({ openComment: null });
  slide = { id: "s_1", objects: [rect], comments: [{ id: "c_1", author: "Анна", created: "2026-11-28T10:00:00Z", text: "Проверить", object: "o_1", x: 0, y: 0 }] } as unknown as Slide;
});
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("комментарии на холсте", () => {
  it("квадратик и жёлтая линия видны сразу; клик открывает заметку слева с ‹ ›", async () => {
    await mount();
    const marker = document.querySelector<HTMLButtonElement>(".comment-marker")!;
    expect([marker.style.left, marker.style.top]).toEqual(["336px", "100px"]);
    expect(document.querySelector<HTMLElement>(".comment-edge")?.style.height).toBe("25px");
    await act(async () => marker.click());
    expect(document.querySelector(".comment-note__author")?.textContent).toBe("Анна");
    expect(document.querySelector<HTMLTextAreaElement>(".comment-note__text")?.value).toBe("Проверить");
    const note = document.querySelector<HTMLElement>(".comment-note")!;
    expect(note.classList.contains("comment-note--right")).toBe(false);
    expect([note.style.left, note.style.top]).toEqual(["336px", `${100 + 12.5 - 78}px`]);
    expect(document.querySelector('[aria-label="Предыдущий комментарий"]')).not.toBeNull();
    expect(document.querySelector('[aria-label="Следующий комментарий"]')).not.toBeNull();
  });

  it("у левого края белая заметка открывается справа от объекта, не обрезаясь", async () => {
    slide = { id: "s_1", objects: [leftRect], comments: [{ id: "c_1", author: "Анна", created: "2026-11-28T10:00:00Z", text: "У края", object: "o_left", x: 160, y: 200 }] } as unknown as Slide;
    useEditor.setState({ openComment: "c_1" });
    await mount();
    const note = document.querySelector<HTMLElement>(".comment-note")!;
    expect(note.classList.contains("comment-note--right")).toBe(true);
    expect(note.style.left).toBe(`${80 + 50 + 12}px`);
  });

  it("«Готово» появляется при создании или правке; у пустой заметки «Готово» выключено", async () => {
    slide.comments![0].text = "";
    useEditor.setState({ openComment: "c_1" });
    await mount();
    expect(document.querySelector<HTMLButtonElement>(".comment-note__done")!.disabled).toBe(true);
    // При непустом тексте ввод включает «Готово» и закрывает заметку.
    act(() => root?.unmount());
    slide.comments![0].text = "Проверить";
    useEditor.setState({ openComment: "c_1" });
    await mount();
    const ta = document.querySelector<HTMLTextAreaElement>(".comment-note__text")!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(HTMLTextAreaElement.prototype, "value")!.set!.call(ta, "Проверить!");
      ta.dispatchEvent(new Event("input", { bubbles: true }));
    });
    const done = document.querySelector<HTMLButtonElement>(".comment-note__done")!;
    expect(done.disabled).toBe(false);
    await act(async () => done.click());
    expect(useEditor.getState().openComment).toBeNull();
  });

  it("«Удалить» убирает комментарий из слайда", async () => {
    useEditor.setState({ openComment: "c_1" });
    await mount();
    await act(async () => document.querySelector<HTMLButtonElement>(".comment-note__delete")!.click());
    expect(sent.at(-1)?.command).toEqual({ type: "setComments", slide: "s_1", comments: [] });
  });

  it("свободный стикер слайда виден всегда без подвала, а при клике показывает «Удалить» и ‹ ›", async () => {
    slide.comments = [{ id: "c_2", author: "Анна", created: "2026-11-28T10:00:00Z", text: "Слайд", x: 960, y: 540 }];
    await mount();
    const note = document.querySelector<HTMLElement>(".comment-note--slide")!;
    expect([note.style.left, note.style.top, note.style.width, note.style.height]).toEqual(["368px", "204px", "225px", "132px"]);
    expect(document.querySelector(".comment-note__footer")).toBeNull();
    // Клик переводит в режим правки и показывает «Удалить» + стрелки, без «Готово».
    await act(async () => {
      note.dispatchEvent(new PointerEvent("pointerdown", { bubbles: true }));
    });
    expect(useEditor.getState().openComment).toBe("c_2");
    expect(document.querySelector(".comment-note__done")).toBeNull();
    expect(document.querySelector(".comment-note__delete")).not.toBeNull();
    expect(document.querySelector('[aria-label="Предыдущий комментарий"]')).not.toBeNull();
    expect(document.querySelector('[aria-label="Следующий комментарий"]')).not.toBeNull();
  });

  it("стрелки листают комментарии по всей презентации, переходя на их слайд", async () => {
    slide.comments = [{ id: "c_2", author: "Анна", created: "2026-11-28T10:00:00Z", text: "Слайд", x: 960, y: 540 }];
    other.comments = [{ id: "c_3", author: "Анна", created: "2026-11-28T10:00:00Z", text: "Дальше", x: 960, y: 540 }];
    useEditor.setState({ openComment: "c_2" });
    await mount();
    // Как у Keynote, стрелки всегда активны; у первого «‹» ничего не делает.
    const prev = document.querySelector<HTMLButtonElement>('[aria-label="Предыдущий комментарий"]')!;
    expect(prev.disabled).toBe(false);
    await act(async () => prev.click());
    expect(useEditor.getState().openComment).toBe("c_2");
    await act(async () => document.querySelector<HTMLButtonElement>('[aria-label="Следующий комментарий"]')!.click());
    expect(opened).toEqual(["s_2"]);
    expect(useEditor.getState().openComment).toBe("c_3");
  });

  it("спрятанные комментарии не рисуются", async () => {
    view = { commentsHidden: true };
    await mount();
    expect(document.querySelector(".comment-marker")).toBeNull();
  });
});

describe("кнопка «Комментарий» и вид", () => {
  it("новый стикер — у выбранного объекта, от имени пользователя, сразу открыт", async () => {
    picked = [rect];
    await addComment();
    const cmd = sent.at(-1)!.command;
    if (cmd.type !== "setComments") throw new Error(cmd.type);
    const added = cmd.comments.at(-1)!;
    expect(added).toMatchObject({ author: "Анна Иванова", object: "o_1", text: "", x: 700, y: 200 });
    expect(useEditor.getState().openComment).toBe(added.id);
  });

  it("без выбранного объекта стикер встаёт в центр слайда", async () => {
    await addComment();
    const cmd = sent.at(-1)!.command;
    if (cmd.type !== "setComments") throw new Error(cmd.type);
    const added = cmd.comments.at(-1)!;
    expect(added).toMatchObject({ x: 960, y: 540 });
    expect(added.object).toBeUndefined();
  });

  it("спрятанные комментарии показываются перед новым; флаг вида не трогает остальное", async () => {
    view = { navigatorHidden: true, commentsHidden: true };
    await addComment();
    expect(sent[0].command).toEqual({ type: "setView", view: { navigatorHidden: true } });
    view = { navigatorHidden: true };
    await setCommentsHidden(true);
    expect(sent.at(-1)!.command).toEqual({ type: "setView", view: { navigatorHidden: true, commentsHidden: true } });
  });
});
