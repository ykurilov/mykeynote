// Как у Keynote 14.5 (замер kclip 05.12): текст, который не влез в фигуру, скрыт и при вводе —
// видны только целые строки, которые помещаются, и они стоят по выравниванию фигуры (по центру).
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { fontStack } from "../logic/paragraphLayout";
import { setLineBoxSource } from "../logic/lineBoxes";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { ParagraphLineBoxes } from "../../bindings/ParagraphLineBoxes";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
});

// Строки абзацев поле берёт у ядра (в браузере ядра нет) — из того же файла строк ядра, что и тест геометрии.
// Без ответа ядра поле раскладывается по запасным строкам браузера, и итог зависел от нагрузки.
type Answer = { query: LineBoxQuery; boxes: ParagraphLineBoxes };
const misses: string[] = [];
const answers = (rendered.cases as unknown as { lineBoxes: Answer[] }[]).flatMap((c) => c.lineBoxes);
setLineBoxSource(async (queries) =>
  queries.map((q) => {
    const hit = answers.find(
      ({ query: a }) =>
        a.rule === q.rule && Math.abs(a.value - q.value) < 1e-6 && Math.abs((a.style.fontSize ?? 0) - (q.style.fontSize ?? 0)) < 0.011 && a.style.fontWeight === q.style.fontWeight && a.style.italic === q.style.italic && a.style.script === q.style.script,
    );
    if (!hit) {
      misses.push(JSON.stringify(q));
      throw new Error(`нет строк ядра для ${JSON.stringify(q)}`);
    }
    return hit.boxes;
  }),
);

const object = (type: "shape" | "text", text: string) => {
  const t = { ...plainText("label", text), verticalAlign: "middle", charStyle: { fontSize: 48 } };
  return {
    id: "f",
    frame: { x: 400, y: 300, width: 400, height: 160, rotation: 0 },
    opacity: 1,
    locked: false,
    content: type === "shape" ? { type: "shape", geometry: { type: "rectangle" }, fill: { type: "solid", color: "#0a84ff" }, text: t } : { type: "text", text: t },
  } as unknown as SlideObject;
};

function show(o: SlideObject) {
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [o], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  useDocument.setState({ doc: "d1", presentation, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute: vi.fn(async () => null) } as never);
}

const frames = (n: number) => new Promise<void>((r) => { const step = (k: number) => (k ? requestAnimationFrame(() => step(k - 1)) : r()); step(n); });

async function edit(o: SlideObject) {
  // Как в приложении: шрифт темы загружен до входа в ввод.
  for (const weight of [400, 700]) await document.fonts.load(`${weight} 24px ${fontStack("Helvetica Neue")}`);
  show(o);
  useEditor.setState({ selectedObjects: ["f"], focus: "canvas", editing: { kind: "text", object: "f", selectAll: false } } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  const field = await vi.waitUntil(() => host!.querySelector<HTMLElement>("[contenteditable]"));
  await document.fonts.ready;
  await frames(6);
  const box = field.closest<HTMLElement>(".text-editor-box")!.getBoundingClientRect();
  const lines = Array.from(field.children as HTMLCollectionOf<HTMLElement>).map((div) => {
    // Строка — по рамке её букв: отступ выравнивания стоит внутри абзаца, рамка абзаца с ним не движется.
    const range = document.createRange();
    range.selectNodeContents(div);
    const r = range.getClientRects()[0] ?? div.getBoundingClientRect();
    // Видна строка, если точка в её середине попадает в само поле (обрезка снимает и попадание).
    const hit = document.elementFromPoint(r.left + 1, r.top + r.height / 2);
    return { text: div.textContent, rect: r, visible: r.height > 0 && !!hit && field.contains(hit) };
  });
  expect(misses, "поле просило строки, которых нет в render-lines.json").toEqual([]);
  return { box, lines };
}

function close() {
  root?.unmount();
  host?.remove();
  root = null;
  host = null;
}

test("ввод в фигуре: не влезшие строки скрыты, влезшие — по центру фигуры, как у Keynote 14.5", async () => {
  const { box, lines } = await edit(object("shape", "1\n2\n3\n4\n5"));
  close();
  // Как у ядра (text_format.rs): две строки стоят там же, где стояли бы, будь в фигуре только они.
  const { lines: fits } = await edit(object("shape", "1\n2"));
  const shown = lines.filter((l) => l.visible);
  expect(shown.map((l) => l.text)).toEqual(["1", "2"]);
  expect(fits.filter((l) => l.visible).map((l) => l.text)).toEqual(["1", "2"]);
  for (const l of shown) {
    expect(l.rect.top).toBeGreaterThanOrEqual(box.top - 1);
    expect(l.rect.bottom).toBeLessThanOrEqual(box.bottom + 1);
  }
  shown.forEach((l, i) => expect(Math.abs(l.rect.top - fits[i].rect.top), `строка ${l.text}: ${l.rect.top} против ${fits[i].rect.top}`).toBeLessThan(1));
});

test("ввод в текстовом блоке: все строки видны, как прежде", async () => {
  const { lines } = await edit(object("text", "1\n2\n3\n4\n5"));
  expect(lines.filter((l) => l.visible).map((l) => l.text)).toEqual(["1", "2", "3", "4", "5"]);
});
