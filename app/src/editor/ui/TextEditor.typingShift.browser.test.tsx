// При вводе текст не сдвигается ни на пиксель, как у Keynote: строки поля после нажатия клавиши
// стоят там же, где при входе в ввод. Виды текста — заголовок, текстовый блок, фигура с текстом
// посередине (плашка «Что будет сегодня»); масштаб холста — 54 % и 100 %.
import { afterEach, describe, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import rendered from "../logic/textGeometry/render-lines.json";
import { loadLineBoxes, setLineBoxSource } from "../logic/lineBoxes";
import { fieldLineQueries } from "../logic/paragraphLayout";
import { TextEditor } from "./TextEditor";

const FONT = "MyKeynote Inter";
const theme = JSON.parse(JSON.stringify(rendered.theme), (key, value) => (key === "fontFamily" ? FONT : value)) as Theme;

// Строки ядра (в браузере ядра нет): у каждого запроса — свои. Другой запрос после нажатия
// клавиши (шрифт, кегль, начертание прочитаны из поля не так, как из модели) сдвинул бы строки.
const asked: string[] = [];
setLineBoxSource(async (queries: LineBoxQuery[]) =>
  queries.map((q) => {
    const key = JSON.stringify(q);
    asked.push(key);
    let h = 0;
    for (const c of key) h = (h * 31 + c.charCodeAt(0)) % 9973;
    const size = q.style.fontSize ?? 30;
    const line = { height: size * 1.21 + (h % 5), baseline: size * 0.97 + (h % 7) / 2 };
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

// Как на слайде «Что будет сегодня» в тестовой презентации.
const text = (role: string, words: string, size: number, extra: object) =>
  ({
    body: { paragraphs: [{ runs: [{ text: words, style: {} }], style: {}, level: 0 }] },
    role,
    charStyle: { fontFamily: "Inter", fontSize: size, color: "#1b4535", fontWeight: 400 },
    paragraphStyle: { align: "left", bullet: { type: "none" } },
    insets: { top: 4, right: 4, bottom: 4, left: 4 },
    verticalAlign: "top",
    autofit: "none",
    columns: 1,
    columnGap: 18,
    ...extra,
  }) as unknown as TextContent;

const kinds = [
  { name: "заголовок", frame: { width: 1600, height: 110 }, content: text("body", "Что будет сегодня", 72, { charStyle: { fontFamily: "Montserrat", fontSize: 72, color: "#1b4535", fontWeight: 800 }, insets: { top: 0, right: 0, bottom: 0, left: 0 } }) },
  { name: "текстовый блок", frame: { width: 900, height: 200 }, content: text("body", "Первая строка текста и ещё немного слов, чтобы перенос", 36, {}) },
  {
    name: "фигура с текстом посередине",
    frame: { width: 1600, height: 232 },
    content: text("label", "Мы разберёмся в визуальных стилях игр", 48, { insets: { top: 30, right: 40, bottom: 30, left: 90 }, verticalAlign: "middle" }),
  },
];

async function mount(content: TextContent, frame: { width: number; height: number }, scale: number) {
  await loadLineBoxes(fieldLineQueries(content, theme, 1));
  await document.fonts.load(`800 40px "${FONT}"`);
  await document.fonts.load(`400 40px "${FONT}"`);
  host = document.createElement("div");
  host.style.cssText = `position: absolute; left: 0; top: 0; width: ${frame.width * scale}px; height: ${frame.height * scale}px;`;
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(<TextEditor frame={{ x: 0, y: 0, ...frame, rotation: 0 }} content={content} theme={theme} scale={scale} selectAll={false} onChange={() => {}} onExit={() => {}} />),
  );
  await document.fonts.ready;
  return host.querySelector<HTMLElement>(".text-editor")!;
}

/** Верх и низ каждой буквы поля (без пробелов) — по экрану. */
function glyphs(field: HTMLElement) {
  const out: { ch: string; top: number; left: number }[] = [];
  const walker = document.createTreeWalker(field, NodeFilter.SHOW_TEXT);
  for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
    for (let i = 0; i < n.data.length; i++) {
      if (/\s|​/.test(n.data[i])) continue;
      const r = document.createRange();
      r.setStart(n, i);
      r.setEnd(n, i + 1);
      const b = r.getBoundingClientRect();
      out.push({ ch: n.data[i], top: +b.top.toFixed(2), left: +b.left.toFixed(2) });
    }
  }
  return out;
}

const frameOn = () => new Promise((r) => requestAnimationFrame(() => r(null)));

describe("при вводе текст стоит на месте", () => {
  for (const scale of [0.54, 1]) {
    for (const kind of kinds) {
      test(`${kind.name}, масштаб ${scale * 100} %`, async () => {
        const field = await mount(kind.content, kind.frame, scale);
        const queriesAtEntry = asked.length;
        await frameOn();
        const before = glyphs(field);
        expect(before.length).toBeGreaterThan(5);
        // Курсор в конец, пробел — как при обычном вводе.
        const range = document.createRange();
        range.selectNodeContents(field);
        range.collapse(false);
        getSelection()!.removeAllRanges();
        getSelection()!.addRange(range);
        document.execCommand("insertText", false, " ");
        // Ответ ядра на новый запрос приходит не сразу: поле раскладывается заново по нему.
        await new Promise((r) => setTimeout(r, 50));
        await frameOn();
        const after = glyphs(field);
        const moved = after
          .map((g, i) => ({ ch: g.ch, dy: +(g.top - before[i].top).toFixed(2), dx: +(g.left - before[i].left).toFixed(2) }))
          .filter((d) => Math.abs(d.dy) > 0.01 || Math.abs(d.dx) > 0.01);
        expect(asked.slice(queriesAtEntry), "после нажатия клавиши поле просит у ядра другие строки").toEqual([]);
        expect(moved).toEqual([]);
      });
    }
  }
});

// Буквы ядра — контуры на дробных долях точки экрана. WebKit окна приложения (WKWebView) ставит строку
// букв поля на ближайшую целую точку экрана — до полуточки от ядра, лучше нельзя. Масштаб или сдвиг-
// преобразование у поля округляют хуже: при масштабе по высоте 1,0002 поле вставало на целый пиксель
// страницы, и текст при вводе уходил вниз до двух точек экрана (кадры окна при 100 %). Безоконный
// WebKit тестов так не округляет — проверяем само условие: у поля нет масштаба и преобразования.
test("поле без масштаба и преобразования: строки букв округляются до ближайшей точки экрана", async () => {
  const field = await mount(kinds[2].content, kinds[2].frame, 0.54);
  const cs = getComputedStyle(field);
  expect(cs.scale).toBe("none");
  expect(cs.transform).toBe("none");
});

// Карточка «1 Игрок тратит энергию…» (слайд 26 тестовой презентации): шрифт задан у куска текста, а не у
// объекта. Ядро, не найдя Inter в системе, рисует встроенным; поле брало только имя куска — без
// Inter в системе буквы становились рубленым по умолчанию (с засечками), строки переносились иначе.
test("шрифт куска текста без такого шрифта в системе — встроенный, как у ядра", async () => {
  const content = {
    ...kinds[1].content,
    body: {
      paragraphs: [
        { runs: [{ text: "1", style: { fontFamily: "Montserrat", color: "#9a6608", fontWeight: 800 } }], style: { spaceAfter: 6 }, level: 0 },
        { runs: [{ text: "Игрок тратит энергию на розыгрыш карт", style: { fontFamily: "Нет Такого Шрифта", fontSize: 40, fontWeight: 400 } }], style: {}, level: 0 },
      ],
    },
    charStyle: { fontSize: 36 },
  } as unknown as TextContent;
  const field = await mount(content, { width: 440, height: 300 }, 1);
  const run = Array.from(field.querySelectorAll<HTMLElement>("span")).find((s) => s.textContent?.startsWith("Игрок"))!;
  const reference = document.createElement("span");
  reference.style.cssText = `font: 400 40px "${FONT}"; white-space: nowrap; position: absolute;`;
  reference.textContent = "Игрок";
  document.body.append(reference);
  const probe = document.createElement("span");
  probe.style.cssText = `font-family: ${getComputedStyle(run).fontFamily}; font-size: 40px; font-weight: 400; white-space: nowrap; position: absolute;`;
  probe.textContent = "Игрок";
  document.body.append(probe);
  const [want, got] = [reference.getBoundingClientRect().width, probe.getBoundingClientRect().width];
  reference.remove();
  probe.remove();
  expect(got).toBeCloseTo(want, 1);
});

// Та же карточка: «на» привязано к «розыгрыш» неразрывным пробелом. Ядро не отрывает предлог, а
// WebKit в редактируемом поле по умолчанию переносит и по неразрывному пробелу — при входе в ввод
// строки карточки переносились иначе («энергию на / розыгрыш карт»).
test("неразрывный пробел в поле не переносится — строки как у ядра", async () => {
  const content = {
    ...kinds[1].content,
    body: { paragraphs: [{ runs: [{ text: "Игрок тратит энергию на розыгрыш карт", style: { fontSize: 40, fontWeight: 400 } }], style: {}, level: 0 }] },
    charStyle: { fontSize: 36 },
  } as unknown as TextContent;
  const field = await mount(content, { width: 440, height: 300 }, 1);
  const node = Array.from(field.querySelectorAll("span, div"))
    .flatMap((el) => Array.from(el.childNodes))
    .find((n): n is Text => n.nodeType === Node.TEXT_NODE && (n as Text).data.includes("розыгрыш"))!;
  const top = (word: string) => {
    const r = document.createRange();
    const at = node.data.indexOf(word);
    r.setStart(node, at);
    r.setEnd(node, at + 1);
    return r.getBoundingClientRect().top;
  };
  // Ширина такая, что «энергию на розыгрыш» в строку не входит: перенос где-то в этой части.
  expect(top("энергию")).toBeLessThan(top("розыгрыш"));
  expect(top("на ")).toBe(top("розыгрыш"));
});
