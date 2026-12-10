import { describe, expect, it } from "vitest";
import type { ObjectStyle } from "../../bindings/ObjectStyle";
import type { SlideObject } from "../../bindings/SlideObject";
import builtinImageStylesShared from "./fixtures/builtinImageStyles.json";
import builtinLiveVideoStylesShared from "./fixtures/builtinLiveVideoStyles.json";
import { applyObjectStyle, builtinImageStyles, builtinLiveVideoStyles, lookTargets, styleKind, stylesOf } from "./styles";
import { testTheme } from "./testTheme";

const base = { id: "a", frame: { x: 0, y: 0, width: 10, height: 10, rotation: 0 }, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false } as const;
const shape = (geometry: object): SlideObject => ({ ...base, content: { type: "shape", geometry, fill: { type: "none" } } }) as unknown as SlideObject;
const style: ObjectStyle = {
  fill: { type: "solid", color: "#112233" },
  stroke: { color: "#445566", width: 2, dash: "solid" },
  shadow: { color: "#00000059", offsetX: 0, offsetY: 4, blur: 8 },
  reflection: { opacity: 0.4 },
};

describe("стили линии", () => {
  it("как первая страница Keynote: сплошная 1 пт цветами акцентов темы, без заливки", () => {
    const styles = stylesOf(testTheme, "line");
    expect(styles.map((s) => s.stroke)).toEqual(testTheme.palette.accents.map((color) => ({ color, width: 1, dash: "solid" })));
    expect(styles.every((s) => s.fill.type === "none" && !s.shadow && !s.reflection)).toBe(true);
  });

  it("у темы со своими стилями линии (белая, как «Основной белый» Keynote) — её стили, а не акценты", () => {
    const own: ObjectStyle[] = [{ fill: { type: "none" }, stroke: { color: "#00a5d1", width: 2, dash: "solid" } }, { fill: { type: "none" }, stroke: { color: "#ec1500", width: 6, dash: "chalk" } }];
    expect(stylesOf({ ...testTheme, themeLineStyles: own }, "line")).toEqual(own);
  });

  it("стиль меняет у линии только обводку, концы и изгиб остаются", () => {
    const line = { ...shape({ type: "line", arrowStart: false, arrowEnd: true, bend: 20, endHead: "bar" }), content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: true, bend: 20, endHead: "bar" }, fill: { type: "none" }, stroke: { color: "#000000", width: 6, dash: "dash" } } } as unknown as SlideObject;
    const out = applyObjectStyle(line, stylesOf(testTheme, "line")[1]);
    expect(out.content).toEqual({ ...line.content, stroke: { color: testTheme.palette.accents[1], width: 1, dash: "solid" } });
  });
});

describe("сетка стилей", () => {
  it("фигуры, линии и текстовые блоки", () => {
    expect(styleKind([shape({ type: "rectangle" })])).toBe("shape");
    // Линии — свои «Стили линии», как у Keynote; вперемешку с фигурами — никаких.
    expect(styleKind([shape({ type: "line", arrowStart: false, arrowEnd: false })])).toBe("line");
    expect(styleKind([shape({ type: "line", arrowStart: false, arrowEnd: false }), shape({ type: "rectangle" })])).toBeNull();
    expect(styleKind([])).toBeNull();
    const text = { ...base, content: { type: "text", role: "title" } } as unknown as SlideObject;
    expect(styleKind([text])).toBe("textBox");
    expect(styleKind([{ ...text, placeholder: "title" } as unknown as SlideObject])).toBe("shape");
  });

  it("стиль ложится на фигуру целиком", () => {
    const out = applyObjectStyle(shape({ type: "rectangle" }), style);
    expect(out.content.type === "shape" && out.content.fill).toEqual(style.fill);
    expect(out.content.type === "shape" && out.content.stroke).toEqual(style.stroke);
    expect(out.shadow).toEqual(style.shadow);
    expect(out.reflection).toEqual({ opacity: 0.4 });
  });

  it("у линии меняется только обводка", () => {
    const line = shape({ type: "line", arrowStart: false, arrowEnd: false });
    const out = applyObjectStyle(line, style);
    expect(out.content.type === "shape" && out.content.fill).toEqual({ type: "none" });
    expect(out.content.type === "shape" && out.content.stroke).toEqual(style.stroke);
  });
});

describe("вид группы", () => {
  it("заливка и обводка группы — у всех объектов внутри, и во вложенных группах", () => {
    const a = { ...shape({ type: "rectangle" }), id: "a" };
    const b = { ...shape({ type: "ellipse" }), id: "b" };
    const c = { ...shape({ type: "star", points: 5, innerRadius: 0.5 }), id: "c" };
    const inner = { ...base, id: "g2", content: { type: "group", objects: [b, c] } } as unknown as SlideObject;
    const outer = { ...base, id: "g1", content: { type: "group", objects: [a, inner] } } as unknown as SlideObject;
    expect(lookTargets([outer]).map((o) => o.id)).toEqual(["a", "b", "c"]);
    expect(styleKind(lookTargets([outer]))).toBe("shape");
    expect(lookTargets([a]).map((o) => o.id)).toEqual(["a"]);
  });
});

describe("стили изображений", () => {
  const image = { ...base, content: { type: "image", media: "m", description: "" } } as unknown as SlideObject;
  it("у картинки — шесть стилей Keynote с его числами, без заливки", () => {
    expect(styleKind([image])).toBe("image");
    expect(styleKind([image, shape({ type: "rectangle" })])).toBeNull();
    const styles = stylesOf(testTheme, "image");
    expect(styles).toHaveLength(6);
    expect(styles.every((s) => s.fill.type === "none")).toBe(true);
    const [plain, reflected, shadowed, black, lifted, framed] = styles;
    expect(plain).toEqual({ fill: { type: "none" } });
    // Набор «Простой белой» Keynote: отражение 50 %, тень вниз (размытие 20, сдвиг 10, 70 %, угол 270°).
    expect(reflected.reflection).toEqual({ opacity: 0.5 });
    expect(shadowed.shadow).toEqual({ color: "#000000b3", offsetX: 0, offsetY: 10, blur: 20 });
    // Чёрная обводка 2 пт; белая 2 пт с тенью (размытие 4, сдвиг 2, 70 %, угол 300°).
    expect(black).toEqual({ fill: { type: "none" }, stroke: { color: "#000000", width: 2, dash: "solid" } });
    expect(lifted.stroke).toEqual({ color: "#ffffff", width: 2, dash: "solid" });
    expect(lifted.shadow).toEqual({ color: "#000000b3", offsetX: 1, offsetY: 1.732051, blur: 4 });
    // Вместо «Официальной рамки с тенью» — белые поля с выгнутой тенью.
    expect(framed.stroke?.color).toBe("#ffffff");
    expect(framed.shadow?.kind?.type).toBe("curved");
  });
  it("у темы свой набор Keynote (`themeImageStyles`), правка документа главнее", () => {
    const own: ObjectStyle[] = [{ fill: { type: "none" }, stroke: { color: "#f5f5f5", width: 1, dash: "solid" } }];
    const themed = { ...testTheme, themeImageStyles: own };
    expect(stylesOf(themed, "image")).toEqual(own);
    const edited = { ...themed, keynoteImageStyles: [{ fill: { type: "none" } }] as ObjectStyle[] };
    expect(stylesOf(edited, "image")).toEqual([{ fill: { type: "none" } }]);
  });
  it("стиль кладёт на картинку обводку, тень и отражение", () => {
    const next = applyObjectStyle(image, style);
    if (next.content.type !== "image") throw new Error();
    expect(next.content.stroke).toEqual(style.stroke);
    expect(next.shadow).toEqual(style.shadow);
    expect(next.reflection).toEqual(style.reflection);
    const plain = applyObjectStyle(next, { fill: { type: "none" } });
    if (plain.content.type !== "image") throw new Error();
    expect(plain.content.stroke).toBeUndefined();
    expect(plain.shadow).toBeUndefined();
  });
});

describe("открытый контур пера — тоже линия", () => {
  it("стили линии у открытого контура, стили фигуры у замкнутого", () => {
    const path = (d: string, fill: object) =>
      ({ id: "p", frame: { x: 0, y: 0, width: 10, height: 10, rotation: 0 }, content: { type: "shape", geometry: { type: "path", d }, fill } }) as unknown as SlideObject;
    expect(styleKind([path("M0 0L1 1", { type: "none" })])).toBe("line");
    expect(styleKind([path("M0 0L1 0L0 1Z", { type: "solid", color: "#ff0000" })])).toBe("shape");
  });
});


describe("встроенные стили изображений", () => {
  it("те же шесть, что в ядре (`builtin_image_styles`): обе стороны сверяются с общим файлом", () => {
    expect(builtinImageStyles()).toEqual(builtinImageStylesShared);
  });

  it("шесть встроенных стилей видеотрансляции те же, что в ядре (`builtin_live_video_styles`)", () => {
    expect(builtinLiveVideoStyles()).toEqual(builtinLiveVideoStylesShared);
  });
});
