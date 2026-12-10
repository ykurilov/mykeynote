// При входе в ввод буквы не становятся жирнее. Ядро рисует буквы контурами
// (SVG), поле ввода — текстом WebKit. На macOS текст WebKit, как и у Keynote,
// проходит сглаживание шрифтов: край букв сдвинут наружу. Контуры ядра без
// него на 7–16 % светлее — при щелчке текст «жирнел». Окно приложения
// утолщает контуры так же (styles.css, .mk-smooth; SlideSvg ставит масштаб).
//
// Тест сравнивает, сколько «чернил» у одного и того же текста: слайд ядра
// (render-lines.system.json, тот же SVG, что в окне приложения) и поле ввода.
// Только WebKit на macOS: сглаживание шрифтов есть только там.
import { afterEach, describe, expect, test } from "vitest";
import { page } from "vitest/browser";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { ParagraphLineBoxes } from "../../bindings/ParagraphLineBoxes";
import cases from "../logic/textGeometry/cases.json";
import renderedSystem from "../logic/textGeometry/render-lines.system.json";
import { loadLineBoxes, setLineBoxSource } from "../logic/lineBoxes";
import { fieldLineQueries } from "../logic/paragraphLayout";
import { SlideSvg } from "../../core/SlideSvg";
import { TextEditor } from "./TextEditor";

declare const __HOST_IS_MACOS__: boolean;
const WEBKIT_ON_MAC = __HOST_IS_MACOS__ && !/Chrome\//.test(navigator.userAgent);

type Answer = { query: LineBoxQuery; boxes: ParagraphLineBoxes };
type Sample = { name: string; fitScale: number; lineBoxes: Answer[]; svg?: string };
const samples = (renderedSystem as unknown as { cases: Sample[] }).cases.filter((c) => c.svg);
const theme = (renderedSystem as unknown as { theme: Theme }).theme;

/** Доля разницы «чернил» поля и ядра, которую ещё не видно глазом; до починки было 7–16 %. */
const INK_TOLERANCE = 0.03;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
  host = null;
});

function window_(width: number, height: number): HTMLElement {
  host = document.createElement("div");
  host.style.cssText = `position: absolute; left: 0; top: 0; width: ${width}px; height: ${height}px; overflow: hidden; background: #fff;`;
  document.body.append(host);
  root = createRoot(host);
  return host;
}

/** Сумма «чернил» снимка: насколько пиксели отличаются от фона (самого частого цвета), в долях пикселя. */
async function ink(element: HTMLElement): Promise<number> {
  const base64 = await page.screenshot({ element, save: false });
  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob());
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  const g = canvas.getContext("2d")!;
  g.drawImage(bitmap, 0, 0);
  const { data } = g.getImageData(0, 0, bitmap.width, bitmap.height);
  const counts = new Map<number, number>();
  for (let i = 0; i < data.length; i += 4) {
    const key = (data[i] << 16) | (data[i + 1] << 8) | data[i + 2];
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const bg = [...counts].reduce((a, b) => (b[1] > a[1] ? b : a))[0];
  const [r, gr, b] = [bg >> 16, (bg >> 8) & 255, bg & 255];
  let sum = 0;
  for (let i = 0; i < data.length; i += 4) sum += Math.abs(data[i] - r) + Math.abs(data[i + 1] - gr) + Math.abs(data[i + 2] - b);
  return sum / (255 * 3);
}

async function coreInk(c: (typeof cases)[number], svg: string): Promise<number> {
  const box = window_(c.width, c.height);
  // Слайд 1920 точек на 1920 пикселей: масштаб 1, как у поля ввода ниже.
  flushSync(() => root!.render(<div style={{ width: 1920, height: 1080 }}><SlideSvg svg={svg} /></div>));
  await document.fonts.ready;
  return ink(box);
}

async function fieldInk(c: (typeof cases)[number], sample: Sample): Promise<number> {
  // Строки абзацев — ответы ядра из образца, как в TextEditor.geometry.browser.test.tsx.
  const same = (a: LineBoxQuery, b: LineBoxQuery) =>
    a.rule === b.rule &&
    Math.abs(a.value - b.value) < 1e-6 &&
    Math.abs((a.style.fontSize ?? 0) - (b.style.fontSize ?? 0)) < 0.011 &&
    a.style.fontWeight === b.style.fontWeight &&
    a.style.italic === b.style.italic &&
    a.style.script === b.style.script;
  setLineBoxSource(async (queries) =>
    queries.map((q) => {
      const hit = sample.lineBoxes.find((a) => same(a.query, q));
      if (!hit) throw new Error(`нет строк ядра для ${JSON.stringify(q)} — перезапустите cargo test -p mk-render --test editor_geometry`);
      return hit.boxes;
    }),
  );
  await loadLineBoxes(fieldLineQueries(c.content as unknown as TextContent, theme, sample.fitScale));
  const box = window_(c.width, c.height);
  flushSync(() =>
    root!.render(
      <TextEditor
        frame={{ x: 0, y: 0, width: c.width, height: c.height, rotation: 0 }}
        content={c.content as unknown as TextContent}
        theme={theme}
        scale={1}
        fitScale={sample.fitScale}
        onChange={() => {}}
        onExit={() => {}}
      />,
    ),
  );
  await document.fonts.ready;
  // Курсор мигает — на снимке его быть не должно.
  box.querySelector<HTMLElement>(".text-editor")!.style.caretColor = "transparent";
  return ink(box);
}

/** Утолщение края CoreText (как в Pathfinder): min(0,3 точки экрана; 0,0121 кегля в точках экрана). Обводка — вдвое шире. */
function coreTextStrokeWidth(fontSizeSlide: number, dppu: number): number {
  return (2 * Math.min(0.3, 0.0121 * fontSizeSlide * dppu)) / dppu;
}

describe.skipIf(!WEBKIT_ON_MAC)("при входе в ввод буквы не жирнеют (WebKit на macOS)", () => {
  test("в образце есть слайды ядра", () => expect(samples.length).toBeGreaterThan(0));
  for (const sample of samples) {
    test(sample.name, async () => {
      const c = cases.find((x) => x.name === sample.name)!;
      const core = await coreInk(c, sample.svg!);
      // Контуры ядра утолщены так же, как CoreText утолщает текст поля и Keynote.
      const groups = [...host!.querySelectorAll<SVGGElement>(".mk-smooth")];
      expect(groups.length, "буквы ядра без утолщения сглаживания (.mk-smooth)").toBeGreaterThan(0);
      for (const g of groups) {
        const em = parseFloat(g.style.getPropertyValue("--mk-em"));
        const box = host!.querySelector<HTMLElement>(".slide-svg--filled")!;
        const dppu = parseFloat(box.style.getPropertyValue("--mk-dppu"));
        expect(parseFloat(getComputedStyle(g).strokeWidth)).toBeCloseTo(coreTextStrokeWidth(em, dppu), 3);
      }
      root?.unmount();
      host?.remove();
      const field = await fieldInk(c, sample);
      expect(core).toBeGreaterThan(0);
      // Безоконный WebKit не сглаживает шрифты: тогда поле и без него такое же — сравнивать «чернила» не с чем.
      host!.querySelector<HTMLElement>(".text-editor")!.style.setProperty("-webkit-font-smoothing", "antialiased");
      const thin = await ink(host!);
      if (field / thin - 1 < 0.02) return;
      expect(Math.abs(field / core - 1), `чернила поля ${field.toFixed(0)}, ядра ${core.toFixed(0)}`).toBeLessThan(INK_TOLERANCE);
    });
  }
});
