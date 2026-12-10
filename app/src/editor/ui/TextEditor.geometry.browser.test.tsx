// Текст при входе в ввод стоит ровно там же, где его нарисовало ядро.
// Случаи — logic/textGeometry/cases.json; где ядро ставит строки —
// render-lines.json (пишет `cargo test -p mk-render --test editor_geometry`).
// Поле ввода раскладывает те же случаи в браузере, тест сравнивает базовые
// линии и левые края строк. Шрифт — встроенный Inter, как у ядра в тесте
// (оно собрано только со встроенными шрифтами). Шрифт темы, например
// «Helvetica Neue», в этом наборе заменён на встроенный: на macOS он есть в
// системе, и браузер взял бы его вместо Inter — раскладка разошлась бы с ядром.
//
// Образцы могут отстать от cases.json и темы: это ловит тест на Rust
// (crates/render/tests/editor_geometry.rs), в том числе на Linux; тогда —
// `cargo test -p mk-render --test editor_geometry` (на macOS для system.json).
//
// Второй набор — только macOS, на Linux пропускается: как в приложении, ядро
// с системными шрифтами (render-lines.system.json), шрифт темы по умолчанию —
// системная Helvetica Neue, поле ввода берёт её же у браузера.
import { afterEach, describe, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import cases from "../logic/textGeometry/cases.json";
import rendered from "../logic/textGeometry/render-lines.json";
import renderedSystem from "../logic/textGeometry/render-lines.system.json";
import { TextEditor } from "./TextEditor";
import { loadLineBoxes, setLineBoxSource } from "../logic/lineBoxes";
import { fieldLineQueries } from "../logic/paragraphLayout";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { ParagraphLineBoxes } from "../../bindings/ParagraphLineBoxes";

interface Line {
  paragraph: number;
  baseline: number;
  x: number;
  text: string;
}
/** Строка ядра: ещё каждая буква и левый край её глифа, «буква@x» через пробел. */
type CoreLine = Line & { glyphs: string };
/** Строка поля: каждая буква и левый край её глифа. */
type FieldLine = Line & { glyphs: [string, number][] };
const coreGlyphs = (l: CoreLine): [string, number][] =>
  l.glyphs
    .split(" ")
    .filter(Boolean)
    .map((g) => {
      const at = g.lastIndexOf("@");
      return [g.slice(0, at), Number(g.slice(at + 1))];
    });

/**
 * Допуск в точках слайда (масштаб теста 1: точка = пиксель). WebKit — движок
 * окна приложения — совпадает с ядром точно, кроме начала строки: его WebKit
 * ставит на целый пиксель вниз (замер на Linux и macOS, при масштабе экрана
 * 1 и 2), строка с дробным началом — например, после широкого маркера «1.» —
 * стоит до пикселя левее. Chromium округляет подъём и спуск букв шрифта до
 * целых пикселей: строки у него стоят до пикселя выше. По вертикали WebKit
 * ставит строки как ядро до трети пикселя: больше — и при входе в ввод текст
 * на экране с двойной плотностью прыгает на пиксель (сборка 315).
 */
const CHROMIUM = /Chrome\//.test(navigator.userAgent);
const TOLERANCE = { x: 0.75, y: CHROMIUM ? 1.25 : 0.35 };
/** Буква внутри строки — не дальше полупикселя от глифа ядра (WebKit ставит буквы на целые пиксели). */
const GLYPH_TOLERANCE = 0.6;
const xOff = (dx: number) => (CHROMIUM ? Math.abs(dx) > TOLERANCE.x : dx > TOLERANCE.x || dx <= -1);

const BUNDLED_FONT = "MyKeynote Inter";
// Подставляет vitest.browser.config.ts: система, на которой запущены тесты.
declare const __HOST_IS_MACOS__: boolean;
const MACOS = __HOST_IS_MACOS__;
// WebKit на Linux — не движок приложения: буквы он ставит иначе, чем WebKit на macOS. Сверка WebKit с ядром — только на macOS.
const WEBKIT_OFF_MACOS = !CHROMIUM && !MACOS;
type Rendered = typeof rendered;
const bundledTheme = JSON.parse(JSON.stringify(rendered.theme), (key, value) => (key === "fontFamily" ? BUNDLED_FONT : value)) as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
  host = null;
});

type Answer = { query: LineBoxQuery; boxes: ParagraphLineBoxes };

/**
 * Строки абзацев, которые поле ввода просит у ядра, — из того же файла строк ядра (в браузере
 * ядра нет). Шрифт не сравниваем: в первом наборе тема подменена на встроенный Inter.
 */
function answerFromCore(answers: Answer[]) {
  const same = (a: LineBoxQuery, b: LineBoxQuery) =>
    a.rule === b.rule &&
    Math.abs(a.value - b.value) < 1e-6 &&
    Math.abs((a.style.fontSize ?? 0) - (b.style.fontSize ?? 0)) < 0.011 &&
    a.style.fontWeight === b.style.fontWeight &&
    a.style.bold === b.style.bold &&
    a.style.italic === b.style.italic &&
    a.style.script === b.style.script;
  setLineBoxSource(async (queries) =>
    queries.map((q) => {
      const hit = answers.find((a) => same(a.query, q));
      if (!hit) throw new Error(`нет строк ядра для ${JSON.stringify(q)} — перезапустите cargo test -p mk-render --test editor_geometry`);
      return hit.boxes;
    }),
  );
}

async function mount(c: (typeof cases)[number], fitScale: number, theme: Theme, answers: Answer[], scale = 1): Promise<HTMLElement> {
  answerFromCore(answers);
  // Как при входе в поле (SlideCanvas): строки ядра — до показа поля.
  await loadLineBoxes(fieldLineQueries(c.content as unknown as TextContent, theme, fitScale));
  for (const face of ["400 normal", "700 normal", "400 italic", "700 italic"]) {
    const [weight, style] = face.split(" ");
    await document.fonts.load(`${style} ${weight} 40px "MyKeynote Inter"`);
  }
  host = document.createElement("div");
  host.style.cssText = `position: absolute; left: 0; top: 0; width: ${c.width * scale}px; height: ${c.height * scale}px;`;
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(
      <TextEditor
        frame={{ x: 0, y: 0, width: c.width, height: c.height, rotation: 0 }}
        content={c.content as unknown as TextContent}
        theme={theme}
        scale={scale}
        fitScale={fitScale}
        onChange={() => {}}
        onExit={() => {}}
      />,
    ),
  );
  await document.fonts.ready;
  return host.querySelector<HTMLElement>(".text-editor")!;
}

/** Строки поля: первая буква каждой строки, её левый край и базовая линия. */
function fieldLines(field: HTMLElement, origin: DOMRect): FieldLine[] {
  type Start = { node: Text; offset: number; paragraph: number; x: number; text: string; glyphs: [string, number][] };
  const starts: Start[] = [];
  // Номер колонки по левому краю буквы: строки соседних колонок могут стоять
  // на одной высоте (выравнивание снизу), поэтому переход ловим по колонке.
  const style = getComputedStyle(field);
  const columns = parseInt(style.columnCount) || 1;
  const gap = parseFloat(style.columnGap) || 0;
  const box = field.getBoundingClientRect();
  const step = (field.clientWidth + gap) / columns;
  const columnOf = (r: DOMRect) => Math.floor((r.left - box.left + gap / 2) / step);
  Array.from(field.children).forEach((div, paragraph) => {
    const walker = document.createTreeWalker(div, NodeFilter.SHOW_TEXT);
    let prevLeft = Infinity;
    let prevColumn = -1;
    let current: Start | null = null;
    for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
      for (let i = 0; i < n.data.length; i++) {
        const ch = n.data[i];
        const range = document.createRange();
        range.setStart(n, i);
        range.setEnd(n, i + 1);
        const rects = Array.from(range.getClientRects()).filter((r) => r.width > 0 || r.height > 0);
        if (!rects.length) continue;
        const rect = rects[rects.length - 1];
        if (/\s/.test(ch)) {
          if (current) current.text += ch;
          continue;
        }
        // Строка кончилась, когда следующая буква оказалась левее предыдущей
        // или в следующей колонке.
        const column = columnOf(rect);
        // Колонки за последней поле прячет, как ядро: таких строк на экране нет.
        if (column >= columns) {
          const x = rect.left + rect.width / 2;
          const y = rect.top + rect.height / 2;
          const hit = x < innerWidth && y < innerHeight ? document.elementFromPoint(x, y) : null;
          expect(hit && field.contains(hit), `буква «${ch}» за последней колонкой видна`).toBeFalsy();
          continue;
        }
        if (!current || rect.left < prevLeft - 0.5 || column !== prevColumn) {
          current = { node: n, offset: i, paragraph, x: rect.left - origin.left, text: "", glyphs: [] };
          starts.push(current);
        }
        current.text += ch;
        current.glyphs.push([ch, rect.left - origin.left]);
        prevLeft = rect.left;
        prevColumn = column;
      }
    }
  });
  // Базовая линия — по пустому куску нулевого кегля и высоты строки сразу
  // после первой буквы строки: его верх лежит на базовой линии, а места для
  // переноса внутри слова он не даёт. С конца, чтобы разрезанные узлы не
  // сбили смещения прежних строк.
  const baselines = new Map<Start, number>();
  for (const s of [...starts].reverse()) {
    const probe = document.createElement("span");
    probe.style.cssText = "font-size: 0; line-height: 0; padding: 0; margin: 0; border: 0; position: static; top: auto;";
    const range = document.createRange();
    range.setStart(s.node, s.offset + 1);
    range.collapse(true);
    range.insertNode(probe);
    baselines.set(s, probe.getBoundingClientRect().top - origin.top);
  }
  return starts.map((s) => ({ paragraph: s.paragraph, baseline: baselines.get(s)!, x: s.x, text: s.text, glyphs: s.glyphs }));
}

const squash = (s: string) => s.replace(/\s+/g, "");

/** Ширина строки в шрифте: по ней видно, взял ли браузер системный шрифт. */
function textWidth(family: string): number {
  const probe = document.createElement("span");
  probe.style.cssText = `position: absolute; white-space: pre; font: 40px "${family}", monospace;`;
  probe.textContent = "Съешь же ещё этих мягких французских булок, да выпей чаю";
  document.body.append(probe);
  const width = probe.getBoundingClientRect().width;
  probe.remove();
  return width;
}

function defineGeometryTests(data: Rendered, theme: Theme, scale = 1) {
  for (const c of cases) {
    test(scale === 1 ? c.name : `${c.name}, масштаб ${Math.round(scale * 100)} %`, async () => {
      const expected = data.cases.find((r) => r.name === c.name)!;
      expect(expected, "нет случая в файле строк ядра — запустите cargo test -p mk-render --test editor_geometry").toBeTruthy();
      const field = await mount(c, expected.fitScale, theme, (expected as unknown as { lineBoxes: Answer[] }).lineBoxes, scale);
      const origin = host!.querySelector<HTMLElement>(".text-editor-frame")!.getBoundingClientRect();
      // Строки поля — в точках слайда.
      const got = fieldLines(field, origin).map((l) => ({ ...l, baseline: l.baseline / scale, x: l.x / scale, glyphs: l.glyphs.map(([ch, x]) => [ch, x / scale] as [string, number]) }));

      // Те же строки (перенос), затем положение каждой.
      expect(got.map((l) => `${l.paragraph}: ${squash(l.text)}`)).toEqual(
        (expected.lines as Line[]).map((l) => `${l.paragraph}: ${squash(l.text)}`),
      );
      const off = got
        .map((l, i) => {
          const e = (expected.lines as Line[])[i];
          // Расхождение — в пикселях экрана: поле ставит буквы по пикселям экрана при любом масштабе.
          return { line: i, text: squash(l.text).slice(0, 12), dy: +((l.baseline - e.baseline) * scale).toFixed(2), dx: +((l.x - e.x) * scale).toFixed(2) };
        })
        .filter((d) => Math.abs(d.dy) > TOLERANCE.y || xOff(d.dx));
      expect(off).toEqual([]);

      // Каждая буква строки — там же, где её глиф у ядра, в пределах пикселя: при входе в ввод
      // текст не должен ползти к концу строки. Строки, где буквы и глифы не сходятся один к одному
      // (лигатура, письмо справа налево), пропускаем.
      const byX = (g: [string, number][]) => [...g].sort((a, b) => a[1] - b[1]);
      const drift = got.flatMap((l, i) => {
        const mine = byX(l.glyphs);
        const core = byX(coreGlyphs((expected.lines as CoreLine[])[i]));
        if (mine.map((g) => g[0]).join("") !== core.map((g) => g[0]).join("")) return [];
        return mine
          .map(([ch, x], k) => ({ line: i, ch, dx: +((x - core[k][1]) * scale).toFixed(2) }))
          .filter((d) => Math.abs(d.dx) > GLYPH_TOLERANCE);
      });
      expect(drift).toEqual([]);
    });
  }
}

describe.skipIf(WEBKIT_OFF_MACOS)("поле ввода ставит строки там же, где ядро", () => {
  defineGeometryTests(rendered, bundledTheme);
});

describe.skipIf(WEBKIT_OFF_MACOS)("поле ввода ставит строки там же, где ядро, при масштабе 54 %", () => {
  defineGeometryTests(rendered, bundledTheme, 0.54);
});

describe.skipIf(!MACOS)("поле ввода с системным шрифтом ставит строки там же, где ядро приложения (macOS)", () => {
  test("системная Helvetica Neue есть и отличается от встроенного Inter", () => {
    expect(textWidth("Helvetica Neue")).not.toBeCloseTo(textWidth(BUNDLED_FONT), 0);
  });
  defineGeometryTests(renderedSystem as unknown as Rendered, renderedSystem.theme as unknown as Theme);
});
