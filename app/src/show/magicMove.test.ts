import { describe, expect, it } from "vitest";
import type { Frame } from "../bindings/Frame";
import type { Slide, SlideObject } from "../core/types";
import { matchObjects, matchUnits, morph, unitMorph, unitRecolor, unmatchedAppear, unmatchedVanish, type TextUnitRef } from "./magicMove";

const frame = (x: number, y: number, width = 100, height = 50, rotation = 0): Frame => ({ x, y, width, height, rotation });

function obj(id: string, content: unknown, f: Frame = frame(0, 0), extra: Partial<SlideObject> = {}): SlideObject {
  return { id, frame: f, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false, content, ...extra } as SlideObject;
}
const shape = (color: string) => ({ type: "shape", geometry: { type: "rectangle" }, fill: { type: "color", color } });
const text = (t: string) => ({ type: "text", text: { body: { paragraphs: [{ runs: [{ text: t, style: {} }], style: {}, level: 0 }] } } });
const slide = (...objects: SlideObject[]) => ({ id: "s", objects, builds: [] }) as unknown as Slide;

describe("matchObjects: пары для «Волшебного сдвига»", () => {
  it("один и тот же id на обоих слайдах — пара без смены вида", () => {
    const pairs = matchObjects(slide(obj("a", shape("#f00"), frame(0, 0))), slide(obj("a", shape("#f00"), frame(300, 200))));
    expect(pairs).toEqual([{ from: "a", to: "a", same: true, fromFrame: frame(0, 0), toFrame: frame(300, 200) }]);
  });

  it("копия слайда: разные id, одинаковое содержимое — пара; непохожие остаются без пары", () => {
    const pairs = matchObjects(slide(obj("a", shape("#f00")), obj("b", text("Привет"))), slide(obj("x", text("Пока")), obj("y", shape("#f00"), frame(50, 60))));
    expect(pairs.map((p) => [p.from, p.to, p.same])).toEqual([["a", "y", true]]);
  });

  it("заголовок с новым текстом — пара по заполнителю, вид меняется наплывом", () => {
    const pairs = matchObjects(slide(obj("t1", text("Раз"), frame(0, 0), { placeholder: "title" })), slide(obj("t2", text("Два"), frame(0, 100), { placeholder: "title" })));
    expect(pairs.map((p) => [p.from, p.to, p.same])).toEqual([["t1", "t2", false]]);
  });

  it("другая заливка при том же id — пара с наплывом", () => {
    const pairs = matchObjects(slide(obj("a", shape("#f00"))), slide(obj("a", shape("#00f"))));
    expect(pairs[0].same).toBe(false);
  });

  it("каждый объект — не больше чем в одной паре", () => {
    const pairs = matchObjects(slide(obj("a", shape("#f00")), obj("b", shape("#f00"))), slide(obj("y", shape("#f00"))));
    expect(pairs.map((p) => [p.from, p.to])).toEqual([["a", "y"]]);
  });
});

describe("morph: объект из рамки a в рамку b", () => {
  it("сдвиг центра и масштаб", () => {
    expect(morph(frame(0, 0, 100, 50), frame(200, 100, 200, 100))).toBe("translate(250px, 125px) rotate(0deg) scale(2, 2) rotate(0deg)");
  });

  it("поворот: свой поворот снимается, новый ставится", () => {
    expect(morph(frame(0, 0, 100, 100, 30), frame(0, 0, 100, 100, 90))).toBe("translate(0px, 0px) rotate(90deg) scale(1, 1) rotate(-30deg)");
  });

  it("линия нулевой ширины не делит на ноль", () => {
    expect(morph(frame(0, 0, 0, 10), frame(0, 0, 40, 10))).toBe("translate(20px, 0px) rotate(0deg) scale(1, 1) rotate(0deg)");
  });
});

// Эталон Keynote 14.5 (magicMoveKeynote145, общий с фильмом): старое без пары гаснет за первую треть пути,
// новое проявляется в последнюю треть, оба — по ease-in-out внутри своего окна.
describe("unmatchedAppear и unmatchedVanish: объекты, слова и буквы без пары", () => {
  it("«Несопоставленные объекты гаснут» включено — новое проявляется в последней трети перехода", () => {
    const f = unmatchedAppear(true);
    expect(f.keyframes.map((k) => [k.offset, k.opacity])).toEqual([[undefined, 0], [2 / 3, 0], [undefined, 1]]);
    expect(f.keyframes[1].easing).toBe("cubic-bezier(0.42, 0, 0.58, 1)");
  });

  it("выключено — невидимы весь переход и появляются сразу в конце", () => {
    expect(unmatchedAppear(false)).toEqual({ keyframes: [{ opacity: 0 }, { opacity: 1 }], easing: "steps(1, jump-end)" });
  });

  it("старое без пары гаснет за первую треть перехода; без флажка — пропадает сразу", () => {
    const v = unmatchedVanish(true)!;
    expect(v.keyframes.map((k) => [k.offset, k.opacity])).toEqual([[undefined, 1], [1 / 3, 0], [undefined, 0]]);
    expect(v.keyframes[0].easing).toBe("cubic-bezier(0.42, 0, 0.58, 1)");
    expect(unmatchedVanish(false)).toBeNull();
  });
});

describe("unitRecolor: слово меняет цвет в пути", () => {
  it("цвет перетекает из старого в новый за весь путь", () => {
    expect(unitRecolor("rgb(0, 0, 0)", "rgb(208, 32, 32)")).toEqual([{ fill: "rgb(0, 0, 0)" }, { fill: "rgb(208, 32, 32)" }]);
  });
  it("цвета приложения в Display P3 тоже перетекают", () => {
    expect(unitRecolor("color(display-p3 0 0 0)", "color(display-p3 0.78 0.16 0.15)")).toEqual([{ fill: "color(display-p3 0 0 0)" }, { fill: "color(display-p3 0.78 0.16 0.15)" }]);
  });
  it("тот же цвет, заливка не цветом (градиент) или неизвестна — без смены", () => {
    expect(unitRecolor("rgb(0, 0, 0)", "rgb(0, 0, 0)")).toBeNull();
    expect(unitRecolor("url(#g1)", "rgb(0, 0, 0)")).toBeNull();
    expect(unitRecolor("", "rgb(0, 0, 0)")).toBeNull();
  });
});

describe("«Волшебный сдвиг» по словам и символам", () => {
  it("текстовые объекты не сопоставляются целиком — их ведут слова; фигуры по-прежнему парами", () => {
    const from = slide(obj("a", shape("#f00")), obj("t", text("Раз два")));
    const to = slide(obj("a", shape("#f00"), frame(10, 10)), obj("t", text("Раз два")));
    expect(matchObjects(from, to, "word").map((p) => p.from)).toEqual(["a"]);
    expect(matchObjects(from, to, "character").map((p) => p.from)).toEqual(["a"]);
    expect(matchObjects(from, to).map((p) => p.from)).toEqual(["a", "t"]);
  });

  it("без рамок: общие куски подряд — первыми, остальные одинаковые по порядку; лишние без пары", () => {
    const units = (keys: string[]) => keys.map((key) => ({ key, group: "t" }));
    expect(matchUnits(units(["Раз", "два", "Раз", "три"]), units(["два", "Раз", "четыре", "Раз", "Раз"]))).toEqual([
      [0, 3],
      [1, 0],
      [2, 1],
    ]);
    expect(matchUnits(units(["а"]), units(["А"]))).toEqual([]);
  });

  // Замер Keynote 14.5 (k8, 30.11): слайд 1 «мама мыла раму мама» + «раму» снизу слева;
  // слайд 2 «раму мама мыла мама», большое красное «раму» справа внизу, «чисто».
  const line = (text: string, group: string, x0: number, y: number, step: number) =>
    text.split(" ").map((key, i) => ({ key, group, box: { x: x0 + i * step, y, width: step * 0.8, height: 80 } }));
  it("по словам как Keynote: «мама мыла» едет куском, одинаковые «раму» — к ближайшему", () => {
    const from = [...line("мама мыла раму мама", "a", 200, 200, 185), ...line("раму", "b", 200, 650, 185)];
    const to = [...line("раму мама мыла мама", "c", 320, 480, 185), ...line("раму", "d", 1150, 780, 280), ...line("чисто", "e", 200, 120, 185)];
    // «раму» из строки уезжает в красное справа внизу, а «раму» снизу слева — в начало новой строки.
    expect(matchUnits(from, to)).toEqual([
      [0, 1],
      [1, 2],
      [2, 4],
      [3, 3],
      [4, 0],
    ]);
  });

  it("по буквам как Keynote: «ама» берётся целым куском из «мама», «лама» через пробел не собирается", () => {
    const chars = (text: string, group: string, x0: number, y: number) =>
      [...text].map((key, i) => ({ key, group: `${group} ${text.slice(0, i).split(" ").length}`, box: { x: x0 + i * 30, y, width: 26, height: 80 } })).filter((u) => u.key !== " ");
    const from = chars("раму мама мыла мама", "c", 320, 480);
    const to = chars("лама", "l", 320, 480);
    const pairs = matchUnits(from, to);
    const word = "раму мама мыла мама".replace(/ /g, "");
    // «ама» — 2–4-я буквы первой «мама» (номера 5, 6, 7 без пробелов), «л» — из «мыла».
    expect(pairs).toEqual([
      [5, 1],
      [6, 2],
      [7, 3],
      [10, 0],
    ]);
    expect(pairs.map(([i]) => word[i]).join("")).toBe("амал");
  });

  // Длинный текст: переход не должен подвисать. Буквы — слова из 6 букв; младшие биты генератора повторяются, текст из повторов — худший случай.
  const longText = (count: number, seed: number) => {
    let x = seed;
    return Array.from({ length: count }, (_, i) => {
      x = (x * 1103515245 + 12345) % 2147483648;
      return { key: "амлнрсто"[x % 8], group: `t ${Math.floor(i / 6)}`, box: { x: (i % 80) * 24, y: Math.floor(i / 80) * 40, width: 20, height: 36 } };
    });
  };
  // Работу считаем не временем (на общей машине оно скачет), а обращениями к буквам: таблица кусков —
  // по одному проходу на пару «старая × новая буква», то есть обращений на пару — постоянное число.
  // Если расчёт станет хуже (кусок пересчитывается заново, как у старого перебора), число на пару растёт с длиной текста.
  const readsOf = (from: TextUnitRef[], to: TextUnitRef[]) => {
    const reads = { n: 0 };
    const counted = (units: TextUnitRef[]) =>
      units.map((u) => ({
        get key() { reads.n++; return u.key; },
        get group() { reads.n++; return u.group; },
        get box() { reads.n++; return u.box; },
      }));
    const pairs = matchUnits(counted(from), counted(to));
    return { pairs, reads: reads.n };
  };
  it("450 букв из повторяющихся кусков на каждом слайде (до предела) — работа растёт не быстрее числа пар букв", () => {
    const perPair = (n: number) => readsOf(longText(n, 1), longText(n, 7)).reads / (n * n);
    const { pairs } = readsOf(longText(450, 1), longText(450, 7));
    // Сейчас ~27 обращений на пару при любой длине.
    expect(perPair(450)).toBeLessThan(40);
    expect(perPair(450) / perPair(150)).toBeLessThan(1.5);
    expect(pairs.length).toBeGreaterThan(400);
  });
  it("3000 букв (за пределом) — простой проход по порядку, без поиска кусков", () => {
    const from = longText(3000, 1);
    const to = longText(3000, 7);
    const { pairs, reads } = readsOf(from, to);
    // Один проход по каждой букве; поиск по парам дал бы миллионы обращений.
    expect(reads).toBeLessThan(10 * (from.length + to.length));
    expect(pairs.every(([i, j]) => from[i].key === to[j].key)).toBe(true);
    expect(pairs.length).toBeGreaterThan(2900);
  });

  it("единица встаёт из новой рамки в старую: масштаб по высоте, середины совпадают", () => {
    const m = unitMorph({ x: 0, y: 0, width: 10, height: 10 }, { x: 100, y: 50, width: 20, height: 20 });
    expect(m).toEqual({ a: 0.5, b: 0, c: 0, d: 0.5, e: -50, f: -25 });
  });

  it("в сдвинутой группе объекта путь тот же на слайде, а запись — в её координатах", () => {
    const parent = { a: 1, b: 0, c: 0, d: 1, e: 100, f: 0 };
    const m = unitMorph({ x: 0, y: 0, width: 10, height: 10 }, { x: 100, y: 50, width: 20, height: 20 }, parent);
    // точка (0, 50) группы = (100, 50) слайда — левый верх новой рамки — должна попасть в (0, 0) слайда = (-100, 0) группы
    expect(m.a * 0 + m.c * 50 + m.e).toBeCloseTo(-100);
    expect(m.b * 0 + m.d * 50 + m.f).toBeCloseTo(0);
  });
});
