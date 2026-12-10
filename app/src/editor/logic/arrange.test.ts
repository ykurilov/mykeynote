import { readFileSync } from "node:fs";
import { describe, expect, it } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { allObjects, angleFromPointer, canKeepAspect, canTurn, keynoteAngle, brokenApartCommand, breakApartTarget, canBreakApart, canCombine, combineProblemText, canDistribute, combinedCommand, canLayer, originalSizeFrame, canGroup, canUngroup, displayFrame, enteredGroups, evenAxis, findObject, frameWithSize, pointInGroupSpace, topLevelOf, transformedParent } from "./arrange";

const frame = { x: 10, y: 20, width: 200, height: 100, rotation: 0 };
const obj = (x: number, y: number, extra: Partial<SlideObject> = {}): SlideObject =>
  ({ id: `o${x}${y}`, frame: { x, y, width: 50, height: 50, rotation: 0 }, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false, content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "none" } }, ...extra }) as SlideObject;

describe("frameWithSize", () => {
  it("«Сохранять пропорции» у таблицы серая, как в Keynote (замер 01.12): её размер задают строки и столбцы", () => {
    expect(canKeepAspect([obj(0, 0)])).toBe(true);
    expect(canKeepAspect([obj(0, 0, { content: { type: "table" } as never })])).toBe(false);
    expect(canKeepAspect([obj(0, 0), obj(9, 9, { content: { type: "table" } as never })])).toBe(false);
  });
  it("меняет одну сторону, если пропорции не сохраняются", () => {
    expect(frameWithSize(frame, { width: 400 }, false)).toMatchObject({ width: 400, height: 100 });
  });
  it("при сохранении пропорций вторая сторона следует за первой", () => {
    expect(frameWithSize(frame, { width: 400 }, true)).toMatchObject({ width: 400, height: 200 });
    expect(frameWithSize(frame, { height: 50 }, true)).toMatchObject({ width: 100, height: 50 });
  });
  it("не даёт стороне стать нулевой", () => {
    expect(frameWithSize(frame, { width: 0 }, true).height).toBeGreaterThanOrEqual(1);
  });
  it("положение и поворот не трогает", () => {
    expect(frameWithSize({ ...frame, rotation: 30 }, { width: 100 }, true)).toMatchObject({ x: 10, y: 20, rotation: 30 });
  });
});

describe("выбор для групп и распределения", () => {
  it("сгруппировать можно от двух незакреплённых", () => {
    expect(canGroup([obj(0, 0)])).toBe(false);
    expect(canGroup([obj(0, 0), obj(100, 0)])).toBe(true);
    expect(canGroup([obj(0, 0), obj(100, 0, { locked: true })])).toBe(false);
  });
  it("разгруппировать можно, если среди выбранных есть группа", () => {
    const g = obj(0, 0, { content: { type: "group", objects: [] } });
    expect(canUngroup([obj(5, 5), g])).toBe(true);
    expect(canUngroup([obj(5, 5)])).toBe(false);
  });
  it("распределять можно от трёх", () => {
    expect(canDistribute([obj(0, 0), obj(100, 0)])).toBe(false);
    expect(canDistribute([obj(0, 0), obj(100, 0), obj(200, 0)])).toBe(true);
  });
  it("«равномерно» идёт по более широкой оси", () => {
    expect(evenAxis([obj(0, 0), obj(500, 10), obj(900, 20)])).toBe("horizontal");
    expect(evenAxis([obj(0, 0), obj(10, 500), obj(20, 900)])).toBe("vertical");
  });
});

describe("angleFromPointer", () => {
  const c = { x: 0, y: 0 };
  it("как в Keynote: вправо — 0°, вверх — 90°, влево — 180°, вниз — 270°", () => {
    expect(angleFromPointer(c, { x: 10, y: 0 })).toBe(0);
    expect(angleFromPointer(c, { x: 0, y: -10 })).toBe(90);
    expect(angleFromPointer(c, { x: -10, y: 0 })).toBe(180);
    expect(angleFromPointer(c, { x: 0, y: 10 })).toBe(270);
  });
  it("с Shift — шаг 15°", () => {
    expect(angleFromPointer(c, { x: 10, y: -3 }, true)).toBe(15);
  });
  it("поле угла считает против часовой, холст — по часовой", () => {
    expect(keynoteAngle(0)).toBe(0);
    expect(keynoteAngle(10)).toBe(350);
    expect(keynoteAngle(270)).toBe(90);
  });
  it("заполнители макета не группируются", () => {
    expect(canGroup([obj(0, 0), obj(1, 1)])).toBe(true);
    expect(canGroup([obj(0, 0), obj(1, 1, { placeholder: "title" })])).toBe(false);
  });
});

describe("объекты внутри групп", () => {
  const rect = (id: string): SlideObject => ({ id, frame: { x: 0, y: 0, width: 1, height: 1, rotation: 0 }, content: { type: "shape" } }) as unknown as SlideObject;
  const group = (id: string, members: SlideObject[]): SlideObject => ({ ...rect(id), content: { type: "group", objects: members } }) as unknown as SlideObject;
  const tree = [rect("a"), group("g", [rect("m1"), group("g2", [rect("m2")])])];

  it("allObjects раскрывает вложенные группы", () => {
    expect(allObjects(tree).map((o) => o.id)).toEqual(["a", "g", "m1", "g2", "m2"]);
  });

  it("findObject и topLevelOf находят объект на любой глубине", () => {
    expect(findObject(tree, "m2")?.id).toBe("m2");
    expect(findObject(tree, "zzz")).toBeUndefined();
    expect(topLevelOf(tree, "m2")?.id).toBe("g");
    expect(topLevelOf(tree, "a")?.id).toBe("a");
  });
});

describe("точка и рамка члена в повёрнутой или отражённой группе", () => {
  const member = obj(0, 0, { id: "m", frame: { x: 0, y: 0, width: 100, height: 50, rotation: 10 } });
  const group = (extra: Partial<SlideObject>): SlideObject =>
    obj(0, 0, { id: "g", frame: { x: 0, y: 0, width: 400, height: 200, rotation: 0 }, content: { type: "group", objects: [member] } as SlideObject["content"], ...extra });

  it("у обычной группы точка и рамка не меняются", () => {
    expect(pointInGroupSpace({ x: 30, y: 40 }, group({}))).toEqual({ x: 30, y: 40 });
    expect(displayFrame(member.frame, group({}))).toEqual(member.frame);
  });
  it("поворот группы на 90° возвращает точку назад вокруг центра группы", () => {
    const p = pointInGroupSpace({ x: 300, y: 100 }, group({ frame: { x: 0, y: 0, width: 400, height: 200, rotation: 90 } }));
    expect(p.x).toBeCloseTo(200, 6);
    expect(p.y).toBeCloseTo(0, 6);
  });
  it("отражение по горизонтали зеркалит точку относительно центра группы", () => {
    expect(pointInGroupSpace({ x: 350, y: 20 }, group({ flipHorizontal: true }))).toEqual({ x: 50, y: 20 });
    expect(pointInGroupSpace({ x: 350, y: 20 }, group({ flipVertical: true }))).toEqual({ x: 350, y: 180 });
  });
  it("рамка члена в отражённой группе — там, где её рисует рендер", () => {
    const f = displayFrame(member.frame, group({ flipHorizontal: true }));
    expect(f.x).toBeCloseTo(300, 6);
    expect(f.y).toBeCloseTo(0, 6);
    expect(f.rotation).toBeCloseTo(350, 6);
  });
  it("рамка члена в повёрнутой группе повёрнута вокруг центра группы", () => {
    const f = displayFrame(member.frame, group({ frame: { x: 0, y: 0, width: 400, height: 200, rotation: 180 } }));
    expect(f.x).toBeCloseTo(300, 6);
    expect(f.y).toBeCloseTo(150, 6);
    expect(f.rotation).toBeCloseTo(190, 6);
  });
  it("щелчок по члену в повёрнутой и отражённой группе попадает в него", () => {
    const g = group({ frame: { x: 0, y: 0, width: 400, height: 200, rotation: 180 }, flipHorizontal: true });
    // поворот на 180° и отражение по горизонтали вместе дают отражение по вертикали: член внизу слева
    const click = { x: 50, y: 175 };
    const inner = pointInGroupSpace(click, g);
    expect(inner.x).toBeGreaterThan(-1);
    expect(inner.x).toBeLessThan(101);
    expect(inner.y).toBeGreaterThan(-1);
    expect(inner.y).toBeLessThan(51);
  });
  it("transformedParent находит повёрнутую группу, в которой лежит объект", () => {
    const g = group({ flipVertical: true });
    expect(transformedParent([g], "m")?.id).toBe("g");
    expect(transformedParent([group({})], "m")).toBeUndefined();
    expect(transformedParent([g], "g")).toBeUndefined();
  });
});

// Keynote, пока выбран объект внутри группы, обводит всю группу тонким серым контуром.
describe("enteredGroups", () => {
  const a = obj(1, 1);
  const b = obj(2, 2);
  const loose = obj(3, 3);
  const g = obj(0, 0, { id: "g", content: { type: "group", objects: [a, b] } } as Partial<SlideObject>);
  const objects = [g, loose];

  it("группа, внутри которой выбран объект", () => {
    expect(enteredGroups(objects, [a.id]).map((o) => o.id)).toEqual(["g"]);
    expect(enteredGroups(objects, [a.id, b.id]).map((o) => o.id)).toEqual(["g"]);
  });
  it("выбрана сама группа или объект вне групп — контура нет", () => {
    expect(enteredGroups(objects, ["g"])).toEqual([]);
    expect(enteredGroups(objects, [loose.id])).toEqual([]);
    expect(enteredGroups(objects, [])).toEqual([]);
  });
});

describe("originalSizeFrame", () => {
  it("ставит размер картинки в её пикселях, угол рамки на месте", () => {
    expect(originalSizeFrame(frame, undefined, [640, 480])).toEqual({ ...frame, width: 640, height: 480 });
  });
  it("с маской оставляет видимую долю картинки", () => {
    expect(originalSizeFrame(frame, { left: 0.25, right: 0.25, top: 0, bottom: 0.5 }, [800, 600])).toMatchObject({ width: 400, height: 300 });
  });
  it("без размера файла (SVG) — нечего ставить", () => {
    expect(originalSizeFrame(frame, undefined, undefined)).toBeNull();
  });
});

describe("canLayer", () => {
  it("один объект на слайде — все четыре кнопки серые", () => {
    for (const a of ["front", "back", "forward", "backward"] as const) expect(canLayer(["a"], ["a"], a)).toBe(false);
  });
  it("нижний объект: назад нельзя, вперёд можно", () => {
    expect(canLayer(["a", "b"], ["a"], "back")).toBe(false);
    expect(canLayer(["a", "b"], ["a"], "backward")).toBe(false);
    expect(canLayer(["a", "b"], ["a"], "front")).toBe(true);
    expect(canLayer(["a", "b"], ["a"], "forward")).toBe(true);
  });
});

describe("логические операции над фигурами", () => {
  const line = obj(0, 0, { content: { type: "shape", geometry: { type: "line", arrowStart: false, arrowEnd: false }, fill: { type: "none" } } } as Partial<SlideObject>);
  const openPath = obj(0, 0, { content: { type: "shape", geometry: { type: "path", d: "M0 0 L1 1" }, fill: { type: "none" } } } as Partial<SlideObject>);
  const closedPath = obj(5, 5, { content: { type: "shape", geometry: { type: "path", d: "M0 0 L1 0 L1 1 Z" }, fill: { type: "none" } } } as Partial<SlideObject>);
  const text = obj(9, 9, { content: { type: "text", text: { paragraphs: [] }, fill: { type: "none" } } } as unknown as Partial<SlideObject>);

  it("как в Keynote: две и больше незакреплённых замкнутых фигуры", () => {
    expect(canCombine([obj(0, 0)])).toBe(false);
    expect(canCombine([obj(0, 0), obj(100, 0)])).toBe(true);
    expect(canCombine([obj(0, 0), closedPath])).toBe(true);
    expect(canCombine([obj(0, 0), obj(100, 0, { locked: true })])).toBe(false);
    expect(canCombine([obj(0, 0), line])).toBe(false);
    expect(canCombine([obj(0, 0), openPath])).toBe(false);
    expect(canCombine([obj(0, 0), text])).toBe(false);
  });

  it("фигуру с текстом внутри, как в Keynote, объединить нельзя; пустой текст не мешает", () => {
    const withText = (t: string) => obj(7, 7, { content: { type: "shape", geometry: { type: "rectangle" }, fill: { type: "none" }, text: { body: { paragraphs: [{ runs: [{ text: t, style: {} }], style: {}, level: 0 }] } } } } as unknown as Partial<SlideObject>);
    expect(canCombine([obj(0, 0), withText("Нижняя")])).toBe(false);
    expect(canCombine([obj(0, 0), withText("")])).toBe(true);
  });

  it("нижняя фигура получает контур и рамку, остальные удаляются одним шагом", () => {
    const bottom = obj(0, 0, { flipHorizontal: true, frame: { x: 0, y: 0, width: 50, height: 50, rotation: 30 } });
    const top = obj(20, 20);
    const result = { frame: { x: -5, y: -5, width: 80, height: 75, rotation: 0 }, d: "M0 0 L1 0 L1 1 Z" };
    const cmd = combinedCommand("s1", [bottom, top], result, "Объединить фигуры");
    expect(cmd).toEqual({
      type: "batch",
      label: "Объединить фигуры",
      commands: [
        { type: "updateObjects", slide: "s1", objects: [{ ...bottom, flipHorizontal: false, flipVertical: false, frame: result.frame, content: { type: "shape", geometry: { type: "path", d: result.d }, fill: { type: "none" } } }] },
        { type: "deleteObjects", slide: "s1", objects: [top.id] },
      ],
    });
  });
});

// Keynote 14 (замер 30.11): «Разъединить» — у одной фигуры из нескольких частей;
// части — отдельные фигуры со стилем исходной, слоем на её месте, выбраны все.
describe("«Разъединить»", () => {
  const path = (d: string, extra: Partial<SlideObject> = {}) => obj(0, 0, { content: { type: "shape", geometry: { type: "path", d }, fill: { type: "none" } }, ...extra } as Partial<SlideObject>);
  const twoParts = "M0 0 L0.4 0 L0.4 1 Z M0.6 0 L1 0 L1 1 Z";

  it("включено у одной незакреплённой фигуры-контура из двух и больше частей", () => {
    expect(canBreakApart([path(twoParts)])).toBe(true);
    expect(canBreakApart([path("M0 0 L1 0 L1 1 Z")])).toBe(false);
    expect(canBreakApart([obj(0, 0)])).toBe(false);
    expect(canBreakApart([path(twoParts, { locked: true })])).toBe(false);
    expect(canBreakApart([path(twoParts), path(twoParts)])).toBe(false);
    expect(canBreakApart([path("M0 0 L0.4 0 M0.6 0 L1 1")])).toBe(false);
  });

  it("части считаются так же, как в ядре: общие случаи с кривыми (render/tests/fixtures)", () => {
    const shared = JSON.parse(readFileSync(new URL("../../../../crates/render/tests/fixtures/break_apart_parts.json", import.meta.url), "utf8")) as { cases: { name: string; d: string; parts: number }[] };
    for (const c of shared.cases) expect(canBreakApart([path(c.d)]), c.name).toBe(c.parts >= 2);
  });

  it("1000 контуров: меню не считает их и не тормозит — пункт включён, предел у ядра", () => {
    const nested = Array.from({ length: 1000 }, (_, i) => { const a = i / 2001, b = 1 - a; return `M${a} ${a} L${b} ${a} L${b} ${b} L${a} ${b} Z`; }).join(" ");
    const start = performance.now();
    expect(canBreakApart([path(nested)])).toBe(true);
    expect(performance.now() - start).toBeLessThan(50);
  });

  it("больше 10 000 точек: меню не считает части — пункт включён, отказ даёт ядро (MAX_OUTLINE_POINTS)", () => {
    // Кольцо — одна часть. До предела меню считает части и выключает пункт,
    // за пределом (12 000 точек у внешнего контура) не считает — пункт включён.
    const ring = (points: number) => {
      const edge = Array.from({ length: points }, (_, i) => `L${(i + 1) / points} 0`).join(" ");
      return `M0 0 ${edge} L1 1 L0 1 Z M0.3 0.3 L0.3 0.7 L0.7 0.7 L0.7 0.3 Z`;
    };
    expect(canBreakApart([path(ring(9_000))])).toBe(false);
    expect(canBreakApart([path(ring(12_000))])).toBe(true);
  });

  // Keynote 14 (k22, 01.12): у кольца — одна часть с дырой — «Разъединить» выключено.
  it("кольцо — одна часть: выключено; кольцо и отдельный квадрат — включено", () => {
    const ring = "M0 0 L1 0 L1 1 L0 1 Z M0.3 0.3 L0.3 0.7 L0.7 0.7 L0.7 0.3 Z";
    const ringCurved = "M0.5 0 C0.78 0 1 0.22 1 0.5 C1 0.78 0.78 1 0.5 1 C0.22 1 0 0.78 0 0.5 C0 0.22 0.22 0 0.5 0 Z M0.5 0.25 C0.36 0.25 0.25 0.36 0.25 0.5 C0.25 0.64 0.36 0.75 0.5 0.75 C0.64 0.75 0.75 0.64 0.75 0.5 C0.75 0.36 0.64 0.25 0.5 0.25 Z";
    expect(canBreakApart([path(ring)])).toBe(false);
    expect(canBreakApart([path(ringCurved)])).toBe(false);
    // Остров в дыре кольца — отдельная часть.
    expect(canBreakApart([path(`${ring} M0.4 0.4 L0.6 0.4 L0.6 0.6 Z`)])).toBe(true);
    expect(canBreakApart([path("M0 0 L0.4 0 L0.4 0.4 L0 0.4 Z M0.1 0.1 L0.1 0.3 L0.3 0.3 Z M0.6 0.6 L1 0.6 L1 1 Z")])).toBe(true);
  });

  it("цель — единственный выбранный объект слайда; два выбранных или чужой id — нет цели", () => {
    const a = path(twoParts, { id: "a" });
    const b = path(twoParts, { id: "b" });
    expect(breakApartTarget([a, b], ["b"])).toEqual({ object: b, index: 1 });
    expect(breakApartTarget([a, b], ["a", "b"])).toBeNull();
    expect(breakApartTarget([a, b], ["x"])).toBeNull();
    expect(breakApartTarget([a, b], [])).toBeNull();
    expect(breakApartTarget([obj(0, 0, { id: "c" })], ["c"])).toBeNull();
  });

  it("первая часть остаётся в исходной фигуре, остальные встают слоем прямо над ней — одним шагом", () => {
    const shape = path(twoParts, { id: "o2", flipVertical: true, opacity: 0.5 });
    const parts = [
      { frame: { x: 0, y: 0, width: 40, height: 100, rotation: 0 }, d: "M0 0 L1 0 L1 1 Z" },
      { frame: { x: 60, y: 0, width: 40, height: 100, rotation: 0 }, d: "M0 0 L1 0 L0 1 Z" },
    ];
    const piece = (p: (typeof parts)[number]) => ({ type: "shape", geometry: { type: "path", d: p.d }, fill: { type: "none" } });
    expect(brokenApartCommand("s1", shape, 3, parts, ["n1"])).toEqual({
      type: "batch",
      label: "разъединение",
      commands: [
        { type: "updateObjects", slide: "s1", objects: [{ ...shape, flipHorizontal: false, flipVertical: false, frame: parts[0].frame, content: piece(parts[0]) }] },
        { type: "insertObjects", slide: "s1", index: 4, objects: [{ ...shape, id: "n1", flipHorizontal: false, flipVertical: false, frame: parts[1].frame, content: piece(parts[1]) }] },
      ],
    });
  });
});

describe("brokenApartCommand: что достаётся частям", () => {
  it("заголовок и подпись исходной фигуры части не получают, как у Keynote 14 (k16); имя — только у первой", () => {
    const shape = { ...obj(0, 0, { id: "o9", name: "Логотип" }), title: { text: { paragraphs: [] }, position: "top" }, caption: { paragraphs: [] } } as unknown as SlideObject;
    const parts = [
      { frame: { x: 0, y: 0, width: 40, height: 100, rotation: 0 }, d: "M0 0 L1 0 L1 1 Z" },
      { frame: { x: 60, y: 0, width: 40, height: 100, rotation: 0 }, d: "M0 0 L1 0 L0 1 Z" },
    ];
    const cmd = brokenApartCommand("s1", shape, 0, parts, ["n1"]);
    if (cmd.type !== "batch") throw new Error("batch");
    const [upd, ins] = cmd.commands as unknown as { objects: SlideObject[] }[];
    const all = [...upd.objects, ...ins.objects];
    expect(all.every((o) => o.title === undefined && o.caption === undefined)).toBe(true);
    expect(all.map((o) => o.name ?? null)).toEqual(["Логотип", null]);
  });
});

describe("combineProblemText", () => {
  it("объясняет коротко каждую причину", () => {
    expect(combineProblemText("empty", "intersect")).toMatch(/не пересекаются/);
    expect(combineProblemText("empty", "subtract")).toMatch(/ничего не осталось/);
    expect(combineProblemText("inGroup", "unite")).toMatch(/вне групп/);
    expect(combineProblemText("failed", "exclude")).toMatch(/Не удалось/);
    expect(combineProblemText("tooManyParts", "unite")).toMatch(/10 000/);
  });
});

describe("поворот и «Зеркально», как в Keynote", () => {
  const o = (type: string, locked = false) => ({ id: type, locked, content: { type } }) as unknown as SlideObject;
  it("таблицу и аудио Keynote не поворачивает и не отражает; таблица в выборе — всё серое", () => {
    expect(canTurn([o("shape")])).toBe(true);
    expect(canTurn([o("table")])).toBe(false);
    expect(canTurn([o("shape"), o("table")])).toBe(false);
    expect(canTurn([o("audio")])).toBe(false);
    expect(canTurn([o("audio"), o("image")])).toBe(true);
    expect(canTurn([o("shape", true)])).toBe(false);
    expect(canTurn([])).toBe(false);
  });
});
