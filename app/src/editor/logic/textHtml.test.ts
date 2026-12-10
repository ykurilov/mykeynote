// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";

import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { bodyToHtml, htmlToBody } from "./textHtml";
import { testTheme } from "./testTheme";

const content = (): TextContent => ({
  body: {
    paragraphs: [
      {
        runs: [
          { text: "Жирный ", style: { bold: true } },
          { text: "красный", style: { color: "#ff0000", fontSize: 50 } },
        ],
        style: { align: "center" },
        level: 0,
      },
      {
        runs: [{ text: "второй", style: {} }],
        style: { spaceAfter: 30 },
        level: 1,
      },
    ],
  },
  role: "body",
  charStyle: {},
  paragraphStyle: {},
  insets: { top: 8, right: 8, bottom: 8, left: 8 },
  columns: 1,
  columnGap: 18,
  verticalAlign: "top",
  autofit: "none",
});

function roundTrip(html: string, base = content(), scale = 0.5) {
  const root = document.createElement("div");
  root.innerHTML = html;
  return htmlToBody(root, scale, base);
}

describe("текст ⇄ поле ввода", () => {
  it("круг без правок сохраняет текст, стили кусков и абзацев", () => {
    const c = content();
    const body = roundTrip(bodyToHtml(c, 0.5));
    expect(body).toEqual(c.body);
  });

  it("кегль в поле — в пикселях экрана, в модели — в точках слайда", () => {
    expect(bodyToHtml(content(), 0.5)).toContain("font-size: 25px");
  });

  it("в заметках (без темы) абзац со своим кеглем получает опору строки по этому кеглю", () => {
    const notes = {
      ...content(),
      body: {
        paragraphs: [
          { runs: [{ text: "Первая", style: { fontSize: 12 } }], style: {}, level: 0 },
          { runs: [{ text: "Вторая", style: { fontSize: 12 } }], style: {}, level: 0 },
        ],
      },
    };
    const html = bodyToHtml(notes, 1);
    expect(html).toContain('<div data-p="0" data-level="0" style="font-size: 12px">');
    expect(roundTrip(html, notes, 1)).toEqual(notes.body);
  });

  it("теги жирного, курсива и подчёркивания от WebKit становятся стилями", () => {
    const body = roundTrip('<div data-p="0">a<b>b</b><i>c</i><u>d</u></div>');
    expect(body.paragraphs[0].runs).toEqual([
      { text: "a", style: {} },
      { text: "b", style: { bold: true } },
      { text: "c", style: { italic: true } },
      { text: "d", style: { underline: true } },
    ]);
  });

  it("стили span: цвет rgb(), font-weight, кегль", () => {
    const body = roundTrip(
      '<div><span style="color: rgb(0, 128, 255); font-weight: normal; font-size: 30px">x</span></div>',
    );
    expect(body.paragraphs[0].runs[0].style).toEqual({
      color: "#0080ff",
      bold: false,
      fontSize: 60,
    });
  });

  it("Enter в WebKit копирует div — новый абзац наследует стиль абзаца", () => {
    const body = roundTrip(
      '<div data-p="1" data-level="1">раз</div><div data-p="1" data-level="1">два</div>',
    );
    expect(body.paragraphs).toHaveLength(2);
    expect(body.paragraphs[1].style).toEqual({ spaceAfter: 30 });
    expect(body.paragraphs[1].level).toBe(1);
  });

  it("пустое поле — один пустой абзац; текст без div — абзац", () => {
    expect(roundTrip("").paragraphs).toEqual([
      { runs: [{ text: "", style: {} }], style: {}, level: 0 },
    ]);
    expect(
      roundTrip("просто<div>дальше</div>").paragraphs.map(
        (p) => p.runs[0].text,
      ),
    ).toEqual(["просто", "дальше"]);
  });

  it("соседние куски с одинаковым стилем склеиваются", () => {
    const body = roundTrip("<div><b>а</b><b>б</b></div>");
    expect(body.paragraphs[0].runs).toEqual([
      { text: "аб", style: { bold: true } },
    ]);
  });

  it("«Авто» в поле: число по правому краю, после ввода остаётся «Авто»", () => {
    const c = content();
    c.body.paragraphs = [
      { runs: [{ text: "1 234", style: {} }], style: { align: "auto" }, level: 0 },
      { runs: [{ text: "Итого", style: {} }], style: { align: "auto" }, level: 0 },
    ];
    const root = document.createElement("div");
    root.innerHTML = bodyToHtml(c, 0.5);
    const blocks = Array.from(root.children) as HTMLElement[];
    expect(blocks.map((b) => b.style.textAlign)).toEqual(["right", "left"]);
    blocks[1].textContent = "99";
    expect(htmlToBody(root, 0.5, c).paragraphs.map((p) => p.style.align)).toEqual(["auto", "auto"]);
  });

  it("выравнивание абзаца читается из поля", () => {
    const body = roundTrip('<div style="text-align: right">x</div>');
    expect(body.paragraphs[0].style.align).toBe("right");
  });
});

describe("насыщенность, смещение, регистр и стиль символов в поле", () => {
  const themed: Theme = { ...testTheme, charStyles: [{ name: "Жирный", style: { bold: true } }] };

  it("не теряются при круге модель → поле → модель", () => {
    const c = content();
    c.body.paragraphs[0].runs = [
      {
        text: "а",
        style: { fontWeight: 500, baselineShift: 4, capitalization: "smallCaps" },
      },
      { text: "б", style: {}, charStyleName: "Жирный" },
    ];
    const root = document.createElement("div");
    root.innerHTML = bodyToHtml(c, 0.5, themed);
    const body = htmlToBody(root, 0.5, c, themed);
    expect(body.paragraphs[0].runs).toEqual([
      { text: "а", style: { fontWeight: 500, baselineShift: 4, capitalization: "smallCaps" } },
      { text: "б", style: {}, charStyleName: "Жирный" },
    ]);
  });

  it("поля шестерёнки не теряются, кегль надстрочного куска не уменьшается в модели", () => {
    const c = content();
    const style = {
      fontSize: 40,
      script: "superscript",
      ligatures: "none",
      outline: { on: true, color: "#ff0000", width: 2, dash: "dot" },
      textShadow: { on: true, color: "#00000080", offsetX: 3, offsetY: -3, blur: 1 },
      highlight: "#ffff00",
    } as const;
    c.body.paragraphs[0].runs = [{ text: "а", style: { ...style, outline: { ...style.outline }, textShadow: { ...style.textShadow } } }];
    const root = document.createElement("div");
    root.innerHTML = bodyToHtml(c, 0.5, themed);
    const span = root.querySelector("span")!;
    expect(span.style.fontSize).toBe("13.33px");
    expect(span.getAttribute("style")).toContain("-webkit-text-stroke: 1px");
    expect(span.getAttribute("style")).toContain("background-color:");
    const body = htmlToBody(root, 0.5, c, themed);
    expect(body.paragraphs[0].runs[0].style).toEqual(style);
  });

  it("в поле стиль символов показан его CSS, а регистр — через text-transform", () => {
    const c = content();
    c.body.paragraphs[0].runs = [
      { text: "а", style: { capitalization: "allCaps" }, charStyleName: "Жирный" },
    ];
    const html = bodyToHtml(c, 1, themed);
    expect(html).toContain("font-weight: 700");
    expect(html).toContain("text-transform: uppercase");
    expect(html).toContain('data-cs="Жирный"');
  });
  it("невидимый символ после «\\n» в конце абзаца в текст не идёт, а свой невидимый символ человека остаётся", () => {
    const text = (html: string) => roundTrip(html).paragraphs.map((p) => p.runs.map((r) => r.text).join(""));
    expect(text('<div data-p="0">Улица\n\u200B</div>')).toEqual(["Улица\n"]);
    expect(text('<div data-p="0">Улица\n<span>Дом\u200B</span></div>')).toEqual(["Улица\nДом"]);
    expect(text('<div data-p="0">Улица\n<span>\u200Bx</span></div>')).toEqual(["Улица\nx"]);
    expect(text('<div data-p="0">a\u200Bb\nc</div>')).toEqual(["a\u200Bb\nc"]);
    expect(text('<div data-p="0">без переноса\u200B</div>')).toEqual(["без переноса\u200B"]);
    const html = bodyToHtml({ ...content(), body: { paragraphs: [{ runs: [{ text: "Улица\n", style: {} }], style: {}, level: 0 }] } }, 0.5);
    expect(html).toContain("Улица\n\u200B");
  });
});
