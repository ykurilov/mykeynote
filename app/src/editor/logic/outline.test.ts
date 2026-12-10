// «Вид › Структура» Keynote 14.5: строки — заголовок слайда и пункты его тела; ширина колонки 271–460.
import { describe, expect, it } from "vitest";
import { dragOutline, outlineMovedAt, outlineDropIndex, outlineItemDrop, outlineSlides, OUTLINE, outlineWidthOf, withOutline, withParagraphText, withSplitParagraph } from "./outline";

const para = (text: string, level = 0) => ({ runs: [{ text, style: { bold: true } }], style: {}, level });
const textObj = (id: string, placeholder: string | undefined, paragraphs: unknown[], locked = false) => ({
  id, placeholder, locked, content: { type: "text", text: { body: { paragraphs }, role: "body" } },
});
const slide = (id: string, objects: unknown[]) => ({ id, objects });

describe("строки структуры", () => {
  it("заголовок — текст заполнителя заголовка, пункты — абзацы тела с уровнем, пустой пункт — тоже строка", () => {
    const rows = outlineSlides([
      slide("a", [textObj("t", "title", [para("При"), para("вет")]), textObj("b", "body", [para("один"), para("", 0), para("два", 1)])]),
      slide("c", [textObj("x", undefined, [para("не заполнитель")])]),
    ] as never);
    expect(rows[0].title).toEqual({ slide: "a", object: "t", paragraph: -1, level: 0, text: "При\nвет" });
    expect(rows[0].items).toEqual([
      { slide: "a", object: "b", paragraph: 0, level: 0, text: "один" },
      { slide: "a", object: "b", paragraph: 1, level: 0, text: "" },
      { slide: "a", object: "b", paragraph: 2, level: 1, text: "два" },
    ]);
    expect(rows[1]).toEqual({ slide: "c", number: 2, title: { slide: "c", object: null, paragraph: -1, level: 0, text: "" }, items: [] });
  });

  it("у пустого тела (подсказка макета) строк пунктов нет", () => {
    const rows = outlineSlides([slide("a", [textObj("t", "title", [para("Т")]), textObj("b", "body", [para("")])])] as never);
    expect(rows[0].items).toEqual([]);
  });

  it("запертый заголовок не правится: объекта у строки нет", () => {
    const rows = outlineSlides([slide("a", [textObj("t", "title", [para("Т")], true)])] as never);
    expect(rows[0].title.object).toBeNull();
    expect(rows[0].title.text).toBe("Т");
  });
});

describe("правка строки", () => {
  const text = { body: { paragraphs: [para("ab"), { runs: [{ text: "c", style: { italic: true } }, { text: "d", style: {} }], style: {}, level: 1 }] }, role: "body" };
  it("абзац получает новый текст в стиле своего первого куска, уровень прежний", () => {
    const next = withParagraphText(text as never, 1, "новый");
    expect(next.body.paragraphs[1]).toEqual({ runs: [{ text: "новый", style: { italic: true } }], style: {}, level: 1 });
    expect(next.body.paragraphs[0]).toBe(text.body.paragraphs[0]);
  });
  it("куски абзаца со своими стилями и ссылками сохраняются: меняется только правленая часть", () => {
    const rich = { body: { paragraphs: [{ runs: [
      { text: "Плюс ", style: {} },
      { text: "жирный", style: { bold: true } },
      { text: " и ссылка", style: {}, link: { url: "https://a.b" } },
    ], style: {}, level: 0 }] }, role: "body" };
    const runs = (v: string) => withParagraphText(rich as never, 0, v).body.paragraphs[0].runs;
    // Дописали в конец — к последнему куску, ссылка на месте.
    expect(runs("Плюс жирный и ссылка!")).toEqual([rich.body.paragraphs[0].runs[0], rich.body.paragraphs[0].runs[1], { text: " и ссылка!", style: {}, link: { url: "https://a.b" } }]);
    // Поправили слово внутри жирного — жирный остался жирным, соседи не тронуты.
    expect(runs("Плюс жирнее и ссылка")).toEqual([rich.body.paragraphs[0].runs[0], { text: "жирнее", style: { bold: true } }, rich.body.paragraphs[0].runs[2]]);
    // Стёрли кусок целиком — он уходит.
    expect(runs("Плюс  и ссылка").map((r) => r.text)).toEqual(["Плюс ", " и ссылка"]);
  });

  it("у многострочного заголовка правка в одной строке не трогает куски других", () => {
    const title = { body: { paragraphs: [para("Раз"), { runs: [{ text: "Д", style: { italic: true } }, { text: "ва", style: {} }], style: {}, level: 0 }] }, role: "title" };
    const next = withParagraphText(title as never, -1, "Раз!\nДва");
    expect(next.body.paragraphs[1]).toBe(title.body.paragraphs[1]);
    expect(next.body.paragraphs[0].runs[0].text).toBe("Раз!");
  });

  it("заголовок (-1) — весь текст: строки по абзацам, у каждой свой стиль, новая строка — в стиле первой", () => {
    const next = withParagraphText(text as never, -1, "x\ny\nz");
    expect(next.body.paragraphs.map((p) => p.runs.map((r) => r.text).join(""))).toEqual(["x", "y", "z"]);
    expect(next.body.paragraphs[1].runs[0].style).toEqual({ italic: true });
    expect(next.body.paragraphs[2].runs[0].style).toEqual({ bold: true });
  });
});

describe("вид и ширина колонки", () => {
  it("структура выключает световой стол; исходная ширина не пишется", () => {
    expect(withOutline({ navigatorHidden: true, lightTable: true, lightTableScale: 2 }, { on: true })).toEqual({ navigatorHidden: false, lightTableScale: 2, outline: true });
    expect(withOutline({ navigatorHidden: false, outline: true, outlineWidth: 300 }, { width: OUTLINE.widthMin })).toEqual({ navigatorHidden: false, outline: true });
    expect(withOutline({ navigatorHidden: false, outline: true }, { on: false })).toEqual({ navigatorHidden: false });
  });
  it("ширина в пределах 271–460, утянул далеко влево — колонка свёрнута («Только слайд»)", () => {
    expect(outlineWidthOf(undefined)).toBe(271);
    expect(outlineWidthOf({ navigatorHidden: false, outlineWidth: 999 })).toBe(460);
    expect(dragOutline(300, 50)).toEqual({ width: 350, hidden: false });
    expect(dragOutline(300, -100)).toEqual({ width: 271, hidden: false });
    expect(dragOutline(300, -200)).toEqual({ width: 300, hidden: true });
  });
});

describe("Return в пункте", () => {
  it("режет абзац по курсору: хвост — новый пункт того же уровня, куски со стилями остаются при своём", () => {
    const text = { body: { paragraphs: [para("ноль"), { runs: [{ text: "Пер", style: { italic: true } }, { text: "вый", style: { bold: true } }], style: { align: "left" }, level: 1 }] }, role: "body" };
    const next = withSplitParagraph(text as never, 1, 4);
    expect(next.body.paragraphs).toEqual([
      text.body.paragraphs[0],
      { runs: [{ text: "Пер", style: { italic: true } }, { text: "в", style: { bold: true } }], style: { align: "left" }, level: 1 },
      { runs: [{ text: "ый", style: { bold: true } }], style: { align: "left" }, level: 1 },
    ]);
  });
  it("курсор в конце — новый пустой пункт в стиле последнего куска", () => {
    const text = { body: { paragraphs: [para("один")] }, role: "body" };
    const next = withSplitParagraph(text as never, 0, 4);
    expect(next.body.paragraphs[1]).toEqual({ runs: [{ text: "", style: { bold: true } }], style: {}, level: 0 });
  });
});

describe("перетаскивание слайда в структуре", () => {
  // Строки по 26: слайд 0 — заголовок; слайд 1 — заголовок и два пункта; слайд 2 — заголовок. Мышь — y.
  const row = (top: number, slide: number, title: boolean) => ({ top, height: 26, slide, title });
  const rows = [row(28, 0, true), row(54, 1, true), row(80, 1, false), row(106, 1, false), row(132, 2, true)];
  it("черта — ближняя граница строк; перед заголовком — место перед слайдом, между пунктами — за слайдом", () => {
    expect(outlineDropIndex(rows, 2, 30)).toEqual({ top: 28, toIndex: 0 });
    expect(outlineDropIndex(rows, 2, 60)).toEqual({ top: 54, toIndex: 1 });
    // Между пунктами слайда 1 (кадр o7) — за слайдом 1.
    expect(outlineDropIndex(rows, 2, 104)).toEqual({ top: 106, toIndex: 2 });
    expect(outlineDropIndex(rows, 0, 104)).toEqual({ top: 106, toIndex: 1 });
    expect(outlineDropIndex(rows, 0, 500)).toEqual({ top: 158, toIndex: 2 });
    expect(outlineDropIndex([], 0, 10)).toBeNull();
  });
});

describe("где пункты после переноса", () => {
  const line = (paragraph: number, text: string) => ({ slide: "s", object: "o", paragraph, level: 0, text });
  const drag = { slide: 0, paragraph: 1, count: 2, level: 0 };

  it("в своём слайде ниже себя — место сдвигается на размер блока, выше — не сдвигается", () => {
    expect(outlineMovedAt([], drag, true, 4)).toBe(2);
    expect(outlineMovedAt([], drag, true, 0)).toBe(0);
  });

  it("в чужом слайде — на месте броска; тело из пустых абзацев заменяется, пункты с начала", () => {
    expect(outlineMovedAt([line(0, "Рост"), line(1, "План")], drag, false, 1)).toBe(1);
    expect(outlineMovedAt([line(0, "")], drag, false, 1)).toBe(0);
  });
});

describe("перетаскивание пункта в структуре", () => {
  // Слайд 0 — заголовок (28) и пункты «А» (54, ур. 0), «Б» (80, ур. 1); слайд 1 — заголовок (106) и «В» (132, ур. 0);
  // слайд 2 — один заголовок (158). Пункт тащат вместе с подпунктами: from — его слайд, абзац, сколько строк, уровень.
  const title = (top: number, slide: number) => ({ top, height: 26, slide, title: true });
  const item = (top: number, slide: number, paragraph: number, level: number) => ({ top, height: 26, slide, title: false, paragraph, level });
  const rows = [title(28, 0), item(54, 0, 0, 0), item(80, 0, 1, 1), title(106, 1), item(132, 1, 0, 0), title(158, 2)];
  const dragA = { slide: 0, paragraph: 0, count: 2, level: 0 };
  const dragV = { slide: 1, paragraph: 0, count: 1, level: 0 };

  it("граница перед заголовком — в конец пунктов слайда над ним; под заголовком — в начало его пунктов", () => {
    expect(outlineItemDrop(rows, dragA, 110, 0)).toEqual({ top: 106, toSlide: 0, before: 2, level: 0, asSlide: false });
    expect(outlineItemDrop(rows, dragA, 134, 0)).toEqual({ top: 132, toSlide: 1, before: 0, level: 0, asSlide: false });
    expect(outlineItemDrop(rows, dragA, 160, 0)).toEqual({ top: 158, toSlide: 1, before: 1, level: 0, asSlide: false });
    // Под последним заголовком — в пустое тело последнего слайда.
    expect(outlineItemDrop(rows, dragA, 500, 0)).toEqual({ top: 184, toSlide: 2, before: 0, level: 0, asSlide: false });
    // Над первым заголовком места нет — ближняя граница ниже.
    expect(outlineItemDrop(rows, dragV, 20, 0)).toEqual({ top: 54, toSlide: 0, before: 0, level: 0, asSlide: false });
  });

  it("левее верхнего уровня, как в Keynote (кадры kd, ke), — бросок слайдом за слайдом места", () => {
    expect(outlineItemDrop(rows, dragV, 104, -2)).toEqual({ top: 106, toSlide: 0, before: 2, level: 0, asSlide: true });
    expect(outlineItemDrop(rows, dragA, 56, -1)).toEqual({ top: 54, toSlide: 0, before: 0, level: 0, asSlide: true });
  });

  it("внутрь своих подпунктов черта не встаёт", () => {
    expect(outlineItemDrop(rows, dragA, 80, 0)).not.toMatchObject({ top: 80 });
  });

  it("уровень — какой просит мышь, но не глубже шага от пункта над местом; в начале пунктов — только верхний", () => {
    expect(outlineItemDrop(rows, dragV, 104, 5)).toEqual({ top: 106, toSlide: 0, before: 2, level: 2, asSlide: false });
    expect(outlineItemDrop(rows, dragV, 82, 5)).toEqual({ top: 80, toSlide: 0, before: 1, level: 1, asSlide: false });
    expect(outlineItemDrop(rows, dragV, 56, 3)).toEqual({ top: 54, toSlide: 0, before: 0, level: 0, asSlide: false });
    // На своём месте пункт над местом — тот, что над самим пунктом (не он сам).
    expect(outlineItemDrop(rows, dragA, 110, 4)).toEqual({ top: 106, toSlide: 0, before: 2, level: 0, asSlide: false });
  });
});
