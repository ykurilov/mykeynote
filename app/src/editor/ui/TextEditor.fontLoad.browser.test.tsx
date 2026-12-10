// Шрифт текста ещё не загружен, когда начинается ввод (встроенный Inter браузер грузит, только
// когда поле его попросило). Поле не раскладывает строки по запасному шрифту: при вводе текст
// не сдвигается, когда шрифт догрузился. Отдельный файл: здесь встроенный Inter не загружен заранее.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import interRegular from "../../../../assets/fonts/Inter/Inter-Regular.ttf?url";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import rendered from "../logic/textGeometry/render-lines.json";
import { loadLineBoxes, setLineBoxSource } from "../logic/lineBoxes";
import { fieldLineQueries } from "../logic/paragraphLayout";
import { loadFieldFonts } from "../logic/fieldFonts";
import { TextEditor } from "./TextEditor";

const theme = rendered.theme as unknown as Theme;
setLineBoxSource(async (queries: LineBoxQuery[]) =>
  queries.map((q) => {
    const size = q.style.fontSize ?? 30;
    const line = { height: size * 1.21, baseline: size * 0.97 };
    return { columnTop: line, next: line, natural: line.height, multiple: 1 };
  }),
);

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = host = null;
});

/** Шрифт, которого браузер ещё не загружал: свой для каждого теста. */
let fonts = 0;
function lateFont(): string {
  const family = `Late Inter ${++fonts}`;
  document.fonts.add(new FontFace(family, `url(${interRegular})`, { weight: "400" }));
  return family;
}

/** Плашка «Что будет сегодня» из тестовой презентации: текст посередине фигуры. */
const plate = (family: string) =>
  ({
    body: { paragraphs: [{ runs: [{ text: "Мы разберёмся в визуальных стилях игр", style: {} }], style: {}, level: 0 }] },
    role: "label",
    charStyle: { fontFamily: family, fontSize: 48, color: "#1b4535", fontWeight: 400 },
    paragraphStyle: { align: "left", bullet: { type: "none" } },
    insets: { top: 30, right: 40, bottom: 30, left: 90 },
    verticalAlign: "middle",
    autofit: "none",
    columns: 1,
    columnGap: 18,
  }) as unknown as TextContent;

async function mount(content: TextContent, scale: number) {
  // Как при входе в ввод (SlideCanvas): строки ядра и шрифты — до показа поля.
  await Promise.all([loadLineBoxes(fieldLineQueries(content, theme, 1)), loadFieldFonts(content, theme)]);
  host = document.createElement("div");
  host.style.cssText = `position: absolute; left: 0; top: 0; width: ${1600 * scale}px; height: ${232 * scale}px;`;
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(<TextEditor frame={{ x: 0, y: 0, width: 1600, height: 232, rotation: 0 }} content={content} theme={theme} scale={scale} selectAll={false} onChange={() => {}} onExit={() => {}} />),
  );
  return host.querySelector<HTMLElement>(".text-editor")!;
}

function tops(field: HTMLElement) {
  const out: number[] = [];
  const walker = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
    for (let i = 0; i < n.data.length; i++) {
      if (/\s|​/.test(n.data[i])) continue;
      const r = document.createRange();
      r.setStart(n, i);
      r.setEnd(n, i + 1);
      out.push(+r.getBoundingClientRect().top.toFixed(2));
    }
  }
  return out;
}

const frameOn = () => new Promise((r) => requestAnimationFrame(() => r(null)));

for (const scale of [0.54, 1]) {
  test(`шрифт догружается при входе в ввод — строка не сдвигается при наборе, масштаб ${scale * 100} %`, async () => {
    const family = lateFont();
    const field = await mount(plate(family), scale);
    await document.fonts.ready;
    await frameOn();
    const before = tops(field);
    const range = document.createRange();
    range.selectNodeContents(field);
    range.collapse(false);
    getSelection()!.removeAllRanges();
    getSelection()!.addRange(range);
    document.execCommand("insertText", false, " ");
    await frameOn();
    const after = tops(field);
    expect(after.map((t, i) => +(t - before[i]).toFixed(2)).filter((d) => Math.abs(d) > 0.01)).toEqual([]);
  });
}

// Поле показано раньше, чем шрифт загрузился (строки разложены по запасному шрифту). Догрузился —
// поле раскладывается заново само, без нажатия клавиши: строки как у поля, открытого с готовым шрифтом.
test("шрифт догрузился после показа поля — строки сразу как с готовым шрифтом", async () => {
  // Свой размер глифов: запасной шрифт на время загрузки точно отличается от этого.
  const family = `Late Inter ${++fonts}`;
  document.fonts.add(new FontFace(family, `url(${interRegular})`, { weight: "400", sizeAdjust: "130%" } as FontFaceDescriptors));
  const content = plate(family);
  await loadLineBoxes(fieldLineQueries(content, theme, 1));
  const field = await mountShown(content);
  expect([...document.fonts].find((f) => f.family === family)?.status, "шрифт ещё не загружен, когда поле показано").not.toBe("loaded");
  await document.fonts.ready;
  await frameOn();
  const fromTop = (f: HTMLElement) => tops(f).map((t) => t - f.getBoundingClientRect().top);
  const late = fromTop(field);
  const ready = fromTop(await mountShown(content));
  expect(late.length).toBeGreaterThan(0);
  expect(late.map((t, i) => +(t - ready[i]).toFixed(2)).filter((d) => Math.abs(d) > 0.01)).toEqual([]);
});

const shown: { root: Root; host: HTMLElement }[] = [];
afterEach(() => {
  for (const s of shown.splice(0)) {
    s.root.unmount();
    s.host.remove();
  }
});

/** Поле без ожидания шрифтов: как при вводе, начатом раньше их загрузки. Каждое — в своём месте страницы. */
async function mountShown(content: TextContent) {
  const box = document.createElement("div");
  box.style.cssText = `position: absolute; left: 0; top: ${shown.length * 300}px; width: 1600px; height: 232px;`;
  document.body.append(box);
  const r = createRoot(box);
  shown.push({ root: r, host: box });
  flushSync(() =>
    r.render(<TextEditor frame={{ x: 0, y: 0, width: 1600, height: 232, rotation: 0 }} content={content} theme={theme} scale={1} selectAll={false} onChange={() => {}} onExit={() => {}} />),
  );
  return box.querySelector<HTMLElement>(".text-editor")!;
}
