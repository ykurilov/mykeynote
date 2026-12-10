import { describe, expect, it } from "vitest";

import type { Build } from "../bindings/Build";
import type { BuildEffect } from "../bindings/BuildEffect";
import { buildSchedule, chartDeliveries, chartSteps, dimmedAfter, hiddenAfter, keyboardPace, previewSchedule, restingStep, targetKey } from "./schedule";
import { build, chartObject, galleryObject, shapeObject, shapeTextObject, slide, tableObject, textObject } from "./testSlides";

/** Текстовый эффект Keynote с настройками по умолчанию. */
const textFx = (type: "keyboard" | "shimmer" | "sparkle"): BuildEffect =>
  type === "sparkle" ? { type, direction: "right" } : type === "keyboard" ? { type, order: "forward", cursor: true } : { type };

describe("buildSchedule", () => {
  it("галерея листается щелчками: кадр за кадром, смена «Появление», как в Keynote 14.5", () => {
    const s = buildSchedule(slide("s", { objects: [galleryObject("g", 3)], builds: [] }));
    expect(s.steps).toHaveLength(2);
    expect(s.steps.map((st) => st.animations.map((a) => [targetKey(a.target), a.phase, a.effect.type, a.durationMs]))).toEqual([
      [["g$i1", "in", "appear", 0], ["g$i0", "out", "appear", 0]],
      [["g$i2", "in", "appear", 0], ["g$i1", "out", "appear", 0]],
    ]);
    expect(s.steps.every((st) => !st.auto)).toBe(true);
    expect(s.initiallyHidden.map(targetKey).sort()).toEqual(["g$i1", "g$i2"]);
    expect([...hiddenAfter(s, 2)].sort()).toEqual(["g$i0", "g$i1"]);
  });

  it("галерея из одного кадра щелчков не добавляет; листание идёт после сборок слайда", () => {
    expect(buildSchedule(slide("s", { objects: [galleryObject("g", 1)] })).steps).toEqual([]);
    const s = buildSchedule(slide("s", { objects: [galleryObject("g", 2), shapeObject("a")], builds: [build("a")] }));
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["a"], ["g$i1", "g$i0"]]);
  });

  it("без builds — ни одного щелчка, всё видно", () => {
    const s = buildSchedule(slide("s", { objects: [shapeObject("a")] }));
    expect(s.steps).toEqual([]);
    expect(s.initiallyHidden).toEqual([]);
  });

  it("каждый build по щелчку — свой шаг; объекты с появлением скрыты до него", () => {
    const s = buildSchedule(slide("s", { objects: [shapeObject("a"), shapeObject("b")], builds: [build("a"), build("b")] }));
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["a"], ["b"]]);
    expect(s.steps.every((st) => !st.auto)).toBe(true);
    expect(s.initiallyHidden.map(targetKey).sort()).toEqual(["a", "b"]);
  });

  it("«вместе с предыдущим» стартует одновременно, «после предыдущего» — после конца с задержкой", () => {
    const s = buildSchedule(
      slide("s", {
        objects: [shapeObject("a"), shapeObject("b"), shapeObject("c")],
        builds: [
          build("a", { durationMs: 400 }),
          build("b", { trigger: { type: "withPrevious" }, durationMs: 1000 }),
          build("c", { trigger: { type: "afterPrevious", delayMs: 200 }, durationMs: 300 }),
        ],
      }),
    );
    expect(s.steps).toHaveLength(1);
    expect(s.steps[0].animations.map((a) => a.startMs)).toEqual([0, 0, 1200]);
    expect(s.steps[0].durationMs).toBe(1500);
  });

  it("builds без щелчка в начале идут сами после входа на слайд", () => {
    const s = buildSchedule(
      slide("s", {
        objects: [shapeObject("a"), shapeObject("b")],
        builds: [build("a", { trigger: { type: "afterPrevious", delayMs: 0 } }), build("b")],
      }),
    );
    expect(s.steps.map((st) => st.auto)).toEqual([true, false]);
    expect(restingStep(s)).toBe(1);
  });

  it("по абзацам: каждый непустой абзац — отдельный щелчок", () => {
    const s = buildSchedule(
      slide("s", { objects: [textObject("t", ["Раз", "", "Два", "Три"])], builds: [build("t", { delivery: "byParagraph" })] }),
    );
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["t#0"], ["t#2"], ["t#3"]]);
    expect(s.initiallyHidden.map(targetKey)).toEqual(["t#0", "t#2", "t#3"]);
  });

  it("фигура с текстом по пунктам: абзац — щелчок, как у надписи", () => {
    const s = buildSchedule(
      slide("s", { objects: [shapeTextObject("f", ["Раз", "Два"])], builds: [build("f", { effect: textFx("sparkle"), delivery: "byParagraph" })] }),
    );
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["f#0"], ["f#1"]]);
    expect(s.steps[0].animations[0].text?.unit).toBe("character");
  });

  it("по пункту с группами: подпункты появляются вместе со своим пунктом", () => {
    const t = textObject("t", ["А", "а1", "а2", "Б", "б1"], [0, 1, 2, 0, 1]);
    const s = buildSchedule(slide("s", { objects: [t], builds: [build("t", { delivery: "byParagraphGroup" })] }));
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["t#0", "t#1", "t#2"], ["t#3", "t#4"]]);
    expect(s.steps[0].animations.every((a) => a.startMs === 0)).toBe(true);
  });

  it("по выделенному пункту: каждый пункт — свой щелчок, прежний гаснет, пока появляется новый", () => {
    const s = buildSchedule(
      slide("s", { objects: [textObject("t", ["Раз", "Два", "Три"])], builds: [build("t", { delivery: "byHighlightedParagraph", durationMs: 700 })] }),
    );
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["t#0"], ["t#1"], ["t#2"]]);
    expect(s.steps.map((st) => (st.dims ?? []).map((d) => targetKey(d.target)))).toEqual([[], ["t#0"], ["t#1"]]);
    expect(s.steps[1].dims?.[0]).toMatchObject({ startMs: 0, durationMs: 700 });
    expect([...dimmedAfter(s, 0)]).toEqual([]);
    expect([...dimmedAfter(s, 2)]).toEqual(["t#0"]);
    expect([...dimmedAfter(s, 3)].sort()).toEqual(["t#0", "t#1"]);
  });

  it("обычное «по пункту» ничего не приглушает", () => {
    const s = buildSchedule(slide("s", { objects: [textObject("t", ["Раз", "Два"])], builds: [build("t", { delivery: "byParagraph" })] }));
    expect(s.steps.every((st) => (st.dims ?? []).length === 0)).toBe(true);
    expect(dimmedAfter(s, 2).size).toBe(0);
  });

  it("с N по M: анимируются только пункты диапазона, остальные видны сразу", () => {
    const s = buildSchedule(
      slide("s", { objects: [textObject("t", ["1", "2", "3", "4"])], builds: [build("t", { delivery: "byParagraph", range: { first: 2, last: 3 } })] }),
    );
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["t#1"], ["t#2"]]);
    expect(s.initiallyHidden.map(targetKey)).toEqual(["t#1", "t#2"]);
  });

  it("«Жалюзи» на тексте идут объектом даже с сохранённой подачей по буквам: выбора у Keynote нет (видео K80)", () => {
    const s = buildSchedule(
      slide("s", {
        objects: [textObject("t", ["Раз два"])],
        builds: [build("t", { effect: { type: "blinds", direction: "left" }, textAnimation: { unit: "character" } })],
      }),
    );
    expect(s.steps[0].animations[0].text).toBeUndefined();
  });

  it("по словам с паузой: каждое слово — вся длительность, следующее через паузу", () => {
    const s = buildSchedule(
      slide("s", {
        objects: [textObject("t", ["Раз два  три"]), shapeObject("b")],
        builds: [
          build("t", { durationMs: 400, textAnimation: { unit: "word", delayMs: 100 } }),
          build("b", { trigger: { type: "afterPrevious", delayMs: 0 }, durationMs: 300 }),
        ],
      }),
    );
    const [words, next] = s.steps[0].animations;
    expect(words.text).toEqual({ unit: "word", staggerMs: 100, unitMs: 400 });
    expect(words.durationMs).toBe(600);
    expect(next.startMs).toBe(600);
  });

  it("по буквам без паузы: буквы абзаца укладываются в длительность", () => {
    const s = buildSchedule(
      slide("s", {
        objects: [textObject("t", ["аб в", "где"])],
        builds: [build("t", { delivery: "byParagraph", durationMs: 1000, textAnimation: { unit: "character" } })],
      }),
    );
    expect(s.steps[0].animations[0].text).toEqual({ unit: "character", staggerMs: 250, unitMs: 500 });
    expect(s.steps[0].durationMs).toBe(1000);
    expect(s.steps[1].animations[0].text).toEqual({ unit: "character", staggerMs: 250, unitMs: 500 });
  });

  it("текстовые эффекты Keynote идут по буквам без «Анимации текста»", () => {
    for (const type of ["keyboard", "shimmer", "sparkle"] as const) {
      const s = buildSchedule(slide("s", { objects: [textObject("t", ["аб в"])], builds: [build("t", { effect: textFx(type), durationMs: 900 })] }));
      expect(s.steps[0].animations[0].text?.unit, type).toBe("character");
    }
    const shape = buildSchedule(slide("s", { objects: [shapeTextObject("f", ["аб в"])], builds: [build("f", { effect: textFx("sparkle"), durationMs: 900 })] }));
    expect(shape.steps[0].animations[0].text?.unit, "фигура с текстом").toBe("character");
    const plain = buildSchedule(slide("s", { objects: [textObject("t", ["аб в"])], builds: [build("t", { durationMs: 900 })] }));
    expect(plain.steps[0].animations[0].text).toBeUndefined();
  });

  it("«Прилет» на тексте летит по буквам: буква ~четверть длительности, все сели к ~80 % (замер Keynote, 15 букв за 4 с)", () => {
    const plan = buildSchedule(slide("s", { objects: [textObject("t", ["абвгдежзийклмно"])], builds: [build("t", { effect: { type: "flyIn", direction: "right" }, durationMs: 4000 })] })).steps[0].animations[0].text;
    expect(plan).toEqual({ unit: "character", unitMs: 1000, staggerMs: 157 });
    const big = buildSchedule(slide("s", { objects: [textObject("t", ["аб"])], builds: [build("t", { effect: { type: "scaleBig" }, durationMs: 900 })] }));
    expect(big.steps[0].animations[0].text).toBeUndefined();
  });

  it("«По кругу» на тексте — все буквы разом, каждая всю длительность (у Keynote «Процесс: Все сразу»)", () => {
    const plan = buildSchedule(slide("s", { objects: [textObject("t", ["абвгд"])], builds: [build("t", { effect: { type: "orbital" }, durationMs: 8000 })] })).steps[0].animations[0].text;
    expect(plan).toEqual({ unit: "character", unitMs: 8000, staggerMs: 0 });
  });

  it("«Клавиатура» печатает по темпу Keynote (K71), «Сверкание» узкой волной открывает текст за первые 55%", () => {
    const plan = (type: "keyboard" | "sparkle") =>
      buildSchedule(slide("s", { objects: [textObject("t", ["абвгд"])], builds: [build("t", { effect: textFx(type), durationMs: 2000 })] })).steps[0].animations[0].text;
    // 2 с: печать с 0,1 до 1,2 с (60 % длительности) — 4 шага по 275 мс.
    expect(plan("keyboard")).toEqual({ unit: "character", unitMs: 900, staggerMs: 275 });
    expect(plan("sparkle")).toEqual({ unit: "character", unitMs: 240, staggerMs: 215 });
  });

  it("«Клавиатура» на показе Keynote (K71, обычная скорость): первая буква к ~0,15 с, печать кончается за ~1,25 с до конца, но не раньше 60 % длительности; курсор гаснет за ~0,55 с до конца", () => {
    expect(keyboardPace(3000)).toEqual({ leadMs: 150, typingEndMs: 1800, cursorEndMs: 2450 });
    expect(keyboardPace(6000)).toEqual({ leadMs: 150, typingEndMs: 4750, cursorEndMs: 5450 });
    expect(keyboardPace(1000)).toEqual({ leadMs: 50, typingEndMs: 600, cursorEndMs: 800 });
  });

  it("таблица по строкам: строка — щелчок, её ячейки вместе; объединённая — со своей строкой", () => {
    const t = tableObject("t", 3, 3, { "1,0": [2, 1] });
    const s = buildSchedule(slide("s", { objects: [t], builds: [build("t", { delivery: "byRow" })] }));
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([
      ["t@0,0", "t@0,1", "t@0,2"],
      ["t@1,0", "t@1,2"],
      ["t@2,0", "t@2,1", "t@2,2"],
    ]);
    expect(s.initiallyHidden).toHaveLength(8);
  });

  it("таблица по столбцам и по ячейкам с N по M", () => {
    const t = tableObject("t", 2, 2);
    const cols = buildSchedule(slide("s", { objects: [t], builds: [build("t", { delivery: "byColumn" })] }));
    expect(cols.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["t@0,0", "t@1,0"], ["t@0,1", "t@1,1"]]);
    const cells = buildSchedule(slide("s", { objects: [t], builds: [build("t", { delivery: "byCell", range: { first: 2, last: 3 } })] }));
    expect(cells.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["t@0,1"], ["t@1,0"]]);
  });

  it("диаграмма по сериям и по наборам: фон — по щелчку сборки, дальше щелчок на часть; линия серии — с её первым элементом", () => {
    const c = chartObject("c", "column", [[1, 2, 3], [4, null, 6]]);
    const keys = (delivery: Build["delivery"], over: Partial<Build> = {}) =>
      buildSchedule(slide("s", { objects: [c], builds: [build("c", { delivery, ...over })] })).steps.map((st) => st.animations.map((a) => targetKey(a.target)));
    expect(keys("bySeries")).toEqual([["c$bg"], ["c$s0c0", "c$s0-", "c$s0c1", "c$s0c2"], ["c$s1c0", "c$s1-", "c$s1c2"]]);
    expect(keys("byCategory")).toEqual([["c$bg"], ["c$s0c0", "c$s0-", "c$s1c0", "c$s1-"], ["c$s0c1"], ["c$s0c2", "c$s1c2"]]);
    expect(keys("backgroundFirst")).toEqual([["c$bg"], ["c$s0c0", "c$s0-", "c$s0c1", "c$s0c2", "c$s1c0", "c$s1-", "c$s1c2"]]);
    expect(keys("bySeriesElement")).toHaveLength(1 + 5);
    expect(keys("byCategoryElement")[2]).toEqual(["c$s1c0", "c$s1-"]);
    expect(keys("bySeries", { range: { first: 2, last: 3 } })).toEqual([["c$s0c0", "c$s0-", "c$s0c1", "c$s0c2"], ["c$s1c0", "c$s1-", "c$s1c2"]]);
    expect(keys("bySegment")).toEqual([["c"]]);
  });

  it("круговая по сегментам: фон с первой долей, пустая и нулевая доли шага не дают", () => {
    const pie = chartObject("p", "pie", [[3, 0, null, 2]]);
    const s = buildSchedule(slide("s", { objects: [pie], builds: [build("p", { delivery: "bySegment" })] }));
    expect(s.steps.map((st) => st.animations.map((a) => targetKey(a.target)))).toEqual([["p$bg", "p$s0c0", "p$s0-"], ["p$s0c3"]]);
    expect(chartSteps(build("p", { delivery: "bySeries" }), pie)).toEqual([]);
    expect(chartDeliveries("donut")).toEqual(["allAtOnce", "bySegment"]);
    expect(chartDeliveries("scatter")).toEqual(["allAtOnce", "backgroundFirst", "bySeries", "byCategory", "bySeriesElement", "byCategoryElement"]);
  });

  it("исчезновение: объект виден до шага и скрыт после", () => {
    const s = buildSchedule(slide("s", { objects: [shapeObject("a")], builds: [build("a", { phase: "out" })] }));
    expect(s.initiallyHidden).toEqual([]);
    expect([...hiddenAfter(s, 0)]).toEqual([]);
    expect([...hiddenAfter(s, 1)]).toEqual(["a"]);
  });

  it("hiddenAfter учитывает появление и исчезновение по порядку", () => {
    const s = buildSchedule(
      slide("s", { objects: [shapeObject("a")], builds: [build("a"), build("a", { phase: "out" })] }),
    );
    expect([...hiddenAfter(s, 0)]).toEqual(["a"]);
    expect([...hiddenAfter(s, 1)]).toEqual([]);
    expect([...hiddenAfter(s, 2)]).toEqual(["a"]);
  });

  it("«Дрейф» как у Keynote: объект проплывает и после сборки скрыт до конца слайда", () => {
    const s = buildSchedule(
      slide("s", { objects: [shapeObject("a"), shapeObject("b")], builds: [build("a", { effect: { type: "drift", direction: "right" } }), build("b")] }),
    );
    expect([...hiddenAfter(s, 0)].sort()).toEqual(["a", "b"]);
    expect([...hiddenAfter(s, 1)].sort()).toEqual(["a", "b"]);
    expect([...hiddenAfter(s, 2)]).toEqual(["a"]);
  });

  it("«Возникновение» мгновенно, build удалённого объекта пропускается", () => {
    const s = buildSchedule(
      slide("s", { objects: [shapeObject("a")], builds: [build("a", { effect: { type: "appear" }, durationMs: 700 }), build("gone")] }),
    );
    expect(s.steps).toHaveLength(1);
    expect(s.steps[0].animations[0].durationMs).toBe(0);
  });
});

describe("previewSchedule («Просмотреть» в панели «Анимация»)", () => {
  it("играет только выбранные анимации, подряд и без щелчков; остальные объекты стоят как на холсте", () => {
    const a = build("a");
    const bIn = build("b", { trigger: { type: "onClick" } });
    const bOut = build("b", { phase: "out", trigger: { type: "onClick" } });
    const s = previewSchedule(slide("s", { objects: [shapeObject("a"), shapeObject("b")], builds: [a, bIn, bOut] }), [bIn.id, bOut.id]);
    expect(s.steps.length).toBe(2);
    expect(s.steps.every((st) => st.auto)).toBe(true);
    expect(s.steps.flatMap((st) => st.animations.map((x) => [targetKey(x.target), x.phase]))).toEqual([
      ["b", "in"],
      ["b", "out"],
    ]);
    expect(s.initiallyHidden.map(targetKey)).toEqual(["b"]);
  });

  it("без выбранных анимаций — пусто", () => {
    expect(previewSchedule(slide("s", { objects: [shapeObject("a")], builds: [build("a")] }), []).steps).toEqual([]);
  });
});
