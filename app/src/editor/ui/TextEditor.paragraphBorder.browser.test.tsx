// «Границы абзаца» в поле ввода, как в ядре (замер B6): рамка из абзацев рисуется на «Сдвиг границы»
// за колонкой, текст при этом не сдвигается, всё за рамкой объекта обрезано.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { TextEditor } from "./TextEditor";

const theme = JSON.parse(JSON.stringify(rendered.theme), (k, v) => (k === "fontFamily" ? "MyKeynote Inter" : v)) as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
});

function mount(border: object | undefined): HTMLElement {
  const content = {
    body: { paragraphs: ["Раз", "Два", "Три"].map((text) => ({ runs: [{ text, style: {} }], style: {}, level: 0 })) },
    role: "body",
    charStyle: { fontSize: 40 },
    paragraphStyle: { bullet: { type: "none" }, align: "left", spaceAfter: 0, spaceBefore: 0, leftIndent: 20, border },
    insets: { top: 10, right: 10, bottom: 10, left: 10 },
    verticalAlign: "top",
    autofit: "none",
    columns: 1,
    columnGap: 18,
  } as unknown as TextContent;
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 800px; height: 400px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(
      <TextEditor frame={{ x: 0, y: 0, width: 600, height: 300, rotation: 0 }} content={content} theme={theme} scale={1} fitScale={1} onChange={() => {}} onExit={() => {}} />,
    ),
  );
  return host.querySelector<HTMLElement>(".text-editor")!;
}

const textLeft = (div: HTMLElement) => {
  const r = document.createRange();
  r.selectNodeContents(div);
  return r.getBoundingClientRect().left;
};

test("рамка из абзацев: абзацы растянуты до боковых линий, текст на месте, поле обрезано рамкой", () => {
  const plain = mount(undefined);
  const before = [...plain.children].map((d) => textLeft(d as HTMLElement));
  root!.unmount();
  host!.remove();

  const box = { stroke: { color: "#000000ff", width: 1, dash: "solid" }, top: true, bottom: true, left: true, right: true, offset: 6, rounded: false };
  const field = mount(box);
  const divs = [...field.children] as HTMLElement[];
  const column = field.getBoundingClientRect();
  for (const [i, div] of divs.entries()) {
    const r = div.getBoundingClientRect();
    // Линии и фон — на всю колонку (отступ абзаца сдвигает только текст) и на 7 точек за неё.
    expect(r.left).toBeCloseTo(column.left - 7, 1);
    expect(r.right).toBeCloseTo(column.right + 7, 1);
    expect(textLeft(div)).toBeCloseTo(before[i], 1);
  }
  // Верх рамки только у первого абзаца, низ только у последнего; боковые линии у всех.
  const layerCount = (d: HTMLElement) => getComputedStyle(d).backgroundImage.split("linear-gradient").length - 1;
  expect(divs.map(layerCount)).toEqual([3, 2, 3]);
  expect(getComputedStyle(field.closest<HTMLElement>(".text-editor-box")!).clipPath).toContain("inset");
});
