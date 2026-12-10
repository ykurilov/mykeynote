// Масштаб холста сменился, пока идёт ввод (холст замерил своё место, «Масштаб», размер окна):
// поле раскладывается заново под новый масштаб — как поле, открытое сразу в нём.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { TextEditor } from "./TextEditor";

const theme = rendered.theme as unknown as Theme;
const roots: Root[] = [];
const hosts: HTMLElement[] = [];
afterEach(() => {
  roots.splice(0).forEach((r) => r.unmount());
  hosts.splice(0).forEach((h) => h.remove());
});

const content = {
  body: {
    paragraphs: [
      { runs: [{ text: "Раз ", style: {} }, { text: "два", style: { fontSize: 40 } }], style: {}, level: 0 },
      { runs: [{ text: "Три", style: {} }], style: {}, level: 0 },
    ],
  },
  role: "body",
  charStyle: { fontSize: 30 },
  paragraphStyle: { spaceAfter: 12, spaceBefore: 6 },
  insets: { top: 10, right: 10, bottom: 10, left: 10 },
  verticalAlign: "top",
  autofit: "none",
  columns: 1,
  columnGap: 18,
} as unknown as TextContent;

function editor(scale: number) {
  return <TextEditor frame={{ x: 0, y: 0, width: 600, height: 300, rotation: 0 }} content={content} theme={theme} scale={scale} fitScale={1} selectAll={false} onChange={() => {}} onExit={() => {}} />;
}

function mount(scale: number) {
  const host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 800px; height: 400px;";
  document.body.append(host);
  const root = createRoot(host);
  hosts.push(host);
  roots.push(root);
  flushSync(() => root.render(editor(scale)));
  return { root, field: host.querySelector<HTMLElement>(".text-editor")! };
}

/** То, что зависит от масштаба: отступы, высота строк, кегль кусков. */
const look = (field: HTMLElement) =>
  Array.from(field.children as HTMLCollectionOf<HTMLElement>).map((div) => ({
    padding: div.style.padding,
    lineHeight: div.style.lineHeight,
    sizes: Array.from(div.querySelectorAll<HTMLElement>("span")).map((s) => s.style.fontSize),
  }));

test("смена масштаба во время ввода: поле как открытое сразу в новом масштабе", () => {
  const moved = mount(0.5);
  flushSync(() => moved.root.render(editor(1)));
  const fresh = mount(1);
  expect(look(fresh.field)[0].sizes).toContain("40px");
  expect(look(moved.field)).toEqual(look(fresh.field));
  expect(moved.field.textContent).toBe(fresh.field.textContent);
});
