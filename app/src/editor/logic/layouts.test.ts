import { describe, expect, it } from "vitest";

import type { Command } from "../../bindings/Command";
import type { Presentation } from "../../bindings/Presentation";
import type { SlideObject } from "../../bindings/SlideObject";
import { copyLayout, copyName, defaultReplacement, deleteLayoutTitle, layoutSurface, layoutView, placeholderCommand, slideLayoutGuides, slidesOnLayout, surfaceLayout, toLayoutCommand } from "./layouts";
import { plainText } from "./objects";
import { testTheme } from "./testTheme";

const obj = (id: string, placeholder?: SlideObject["placeholder"]): SlideObject => ({
  id,
  frame: { x: 0, y: 0, width: 100, height: 50, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  ...(placeholder ? { placeholder } : {}),
  content: { type: "text", text: plainText("title", "Заголовок"), fill: { type: "none" } },
});

const presentation = (): Presentation =>
  ({
    title: "Тест",
    slideSize: { width: 1920, height: 1080 },
    theme: {
      ...testTheme,
      layouts: [
        { id: "title", name: "Титульный", objects: [obj("t1", "title")] },
        { id: "title-body", name: "Заголовок и текст", background: { type: "solid", color: "#102030" }, objects: [obj("d1"), obj("t2", "title"), obj("b2", "body")] },
        { id: "blank", name: "Пустой", objects: [], guides: [{ axis: "vertical", position: 960 }] },
      ],
    },
    slides: [
      { id: "s1", layout: "title-body", objects: [], notes: "", builds: [], skipped: false },
      { id: "s2", layout: "title-body", objects: [], notes: "", builds: [], skipped: false },
    ],
  }) as unknown as Presentation;

describe("поверхности макетов", () => {
  it("id поверхности и обратно", () => {
    expect(layoutSurface("blank")).toBe("layout:blank");
    expect(surfaceLayout("layout:blank")).toBe("blank");
    expect(surfaceLayout("s1")).toBeNull();
    expect(surfaceLayout(null)).toBeNull();
  });

  it("вид режима: вместо слайдов — макеты с их объектами и фоном", () => {
    const v = layoutView(presentation());
    expect(v.slides.map((s) => s.id)).toEqual(["layout:title", "layout:title-body", "layout:blank"]);
    expect(v.slides[1].objects.map((o) => o.id)).toEqual(["d1", "t2", "b2"]);
    expect(v.slides[1].background).toEqual({ type: "solid", color: "#102030" });
    expect(v.slides[0].background).toBeUndefined();
  });

  it("направляющие макета — на его поверхности", () => {
    const v = layoutView(presentation());
    expect(v.slides[2].guides).toEqual([{ axis: "vertical", position: 960 }]);
    expect(v.slides[0].guides ?? []).toEqual([]);
  });
});

describe("команды окна в режиме макетов", () => {
  it("правка объекта на поверхности заворачивается в editLayout", () => {
    const c: Command = { type: "deleteObjects", slide: "layout:title-body", objects: ["d1"] };
    expect(toLayoutCommand(c)).toEqual({ type: "editLayout", layout: "title-body", commands: [c] });
  });

  it("пакет правок одной поверхности — один editLayout (один шаг отмены)", () => {
    const a: Command = { type: "deleteObjects", slide: "layout:blank", objects: ["x"] };
    const b: Command = { type: "setSlideBackground", slide: "layout:blank", background: { type: "solid", color: "#000000" } };
    const batch: Command = { type: "batch", label: "Правка", commands: [a, b] };
    expect(toLayoutCommand(batch)).toEqual({ type: "editLayout", layout: "blank", commands: [batch] });
  });

  it("заметки и смена макета на поверхности не шлются", () => {
    expect(toLayoutCommand({ type: "setNotes", slide: "layout:blank", notes: "x" })).toBeNull();
    expect(toLayoutCommand({ type: "setSlideLayout", slide: "layout:blank", layout: "title" })).toBeNull();
    expect(toLayoutCommand({ type: "batch", label: "x", commands: [{ type: "setSlideSkipped", slide: "layout:blank", skipped: true }] })).toBeNull();
  });

  it("направляющие на поверхности правят макет", () => {
    const c: Command = { type: "setGuides", slide: "layout:blank", guides: [{ axis: "horizontal", position: 540 }] };
    expect(toLayoutCommand(c)).toEqual({ type: "editLayout", layout: "blank", commands: [c] });
  });

  it("команды без поверхности проходят как есть", () => {
    const c: Command = { type: "setLayoutName", layout: "blank", name: "Чистый" };
    expect(toLayoutCommand(c)).toBe(c);
  });
});

describe("галочки заполнителей макета", () => {
  it("убрать заголовок — удалить заполнитель с поверхности", () => {
    expect(placeholderCommand(presentation(), "title-body", "title", false)).toEqual({ type: "deleteObjects", slide: "layout:title-body", objects: ["t2"] });
  });

  it("включить основной текст — копия из другого макета с новым id", () => {
    const c = placeholderCommand(presentation(), "title", "body", true);
    expect(c?.type).toBe("insertObjects");
    const o = c && c.type === "insertObjects" ? c.objects[0] : null;
    expect(o?.placeholder).toBe("body");
    expect(o?.id).not.toBe("b2");
    expect(c && "slide" in c ? c.slide : null).toBe("layout:title");
  });

  it("заголовок на «Пустом» — как в «Заголовке и пунктах», а не в первом макете с заголовком", () => {
    const p = presentation();
    p.theme.layouts[0].objects[0].frame.y = 500;
    const c = placeholderCommand(p, "blank", "title", true);
    const o = c && c.type === "insertObjects" ? c.objects[0] : null;
    expect(o?.placeholder).toBe("title");
    expect(o?.id).not.toBe("t2");
    expect(o?.frame.y).toBe(0);
  });

  it("номер слайда, которого нет ни в одном макете, создаётся по умолчанию", () => {
    const c = placeholderCommand(presentation(), "blank", "slideNumber", true);
    const o = c && c.type === "insertObjects" ? c.objects[0] : null;
    expect(o?.placeholder).toBe("slideNumber");
    expect(o?.frame.y).toBeGreaterThan(900);
  });

  it("уже есть или уже нет — команды нет", () => {
    expect(placeholderCommand(presentation(), "title", "title", true)).toBeNull();
    expect(placeholderCommand(presentation(), "blank", "title", false)).toBeNull();
  });
});

describe("копия и удаление макета", () => {
  it("копия — новый id макета и объектов, тот же фон", () => {
    const l = presentation().theme.layouts[1];
    const c = copyLayout(l, "Копия");
    expect(c.id).not.toBe(l.id);
    expect(c.id.startsWith("l_")).toBe(true);
    expect(c.objects.map((o) => o.placeholder)).toEqual([undefined, "title", "body"]);
    expect(c.objects.some((o) => l.objects.some((x) => x.id === o.id))).toBe(false);
    expect(c.background).toEqual(l.background);
  });

  it("имя копии не повторяет существующие", () => {
    const p = presentation();
    expect(copyName(p, "Пустой")).toBe("Пустой копия");
    p.theme.layouts.push({ id: "x", name: "Пустой копия", objects: [] });
    expect(copyName(p, "Пустой")).toBe("Пустой копия 2");
  });

  it("сколько слайдов на макете и замена по умолчанию", () => {
    const p = presentation();
    expect(slidesOnLayout(p, "title-body")).toBe(2);
    expect(defaultReplacement(p, "title-body")).toBe("blank");
    expect(defaultReplacement(p, "blank")).toBe("title-body");
  });
});

describe("окно удаления макета", () => {
  it("заголовок как в Keynote, со склонением", () => {
    expect(deleteLayoutTitle(1)).toBe("1 слайд использует этот макет слайда.");
    expect(deleteLayoutTitle(3)).toBe("3 слайда используют этот макет слайда.");
    expect(deleteLayoutTitle(5)).toBe("5 слайдов используют этот макет слайда.");
    expect(deleteLayoutTitle(11)).toBe("11 слайдов используют этот макет слайда.");
    expect(deleteLayoutTitle(22)).toBe("22 слайда используют этот макет слайда.");
  });
});

describe("направляющие макета слайда (k108, k109)", () => {
  const guides = [{ axis: "vertical" as const, position: 701 }];
  const withGuides = (): Presentation => {
    const theme = structuredClone(testTheme);
    theme.layouts[0] = { ...theme.layouts[0], guides };
    return { slideSize: { width: 1920, height: 1080 }, theme, slides: [{ id: "s1", layout: theme.layouts[0].id, objects: [], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  };
  it("у слайда — направляющие его макета", () => {
    const p = withGuides();
    expect(slideLayoutGuides(p, p.slides[0])).toEqual(guides);
  });
  it("на самой поверхности макета их нет: там они свои, второй раз не считаются", () => {
    const p = withGuides();
    const surface = layoutView(p).slides[0];
    expect(surface.guides).toEqual(guides);
    expect(slideLayoutGuides(layoutView(p), surface)).toEqual([]);
  });
  it("макет без направляющих или неизвестный — пусто", () => {
    const p = withGuides();
    expect(slideLayoutGuides(p, { ...p.slides[0], layout: "нет" })).toEqual([]);
    expect(slideLayoutGuides(p, null)).toEqual([]);
  });
});
