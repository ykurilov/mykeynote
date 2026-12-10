import { describe, expect, it } from "vitest";
import type { ParagraphBorder } from "../../bindings/ParagraphBorder";
import { joinsBorder, paragraphDecoration, type ParagraphPlace } from "./paragraphBorder";

const border = (over: Partial<ParagraphBorder> = {}): ParagraphBorder => ({
  stroke: { color: "#000000ff", width: 1, dash: "solid" },
  top: true,
  bottom: false,
  left: false,
  right: false,
  offset: 6,
  rounded: false,
  ...over,
});

const place = (over: Partial<ParagraphPlace> = {}): ParagraphPlace => ({
  spaceTop: 0,
  spaceBottom: 0,
  indentLeft: 0,
  indentRight: 0,
  paddingLeft: 0,
  insetLeft: 20,
  insetRight: 20,
  ...over,
});

const layers = (s: Record<string, string>) => {
  const sizes = s["background-size"].split(/, (?![^(]*\))/);
  const places = s["background-position"].split(/, (?![^(]*\))/);
  return sizes.map((size, i) => ({ size, place: places[i] }));
};

describe("границы и фон абзаца в поле ввода", () => {
  it("линия над абзацем: место «Сдвиг» + толщина и полоса после отступа перед абзацем", () => {
    const s = paragraphDecoration(border(), null, null, null, 2, place({ spaceTop: 10, spaceBottom: 4 }));
    expect(s["padding-top"]).toBe("24px");
    expect(s["padding-bottom"]).toBe("4px");
    expect(layers(s)).toEqual([{ size: "calc(100% - 0px) 2px", place: "left 0px top 10px" }]);
  });

  it("линия под абзацем — место снизу и полоса над отступом после абзаца", () => {
    const s = paragraphDecoration(border({ top: false, bottom: true }), null, null, null, 1, place({ spaceBottom: 5 }));
    expect(s["padding-bottom"]).toBe("12px");
    expect(layers(s)).toEqual([{ size: "calc(100% - 0px) 1px", place: "left 0px bottom 5px" }]);
  });

  it("линии и фон — на всю колонку, отступы абзаца сдвигают только текст (как в ядре)", () => {
    const s = paragraphDecoration(border(), null, null, null, 1, place({ indentLeft: 30, indentRight: 12, paddingLeft: 8 }));
    expect(s["margin-left"]).toBe("0px");
    expect(s["margin-right"]).toBe("0px");
    expect(s["padding-left"]).toBe("38px");
    expect(s["padding-right"]).toBe("12px");
  });

  it("рамка из абзацев: у следующего нет места сверху, под рамкой места нет (замер B6)", () => {
    const box = border({ bottom: true, left: true, right: true });
    expect(joinsBorder(box, box)).toBe(true);
    expect(joinsBorder(border(), border())).toBe(false);
    const s = paragraphDecoration(box, null, box, box, 1, place());
    expect(s["padding-top"]).toBe("0px");
    expect(s["padding-bottom"]).toBe("0px");
  });

  it("боковые линии — на «Сдвиг» за колонкой, абзац растянут до них, верх и низ тянутся к ним", () => {
    const box = border({ bottom: true, left: true, right: true });
    const s = paragraphDecoration(box, null, null, null, 1, place());
    // Абзац шире колонки на сдвиг + толщину с каждой стороны; текст на месте.
    expect(s["margin-left"]).toBe("-7px");
    expect(s["margin-right"]).toBe("-7px");
    expect(s["padding-left"]).toBe("7px");
    // Низ рамки ниже строк: абзац продлён вниз, место под ним не занято.
    expect(s["margin-bottom"]).toBe("-7px");
    expect(s["padding-bottom"]).toBe("7px");
    expect(layers(s)).toEqual([
      { size: "calc(100% - 1px) 1px", place: "left 0.5px top 0px" },
      { size: "calc(100% - 1px) 1px", place: "left 0.5px bottom 0px" },
      { size: "1px calc(100% - 0.5px - 0.5px)", place: "left 0px top 0.5px" },
      { size: "1px calc(100% - 0.5px - 0.5px)", place: "right 0px top 0.5px" },
    ]);
  });

  it("боковые линии за рамкой объекта не видны, верхняя обрезана рамкой (замер B6, вставка 4)", () => {
    const box = border({ bottom: true, left: true, right: true });
    const s = paragraphDecoration(box, null, null, box, 1, place({ insetLeft: 4, insetRight: 4 }));
    expect(s["margin-left"]).toBe("-4px");
    expect(layers(s)).toEqual([{ size: "calc(100% - 0px) 1px", place: "left 0px top 0px" }]);
  });

  it("середина рамки — только боковые линии на всю высоту абзаца", () => {
    const box = border({ bottom: true, left: true, right: true });
    const s = paragraphDecoration(box, null, box, box, 1, place({ spaceTop: 3 }));
    expect(layers(s)).toEqual([
      { size: "1px calc(100% - 0px)", place: "left 0px top 0px" },
      { size: "1px calc(100% - 0px)", place: "right 0px top 0px" },
    ]);
  });

  it("фон — по строкам абзаца, без отступов до и после", () => {
    const s = paragraphDecoration(null, "#3c88e6ff", null, null, 1, place({ spaceTop: 10, spaceBottom: 4 }));
    expect(s["background-image"]).toContain("display-p3");
    expect(layers(s)).toEqual([{ size: "calc(100% - 0px) calc(100% - 14px)", place: "left 0px top 10px" }]);
  });

  it("фон с линией слева — шире на «Сдвиг», но не за рамку объекта", () => {
    const s = paragraphDecoration(border({ top: false, left: true }), "#3c88e6ff", null, null, 1, place({ insetLeft: 4 }));
    expect(s["margin-left"]).toBe("-4px");
    expect(layers(s)).toEqual([{ size: "calc(100% - 0px) calc(100% - 0px)", place: "left 0px top 0px" }]);
  });

  it("без линий и фона — ничего", () => {
    expect(paragraphDecoration(border({ top: false }), null, null, null, 1, place())).toEqual({});
  });
});
