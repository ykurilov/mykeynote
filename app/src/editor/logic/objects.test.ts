import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import { lineEndpoints } from "./geometry";

import {
  detachedLine,
  SHAPE_KINDS,
  cloneForPaste,
  newConnectionLine,
  newFreeConnectionLine,
  newImageObject,
  newObjectId,
  newLibraryShapeObject,
  newPenShape,
  newShapeObject,
  newTableObject,
  newTableObjectLikeKeynote,
  newTextBox,
  pastedTextBox,
  fitTextBox,
  fitTextToContent,
  textNaturalWidth,
  isEmptyText,
  plainText,
  withTextBoxPrompt,
  type ShapeKind,
} from "./objects";
import type { TableStyle } from "../../bindings/TableStyle";
import { currentTableStyle } from "./tableLook";
import { testTheme } from "./testTheme";

const slide = { width: 1920, height: 1080 };

describe("новые объекты", () => {
  it("id объекта как в ядре: o_ и 10 знаков", () => {
    expect(newObjectId()).toMatch(/^o_[0-9a-z]{10}$/);
    expect(newObjectId()).not.toBe(newObjectId());
  });

  it("текстовый блок как в Keynote: стиль «Основной текст» темы, отступ текста 0 пт, посередине по вертикали", () => {
    const o = newTextBox(slide);
    expect(o.frame.x + o.frame.width / 2).toBe(960);
    expect(o.content.type).toBe("text");
    if (o.content.type !== "text") return;
    expect(o.content.text.role).toBe("textBox");
    expect(o.content.text.autofit).toBe("growHeight");
    expect(o.content.text.verticalAlign).toBe("middle");
    // Отступ текста 0 пт явно, как «Отступ: Текст» у Keynote (замер knQ14-box): в теме старых файлов его нет.
    expect(o.content.text.paragraphStyle).toEqual({ textIndent: 0 });
    expect(o.content.text.charStyle).toEqual({});
    // «Текстовая вставка» нового блока у Keynote — 4 пт (вкладка «Макет», замер Keynote 14.5).
    expect(o.content.text.insets).toEqual({ top: 4, right: 4, bottom: 4, left: 4 });
  });

  it("вставленный текст — блок с вставкой 4 пт и отступом 0 пт, как у нового блока", () => {
    const o = pastedTextBox(slide, "Вставка");
    if (o.content.type !== "text") throw new Error("не текст");
    expect(o.content.text.body.paragraphs[0].runs[0].text).toBe("Вставка");
    expect(o.content.text.paragraphStyle).toEqual({ textIndent: 0 });
    expect(o.content.text.insets).toEqual({ top: 4, right: 4, bottom: 4, left: 4 });
    expect(o.content.text.autofit).toBe("growHeight");
  });

  it("размер блока — по тексту: самая узкая ширина в одну строку, высота по замеру, по центру", async () => {
    // Замер: строка «Текст» влезает в 120 пт, уже — переносится на две строки по 52 пт.
    const measure = async (_t: unknown, width: number) => (width >= 120 ? 52 : 104);
    const o = await fitTextBox(newTextBox(slide), slide, undefined, measure);
    expect(o.frame.width).toBe(120 + 8);
    expect(o.frame.height).toBe(52 + 8);
    expect(o.frame.x + o.frame.width / 2).toBeCloseTo(960, 0);
    expect(o.frame.y + o.frame.height / 2).toBeCloseTo(540, 0);
  });

  it("блок «растёт по тексту» после правки стиля берёт высоту по замеру, центр на месте (блок посередине), как у Keynote", async () => {
    const box = newTextBox(slide);
    if (box.content.type !== "text") throw new Error("не текст");
    const styled = { ...box, content: { ...box.content, text: { ...box.content.text, paragraphStyle: { spaceBefore: 20 } } } };
    const o = await fitTextToContent(box, styled, slide, async () => 128);
    expect(o.frame.height).toBe(128 + 8);
    expect(o.frame.y + o.frame.height / 2).toBe(box.frame.y + box.frame.height / 2);
  });

  it("без правки текста, с заданной высотой или без роста по тексту высота та же", async () => {
    const measure = async () => 500;
    const box = newTextBox(slide);
    const moved = { ...box, frame: { ...box.frame, x: 10 } };
    expect((await fitTextToContent(box, moved, slide, measure)).frame.height).toBe(box.frame.height);
    if (box.content.type !== "text") throw new Error("не текст");
    const text = { ...box.content.text, paragraphStyle: { spaceBefore: 20 } };
    const sized = { ...box, frame: { ...box.frame, height: 33 }, content: { ...box.content, text } };
    expect((await fitTextToContent(box, sized, slide, measure)).frame.height).toBe(33);
    const fixed = { ...box, content: { ...box.content, text: { ...text, autofit: "none" as const } } };
    expect((await fitTextToContent(box, fixed, slide, measure)).frame.height).toBe(box.frame.height);
  });

  // Замер: строка текста 200 пт; уже — переносится, высота строки 50.
  const lines200 = async (_t: unknown, w: number) => Math.ceil(200 / Math.max(1, w)) * 50;

  it("самая узкая ширина без переносов; длинная строка — по краю", async () => {
    const box = newTextBox(slide);
    if (box.content.type !== "text") throw new Error("не текст");
    expect(await textNaturalWidth(box.content.text, 1000, lines200)).toBe(200);
    expect(await textNaturalWidth(box.content.text, 150, lines200)).toBe(150);
  });

  it("дробное место у края слайда: поиск кончается за ограниченное число замеров", async () => {
    const box = newTextBox(slide);
    if (box.content.type !== "text") throw new Error("не текст");
    let calls = 0;
    // Строка 99,5 пт, места 100,5 (рамка с дробным x у края).
    const measure = async (_t: unknown, w: number) => (calls++, w >= 99.5 ? 50 : 100);
    expect(await textNaturalWidth(box.content.text, 100.5, measure)).toBe(100);
    expect(calls).toBeLessThan(25);
    calls = 0;
    const moved = { ...box, frame: { ...box.frame, x: 1920 - 108.5 } };
    const typed = { ...moved, content: { ...moved.content, text: { ...box.content.text } } };
    const o = await fitTextToContent(moved, typed, slide, measure);
    expect(o.frame.x + o.frame.width).toBeLessThanOrEqual(1920);
    expect(calls).toBeLessThan(25);
  });

  it("новый блок «ширина по тексту»: облегает текст, край по выключке на месте", async () => {
    const box = newTextBox(slide);
    if (box.content.type !== "text") throw new Error("не текст");
    expect(box.content.text.autoWidth).toBe(true);
    const typed = { ...box, content: { ...box.content, text: { ...box.content.text } } };
    const left = await fitTextToContent(box, typed, slide, lines200);
    expect(left.frame).toMatchObject({ x: box.frame.x, width: 208, height: 58 });
    const centered = { ...box, content: { ...box.content, text: { ...box.content.text, paragraphStyle: { align: "center" as const } } } };
    const mid = await fitTextToContent(box, centered, slide, lines200);
    expect(mid.frame.x + mid.frame.width / 2).toBe(box.frame.x + box.frame.width / 2);
    expect(mid.frame.width).toBe(208);
    const fixed = { ...typed, content: { ...typed.content, text: { ...typed.content.text, autoWidth: undefined } } };
    expect((await fitTextToContent(box, fixed, slide, lines200)).frame.width).toBe(box.frame.width);
    const resized = { ...typed, frame: { ...typed.frame, width: 500 } };
    const kept = await fitTextToContent(box, resized, slide, lines200);
    expect(kept.frame.width).toBe(500);
    expect(kept.content.type === "text" && kept.content.text.autoWidth).toBeFalsy();
  });

  it("каждая фигура из списка создаётся; заливка — акцент темы", () => {
    for (const kind of SHAPE_KINDS) {
      const o = newShapeObject(kind.id, slide, testTheme);
      expect(o.content.type).toBe("shape");
    }
    const rect = newShapeObject("rectangle", slide, testTheme);
    if (rect.content.type === "shape")
      expect(rect.content.fill).toEqual({
        type: "solid",
        color: testTheme.palette.accents[0],
      });
    const line = newShapeObject("line", slide, testTheme);
    if (line.content.type === "shape") {
      expect(line.content.fill).toEqual({ type: "none" });
      // Как у Keynote 14 (замер k18): линия 2 пт цвета текста темы (в «Белой» — чёрная).
      expect(line.content.stroke).toEqual({ color: testTheme.palette.text, width: 2, dash: "solid" });
    }
  });

  it("новая линия из «Вставить › Линия», как у Keynote 14 (k18): косая 100×100 пт снизу слева вверх направо посередине слайда", () => {
    for (const kind of ["line", "arrowLine"] as const) {
      const { start, end } = lineEndpoints(newShapeObject(kind, slide, testTheme).frame);
      expect(start.x).toBeCloseTo(910);
      expect(start.y).toBeCloseTo(590);
      expect(end.x).toBeCloseTo(1010);
      expect(end.y).toBeCloseTo(490);
    }
  });

  it("новые фигуры из меню «Фигура» — размеров Keynote 14 посередине слайда (замер k23)", () => {
    const sizes: [ShapeKind, number, number][] = [
      ["rectangle", 100, 100], ["roundedRectangle", 100, 100], ["ellipse", 100, 100], ["triangle", 100, 100],
      ["arrow", 100, 100], ["callout", 100, 100], ["doubleArrow", 110, 100], ["star", 110, 110],
      ["pentagon", 110, 110], ["quoteBubble", 130, 64],
    ];
    for (const [kind, width, height] of sizes) {
      const o = newShapeObject(kind, slide, testTheme);
      expect({ kind, ...o.frame }).toMatchObject({ kind, width, height, x: 960 - width / 2, y: 540 - height / 2 });
    }
  });

  it("картинка сохраняет пропорции и влезает в слайд", () => {
    const o = newImageObject(
      { id: "m1", mime: "image/png", pixelSize: [4000, 1000], byteLen: 1 },
      slide,
    );
    expect(o.frame.width / o.frame.height).toBeCloseTo(4);
    expect(o.frame.width).toBeLessThanOrEqual(slide.width);
    expect(o.frame.x + o.frame.width / 2).toBeCloseTo(960);
  });

  it("картинка встаёт как у Keynote: в натуральную величину, уменьшается только до размера слайда, по центру", () => {
    // Замеры Keynote на слайде 1920×1080 (вкладка «Расстановка»).
    const at = (w: number, h: number) => newImageObject({ id: "m1", mime: "image/jpeg", pixelSize: [w, h], byteLen: 1 }, slide).frame;
    const portrait = at(1073, 1920);
    expect(portrait.height).toBe(1080);
    expect(portrait.width).toBeCloseTo(603.56, 0);
    expect(portrait.y).toBe(0);
    expect(portrait.x).toBeCloseTo(658.2, 0);
    const wide = at(4000, 2235);
    expect(wide.width).toBe(1920);
    expect(wide.height).toBeCloseTo(1072.8, 0);
    expect(wide.y).toBeCloseTo(3.6, 0);
    expect(at(1600, 1000)).toMatchObject({ x: 160, y: 40, width: 1600, height: 1000 });
    expect(at(400, 300)).toMatchObject({ x: 760, y: 390, width: 400, height: 300 });
  });

  it("снимок экрана Retina (144 dpi) встаёт в пунктах, как у Keynote: 1200×800 пикселей → 600×400", () => {
    const o = newImageObject({ id: "m1", mime: "image/png", pixelSize: [1200, 800], pointSize: [600, 400], byteLen: 1 }, slide);
    expect(o.frame).toMatchObject({ x: 660, y: 340, width: 600, height: 400 });
  });

  it("картинка, брошенная в точку, встаёт центром в эту точку", () => {
    const o = newImageObject(
      { id: "m1", mime: "image/png", pixelSize: [200, 100], byteLen: 1 },
      slide,
      { x: 300, y: 300 },
    );
    expect(o.frame).toEqual({
      x: 200,
      y: 250,
      width: 200,
      height: 100,
      rotation: 0,
    });
  });

  it("рамка таблицы — сумма колонок и строк", () => {
    const o = newTableObject(3, 4, slide);
    if (o.content.type !== "table") throw new Error();
    expect(o.frame.width).toBe(o.content.columns.reduce((a, b) => a + b, 0));
    expect(o.frame.height).toBe(
      o.content.rows.reduce((a, r) => a + r.height, 0),
    );
  });
  it("таблица с панели инструментов — в выбранном стиле, рамка по размеру", () => {
    const style: TableStyle = {
      look: {
        bodyFill: { type: "solid", color: "#abcdef" },
        headerRowFill: { type: "solid", color: "#112233" },
        headerColumnFill: { type: "none" },
        footerFill: { type: "none" },
      },
      grid: { color: "#000000", width: 1, dash: "solid" },
      gridlines: { bodyHorizontal: true, bodyVertical: true, headerRows: true, headerColumns: true, footerRows: true },
    };
    const o = newTableObject(4, 3, slide, style);
    if (o.content.type !== "table") throw new Error();
    const { type: _t, ...table } = o.content;
    expect(currentTableStyle(table, [style])).toBe(0);
    expect(o.frame.width).toBe(table.columns.reduce((a, b) => a + b, 0));
    expect(o.frame.height).toBe(table.rows.reduce((a, r) => a + r.height, 0));
    expect(o.frame.x).toBe((slide.width - o.frame.width) / 2);
  });
});

describe("новая таблица как в Keynote", () => {
  it("5 строк × 4 столбца, ячейки 432×130 по замеру Keynote, заголовок строки и столбца, первый стиль темы", () => {
    const style: TableStyle = {
      look: { bodyFill: { type: "none" }, headerRowFill: { type: "none" }, headerColumnFill: { type: "none" }, footerFill: { type: "none" }, separator: { color: "#000000", width: 3, dash: "solid" } },
      grid: { color: "#000000", width: 1, dash: "solid" },
      gridlines: { bodyHorizontal: true, bodyVertical: true, headerRows: true, headerColumns: true, footerRows: true },
    };
    const o = newTableObjectLikeKeynote(slide, [style, { ...style, grid: undefined }]);
    if (o.content.type !== "table") throw new Error();
    const { type: _t, ...table } = o.content;
    expect(table.rows.length).toBe(5);
    expect(table.columns).toEqual([432, 432, 432, 432]);
    expect(table.rows.every((r) => r.height === 130)).toBe(true);
    expect(table.headerRows).toBe(1);
    expect(table.headerColumns).toBe(1);
    expect(currentTableStyle(table, [style])).toBe(0);
    expect(o.frame).toMatchObject({ width: 1728, height: 650, x: 96, y: 215 });
  });

  it("вид из окошка «Таблица»: та же 5×4, меняются только заголовки и итоги (замер Keynote 02.12)", () => {
    const parts = (kind: Parameters<typeof newTableObjectLikeKeynote>[2]) => {
      const o = newTableObjectLikeKeynote(slide, [], kind);
      if (o.content.type !== "table") throw new Error();
      expect([o.content.rows.length, o.content.columns.length, o.frame.width, o.frame.height]).toEqual([5, 4, 1728, 650]);
      return [o.content.headerRows, o.content.headerColumns, o.content.footerRows];
    };
    expect(parts("headers")).toEqual([1, 1, 0]);
    expect(parts("basic")).toEqual([1, 0, 0]);
    expect(parts("plain")).toEqual([0, 0, 0]);
    expect(parts("sums")).toEqual([1, 1, 1]);
    // Высота у всех четырёх видов одна: итоги не добавляют строку, а занимают нижнюю.
    const heights = (["headers", "basic", "plain", "sums"] as const).map((k) => newTableObjectLikeKeynote(slide, [], k).frame.height);
    expect(new Set(heights).size).toBe(1);
  });

  it("без стилей в теме — та же таблица без стиля", () => {
    const o = newTableObjectLikeKeynote(slide, []);
    if (o.content.type !== "table") throw new Error();
    expect(o.content.rows.length).toBe(5);
    expect(o.content.headerColumns).toBe(1);
  });
});

describe("вставка", () => {
  it("копии получают новые id и сдвиг, заполнитель становится обычным объектом", () => {
    const src = { ...newTextBox(slide), placeholder: "title" as const };
    const [copy] = cloneForPaste([src], 2);
    expect(copy.id).not.toBe(src.id);
    expect(copy.frame.x).toBe(src.frame.x + 40);
    expect(copy.frame.y).toBe(src.frame.y + 40);
    expect(copy.placeholder).toBeUndefined();
  });
});

describe("фигура пера", () => {
  const frame = { x: 10, y: 20, width: 300, height: 200, rotation: 0 };
  it("замкнутая — с заливкой акцентом темы, открытая — линия 1 пт цвета акцента, как у Keynote", () => {
    const closed = newPenShape(frame, "M0 0L1 0L0 1Z", true, testTheme);
    const open = newPenShape(frame, "M0 0L1 1", false, testTheme);
    expect(closed.content).toMatchObject({ type: "shape", geometry: { type: "path", d: "M0 0L1 0L0 1Z" }, fill: { type: "solid", color: testTheme.palette.accents[0] } });
    expect(open.content).toMatchObject({ type: "shape", fill: { type: "none" }, stroke: { color: testTheme.palette.accents[0], width: 1, dash: "solid" } });
    expect(open.frame).toEqual(frame);
  });
});

it("соединительная линия держится за два объекта; как у Keynote — без стрелок, 2 пт цвета текста (k18)", () => {
  const line = newConnectionLine("o_a", "o_b", testTheme);
  expect(line.content).toMatchObject({
    type: "shape",
    geometry: { type: "line", arrowStart: false, arrowEnd: false, connector: true },
    stroke: { color: testTheme.palette.text, width: 2, dash: "solid" },
    connection: { start: "o_a", end: "o_b" },
  });
  expect(newConnectionLine("o_a", "o_b", testTheme, "curve").content).toMatchObject({ geometry: { bend: 60 } });
  // Угловая: путь ведёт ядро, поворот посередине.
  expect(newConnectionLine("o_a", "o_b", testTheme, "elbow").content).toMatchObject({ geometry: { elbow: { middle: 0.5 } }, connection: { start: "o_a", end: "o_b" } });
  // Как у Keynote: угловая обходит объекты через точку на 50 пт левее и ниже центра слайда 960 пт.
  expect(newConnectionLine("o_a", "o_b", testTheme, "elbow", { width: 1920, height: 1080 }).content).toMatchObject({ geometry: { elbow: { via: [860, 640] } } });
});

it("свободная угловая линия, как у Keynote: 100×100 пт посередине слайда, из левого верхнего угла вниз и вправо", () => {
  const line = newFreeConnectionLine({ width: 1920, height: 1080 }, testTheme, "elbow");
  expect(line.frame).toEqual({ x: 910, y: 490, width: 100, height: 100, rotation: 0 });
  expect(line.content).toMatchObject({ geometry: { type: "line", elbow: { startRight: false, startBottom: false, vertical: true, middle: 1 } } });
});

it("свободная соединительная линия, как у Keynote без двух выбранных объектов: посередине слайда, без привязки и стрелок", () => {
  const slide = { width: 1920, height: 1080 };
  const line = newFreeConnectionLine(slide, testTheme);
  // Соединительная, а не простая «Линия»: у Keynote у неё есть зелёная ручка и блок «Соединение» (k23).
  expect(line.content).toMatchObject({ type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false, connector: true }, stroke: { width: 2 } });
  expect(line.content.type === "shape" && line.content.connection).toBeFalsy();
  expect(newShapeObject("line", slide, testTheme).content).not.toHaveProperty("geometry.connector");
  // Как Keynote: короткая косая 100×100 пт снизу слева вверх направо, на любом размере слайда.
  for (const s of [slide, { width: 960, height: 540 }]) {
    const { start, end } = lineEndpoints(newFreeConnectionLine(s, testTheme).frame);
    const [cx, cy] = [s.width / 2, s.height / 2];
    expect(start.x).toBeCloseTo(cx - 50);
    expect(start.y).toBeCloseTo(cy + 50);
    expect(end.x).toBeCloseTo(cx + 50);
    expect(end.y).toBeCloseTo(cy - 50);
  }
  expect(newFreeConnectionLine(slide, testTheme, "curve").content).toMatchObject({ geometry: { bend: 60 } });
});

describe("новый скруглённый прямоугольник как у Keynote 14", () => {
  it("радиус угла 15 пт (замер k16, k17: «Расстановка › Радиус угла»)", () => {
    const o = newShapeObject("roundedRectangle", slide, testTheme);
    if (o.content.type !== "shape") throw new Error("не фигура");
    expect(o.content.geometry).toEqual({ type: "roundedRectangle", cornerRadius: 15 });
  });
});

describe("пустой текстовый блок — без единого знака, как у Keynote (knQ31-spaceall)", () => {
  it("пробел — знак: блок не пуст и подсказки не получает", () => {
    const space = plainText("textBox", " ");
    expect(isEmptyText(space)).toBe(false);
    expect(withTextBoxPrompt(space)).toBe(space);
  });
  it("совсем пустой — пуст и показывает подсказку", () => {
    const empty = plainText("textBox", "");
    expect(isEmptyText(empty)).toBe(true);
    expect(withTextBoxPrompt(empty)).not.toBe(empty);
  });
});

describe("линия, отпущенная от объектов", () => {
  it("теряет соединение, но хранит «Сдвиг» и остаётся соединительной, как у Keynote (k25)", () => {
    const o = newConnectionLine("a", "b", testTheme);
    if (o.content.type !== "shape") throw new Error();
    const content = detachedLine({ ...o.content, connection: { start: "a", end: "b", startOffset: 10, endOffset: 20 } });
    expect(content).not.toHaveProperty("connection");
    expect(content.geometry).toMatchObject({ type: "line", connector: true, offsets: [10, 20] });
  });

  it("без сдвига лишнего поля не пишет", () => {
    const o = newConnectionLine("a", "b", testTheme);
    if (o.content.type !== "shape") throw new Error();
    expect(detachedLine(o.content).geometry).not.toHaveProperty("offsets");
  });
});

describe("новая фигура — как у агента (addShape без frame)", () => {
  it("общие случаи с агентом: crates/agent/tests/fixtures/new_shape_sizes.json", () => {
    const shared = JSON.parse(readFileSync(new URL("../../../../crates/agent/tests/fixtures/new_shape_sizes.json", import.meta.url), "utf8")) as { cases: { kind: ShapeKind; size: [number, number]; geometry: unknown }[] };
    for (const c of shared.cases) {
      const { frame, content } = newShapeObject(c.kind, { width: 1920, height: 1080 }, testTheme);
      // Источник фигуры по умолчанию — редактор: таблица повторяет его, агент сверяется с таблицей.
      expect(content.type === "shape" && content.geometry, c.kind).toEqual(c.geometry);
      expect([frame.width, frame.height], c.kind).toEqual(c.size);
      expect([frame.x, frame.y], c.kind).toEqual([(1920 - c.size[0]) / 2, (1080 - c.size[1]) / 2]);
    }
  });
});

describe("заливка новой фигуры — как у темы Keynote 14.5", () => {
  const slide = { width: 1920, height: 1080 };
  const gradient = { type: "linearGradient" as const, angle: 90, stops: [{ offset: 0, color: "#2a62b7" }, { offset: 1, color: "#1f4591" }] };
  const fills = (theme: typeof testTheme) =>
    [newShapeObject("roundedRectangle", slide, theme), newLibraryShapeObject({ type: "rectangle" }, undefined, slide, theme), newPenShape({ x: 0, y: 0, width: 10, height: 10, rotation: 0 }, "M0 0L1 0L0 1Z", true, theme)].map(
      (o) => o.content.type === "shape" && o.content.fill,
    );

  it("своя у темы: меню «Фигура», раздел окна «Фигура» и замкнутое перо", () => {
    expect(fills({ ...testTheme, newShapeFill: gradient })).toEqual([gradient, gradient, gradient]);
  });

  it("у старых документов и чужих тем — первый акцент", () => {
    const accent = { type: "solid", color: testTheme.palette.accents[0] };
    expect(fills(testTheme)).toEqual([accent, accent, accent]);
  });

  const shadows = (theme: typeof testTheme) =>
    [newShapeObject("roundedRectangle", slide, theme), newLibraryShapeObject({ type: "rectangle" }, undefined, slide, theme), newPenShape({ x: 0, y: 0, width: 10, height: 10, rotation: 0 }, "M0 0L1 0L0 1Z", true, theme)].map((o) => o.shadow);

  it("тень — своя у темы, как у Keynote 14.5 («Портфолио», «Ремесло» и др.)", () => {
    const shadow = { color: "#00000080", offsetX: 0, offsetY: 2, blur: 4 };
    expect(shadows({ ...testTheme, newShapeShadow: shadow })).toEqual([shadow, shadow, shadow]);
  });

  it("без тени у темы — фигура без тени, у линии тени нет", () => {
    expect(shadows(testTheme)).toEqual([undefined, undefined, undefined]);
    const shadow = { color: "#00000080", offsetX: 0, offsetY: 2, blur: 4 };
    expect(newShapeObject("line", slide, { ...testTheme, newShapeShadow: shadow }).shadow).toBeUndefined();
  });
});
