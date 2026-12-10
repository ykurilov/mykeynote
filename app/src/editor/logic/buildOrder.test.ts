import { describe, expect, it } from "vitest";

import type { Build } from "../../bindings/Build";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import { BUILDS, buildsForObjects, chartRangeChoices, defaultBuildMs, effectName, hasDuration, isMediaPlaybackKind, isOpenLineObject, mediaStartsOnClick, moveBuild, startChoices, startOf, withMediaStartOnClick, withStart } from "./buildOrder";
import { buildSchedule } from "../../show/schedule";
import mediaStartCases from "./fixtures/mediaStartCases.json";

const build = (id: string, trigger: Build["trigger"] = { type: "onClick" }): Build => ({
  id,
  object: `o_${id}`,
  phase: "in",
  effect: { type: "dissolve" },
  trigger,
  durationMs: 800,
  delivery: "allAtOnce",
});

const ids = (builds: Build[]) => builds.map((b) => b.id);

describe("порядок сборки", () => {
  it("перетаскивание меняет порядок", () => {
    const list = [build("a"), build("b"), build("c")];
    expect(ids(moveBuild(list, 2, 0))).toEqual(["c", "a", "b"]);
    expect(ids(moveBuild(list, 0, 1))).toEqual(["b", "a", "c"]);
  });

  it("перенос на то же место ничего не меняет", () => {
    const list = [build("a"), build("b")];
    expect(moveBuild(list, 1, 1)).toBe(list);
  });

  it("сборка, ставшая первой, начинается по щелчку", () => {
    const list = [build("a"), build("b", { type: "afterPrevious", delayMs: 500 })];
    expect(moveBuild(list, 1, 0)[0].trigger).toEqual({ type: "onClick" });
  });

  it("у первой сборки есть «По нажатию» и «После перехода», у остальных — «После сборки N» и «Вместе со сборкой N»", () => {
    expect(startChoices(0)).toEqual([
      { value: "onClick", label: "По нажатию" },
      { value: "afterPrevious", label: "После перехода" },
    ]);
    const rest = startChoices(2);
    expect(rest.map((c) => c.value)).toEqual(["onClick", "afterPrevious", "withPrevious"]);
    expect(rest.map((c) => c.label)).toEqual(["По нажатию", "После сборки 2", "Вместе со сборкой 2"]);
  });

  it("перестановка других строк не сбрасывает «После перехода» у первой сборки", () => {
    const list = [build("a", { type: "afterPrevious", delayMs: 0 }), build("b"), build("c")];
    const moved = moveBuild(list, 2, 1);
    expect(ids(moved)).toEqual(["a", "c", "b"]);
    expect(moved[0].trigger).toEqual({ type: "afterPrevious", delayMs: 0 });
  });

  it("смена начала сохраняет задержку только у «После сборки»", () => {
    const b = build("a", { type: "afterPrevious", delayMs: 700 });
    expect(startOf(b)).toBe("afterPrevious");
    expect(withStart(b, "withPrevious").trigger).toEqual({ type: "withPrevious" });
    expect(withStart(b, "afterPrevious").trigger).toEqual({ type: "afterPrevious", delayMs: 700 });
    expect(withStart(build("x"), "afterPrevious").trigger).toEqual({ type: "afterPrevious", delayMs: 0 });
  });
});

describe("длительность сборки", () => {
  it("у «Появления» её нет, как у Keynote (s60), у остальных есть", () => {
    expect(hasDuration("appear")).toBe(false);
    expect(hasDuration("dissolve")).toBe(true);
    expect(hasDuration("wipe")).toBe(true);
  });
});

describe("пункты «Анимировать: … по …» у диаграммы", () => {
  it("словом подписан только свой край: слева «Первый, 2, 3», справа «1, 2, Последний», как у Keynote (s60)", () => {
    expect(chartRangeChoices(3, "first")).toEqual([
      { value: "1", label: "Первый" },
      { value: "2", label: "2" },
      { value: "3", label: "3" },
    ]);
    expect(chartRangeChoices(3, "last").map((c) => c.label)).toEqual(["1", "2", "Последний"]);
    expect(chartRangeChoices(1, "last").map((c) => c.label)).toEqual(["Последний"]);
  });
});

describe("текстовые эффекты Keynote в списке (s64)", () => {
  it("«Клавиатура» — в «Появлении и перемещении», «Мерцание» и «Сверкание» — в особых", () => {
    const at = (v: string) => BUILDS.find((b) => b.value === v);
    expect(at("keyboard")).toMatchObject({ label: "Клавиатура", group: "Появление и перемещение" });
    expect(at("shimmer")?.label).toBe("Мерцание");
    expect(at("sparkle")?.label).toBe("Сверкание");
    expect(at("shimmer")?.group).toBe(at("sparkle")?.group);
  });
  it("длительность новой сборки как у Keynote: «Клавиатура» 3 с, «Мерцание» 1,5 с, «Сверкание» 2 с", () => {
    expect(defaultBuildMs("keyboard")).toBe(3000);
    expect(defaultBuildMs("shimmer")).toBe(1500);
    expect(defaultBuildMs("sparkle")).toBe(2000);
    expect(defaultBuildMs("dissolve")).toBe(1000);
  });
});

describe("группы эффектов сборки как в меню Keynote (K64, K66)", () => {
  const groupOf = (label: string) => BUILDS.find((b) => b.label === label)?.group;
  it("«Выцветание и масштаб» и «Компрессия» — в «Появление и перемещение», «Занос» и «Сдавливание» — в «Специальные эффекты»", () => {
    expect(groupOf("Выцветание и масштаб")).toBe("Появление и перемещение");
    expect(groupOf("Компрессия")).toBe("Появление и перемещение");
    expect(groupOf("Занос")).toBe("Специальные эффекты");
    expect(groupOf("Сдавливание")).toBe("Специальные эффекты");
  });
  it("внутри группы — по алфавиту", () => {
    for (const g of new Set(BUILDS.map((b) => b.group))) {
      const labels = BUILDS.filter((b) => b.group === g).map((b) => b.label);
      expect(labels, g).toEqual([...labels].sort((a, b) => a.localeCompare(b, "ru")));
    }
  });
});

describe("медиа-сборки видео и аудио (Keynote 14)", () => {
  const mkObj = (type: "video" | "audio"): SlideObject =>
    ({
      id: `o-${type}`,
      frame: { x: 0, y: 0, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: true,
      content:
        type === "video"
          ? { type: "video", media: "m1", posterTimeMs: 0, volume: 1, playAcrossSlides: false, repeat: "none", trimStartMs: 0, description: "" }
          : { type: "audio", media: "a1", volume: 1, playAcrossSlides: false, repeat: "none", trimStartMs: 0, description: "" },
    }) as SlideObject;

  it("у аудио на входе только «Запустить аудио», на выходе только «Остановить аудио»", () => {
    expect(buildsForObjects([mkObj("audio")], "in")).toEqual([{ value: "startAudio", label: "Запустить аудио" }]);
    expect(buildsForObjects([mkObj("audio")], "out")).toEqual([{ value: "stopAudio", label: "Остановить аудио" }]);
  });

  it("у видео на входе «Начать фильм» первый, на выходе «Остановить фильм» первый, без текстовых эффектов", () => {
    const ins = buildsForObjects([mkObj("video")], "in");
    const outs = buildsForObjects([mkObj("video")], "out");
    expect(ins[0]).toEqual({ value: "startMovie", label: "Начать фильм" });
    expect(outs[0]).toEqual({ value: "stopMovie", label: "Остановить фильм" });
    expect(ins.some((o) => o.value === "keyboard")).toBe(false);
  });

  it("медиа-сборки не имеют длительности (durationMs = 0) и подписываются по-русски", () => {
    for (const k of ["startMovie", "stopMovie", "startAudio", "stopAudio"] as const) {
      expect(isMediaPlaybackKind(k)).toBe(true);
      expect(hasDuration(k)).toBe(false);
      expect(defaultBuildMs(k)).toBe(0);
    }
    expect(effectName({ ...build("m1"), effect: { type: "startMovie" } })).toBe("Начать фильм");
    expect(effectName({ ...build("m2"), phase: "out", effect: { type: "stopMovie" } })).toBe("Остановить фильм");
    expect(effectName({ ...build("m3"), effect: { type: "startAudio" } })).toBe("Запустить аудио");
    expect(effectName({ ...build("m4"), phase: "out", effect: { type: "stopAudio" } })).toBe("Остановить аудио");
  });

  it("переключение «Начинать по нажатию» создаёт и обновляет сборку StartMovie/StartAudio (как в Keynote 14.5)", () => {
    const base = { id: "s1", objects: [], builds: [] as Build[] } as unknown as Slide;
    expect(mediaStartsOnClick(base, "v1")).toBe(true);

    const autoBuilds = withMediaStartOnClick(base.builds, ["v1"], true, false);
    expect(autoBuilds).toHaveLength(1);
    expect(autoBuilds[0].effect).toEqual({ type: "startMovie" });
    expect(autoBuilds[0].trigger).toEqual({ type: "afterPrevious", delayMs: 0 });
    expect(mediaStartsOnClick({ ...base, builds: autoBuilds }, "v1")).toBe(false);

    const clickBuilds = withMediaStartOnClick(autoBuilds, ["v1"], true, true);
    expect(clickBuilds).toHaveLength(1);
    expect(clickBuilds[0].trigger).toEqual({ type: "onClick" });
    expect(mediaStartsOnClick({ ...base, builds: clickBuilds }, "v1")).toBe(true);
  });

  it("StartMovie с withPrevious после клик-сборки считается автостартом (как в Keynote 14.5), а снятие галки не сдвигает чужие сборки", () => {
    const vid = { ...mkObj("video"), id: "v1" };
    const sh1 = { ...mkObj("video"), id: "sh1", content: { type: "shape", kind: "rectangle" } } as unknown as SlideObject;
    const sh2 = { ...mkObj("video"), id: "sh2", content: { type: "shape", kind: "ellipse" } } as unknown as SlideObject;
    const sh3 = { ...mkObj("video"), id: "sh3", content: { type: "shape", kind: "ellipse" } } as unknown as SlideObject;

    // 1. Замер Keynote 14.5 (слайд 3): StartMovie WithPrevious после клик-сборки → галка снята (false).
    const withPrevSlide = {
      id: "s1",
      objects: [sh1, vid],
      builds: [
        { ...build("b1"), object: "sh1", effect: { type: "appear" }, trigger: { type: "onClick" }, durationMs: 0 },
        { ...build("b2"), object: "v1", effect: { type: "startMovie" }, trigger: { type: "withPrevious" }, durationMs: 0 },
      ],
    } as unknown as Slide;
    expect(mediaStartsOnClick(withPrevSlide, "v1")).toBe(false);
    const rechecked = withMediaStartOnClick(withPrevSlide.builds, ["v1"], true, true);
    expect(rechecked[1].trigger).toEqual({ type: "onClick" });

    // 2. Визуальное появление видео + чужая sh2 (withPrevious) + sh3 (afterPrevious):
    //    снятие галки не сдвигает момент запуска ни sh2, ни sh3.
    const timingOf = (slide: Slide, oid: string) => {
      const sch = buildSchedule(slide);
      for (let si = 0; si < sch.steps.length; si++) {
        const anim = sch.steps[si].animations.find((a) => a.target.object === oid);
        if (anim) return { step: si, startMs: anim.startMs };
      }
      return null;
    };
    const slideVis = {
      id: "s2",
      objects: [vid, sh2, sh3],
      builds: [
        { ...build("b_vis"), object: "v1", effect: { type: "dissolve" }, trigger: { type: "onClick" }, durationMs: 1000 },
        { ...build("b_sh2"), object: "sh2", effect: { type: "dissolve" }, trigger: { type: "withPrevious" }, durationMs: 500 },
        { ...build("b_sh3"), object: "sh3", effect: { type: "dissolve" }, trigger: { type: "afterPrevious", delayMs: 0 }, durationMs: 400 },
      ],
    } as unknown as Slide;
    const beforeSh2 = timingOf(slideVis, "sh2");
    const beforeSh3 = timingOf(slideVis, "sh3");
    const afterVisBuilds = withMediaStartOnClick(slideVis.builds, ["v1"], true, false);
    const afterVisSlide = { ...slideVis, builds: afterVisBuilds };
    expect(timingOf(afterVisSlide, "sh2")).toEqual(beforeSh2);
    expect(timingOf(afterVisSlide, "sh3")).toEqual(beforeSh3);

    // 3. Без визуального появления, с StopMovie в группе чужих сборок (WithPrevious):
    //    снятие галки ставит StartMovie в начало («После перехода»), чужие сборки не сдвигаются.
    const slideStop = {
      id: "s3",
      objects: [sh1, vid, sh2],
      builds: [
        { ...build("b_sh1"), object: "sh1", effect: { type: "dissolve" }, trigger: { type: "onClick" }, durationMs: 1000 },
        { ...build("b_stop"), object: "v1", phase: "out", effect: { type: "stopMovie" }, trigger: { type: "withPrevious" }, durationMs: 0 },
        { ...build("b_sh2"), object: "sh2", effect: { type: "appear" }, trigger: { type: "withPrevious" }, durationMs: 0 },
      ],
    } as unknown as Slide;
    const beforeStopSh2 = timingOf(slideStop, "sh2");
    const afterStopBuilds = withMediaStartOnClick(slideStop.builds, ["v1"], true, false);
    const afterStopSlide = { ...slideStop, builds: afterStopBuilds };
    expect(afterStopBuilds[0].effect).toEqual({ type: "startMovie" });
    expect(afterStopBuilds[0].trigger).toEqual({ type: "afterPrevious", delayMs: 0 });
    // Новый шаг 0 — автостарт «После перехода», поэтому клик 1 (sh1 + sh2) сдвигается на индекс 1 с тем же startMs=0.
    expect(timingOf(afterStopSlide, "sh2")).toEqual({ step: (beforeStopSh2?.step ?? 0) + 1, startMs: beforeStopSh2?.startMs });
    expect(afterStopSlide.builds[3].trigger).toEqual({ type: "withPrevious" });
  });

  it("общие случаи автостарта из fixtures/mediaStartCases.json совпадают с моделью и миграцией", () => {
    const mkTrigger = (c: { trigger: string; delayMs?: number }): Build["trigger"] =>
      c.trigger === "afterPrevious"
        ? { type: "afterPrevious", delayMs: c.delayMs ?? 0 }
        : c.trigger === "withPrevious"
          ? { type: "withPrevious" }
          : { type: "onClick" };

    for (const tc of mediaStartCases.cases) {
      const initial: Build[] = tc.builds.map((b) => ({
        id: b.id,
        object: b.object,
        phase: b.phase as Build["phase"],
        effect: { type: b.effect } as Build["effect"],
        trigger: mkTrigger(b),
        durationMs: b.durationMs ?? 0,
        delivery: "allAtOnce",
      }));
      const slideBefore = { id: "s_fx", objects: [], builds: initial } as unknown as Slide;
      expect(mediaStartsOnClick(slideBefore, tc.object), `${tc.name} (before)`).toBe(tc.expectedStartsOnClickBefore);

      const next = withMediaStartOnClick(initial, [tc.object], tc.isVideo, tc.startOnClick);
      const slideAfter = { id: "s_fx", objects: [], builds: next } as unknown as Slide;
      expect(mediaStartsOnClick(slideAfter, tc.object), `${tc.name} (after)`).toBe(tc.expectedStartsOnClickAfter);

      const summary = next.map((b) => ({
        object: b.object,
        phase: b.phase,
        effect: b.effect.type,
        trigger: b.trigger.type,
        ...(b.trigger.type === "afterPrevious" ? { delayMs: b.trigger.delayMs } : {}),
      }));
      expect(summary, tc.name).toEqual(tc.expected);
    }
  });
});

describe("Прорисовка линии в списке эффектов (Keynote 14.5)", () => {
  const mkShape = (geometry: SlideObject["content"] extends infer C ? C extends { type: "shape"; geometry: infer G } ? G : never : never): SlideObject =>
    ({
      id: "sh",
      frame: { x: 0, y: 0, width: 200, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "shape", geometry, fill: { type: "none" } },
    }) as SlideObject;

  const mkText = (): SlideObject =>
    ({
      id: "tx",
      frame: { x: 0, y: 0, width: 200, height: 80, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "text", fill: { type: "none" }, text: { role: "body", body: { paragraphs: [] }, insets: { top: 0, right: 0, bottom: 0, left: 0 }, verticalAlign: "top" } },
    }) as unknown as SlideObject;

  it("стоит первым отдельным пунктом без группы у линий, путей пера и фигур, и отсутствует у текста", () => {
    const line = mkShape({ type: "line", arrowStart: false, arrowEnd: true });
    const penOpen = mkShape({ type: "path", d: "M 0 0 L 1 1" });
    const penClosed = mkShape({ type: "path", d: "M 0 0 L 1 0 L 1 1 Z" });
    const rect = mkShape({ type: "rectangle" });

    for (const obj of [line, penOpen, penClosed, rect]) {
      for (const phase of ["in", "out"] as const) {
        const list = buildsForObjects([obj], phase);
        expect(list[0]).toEqual({ value: "lineDraw", label: "Прорисовка линии" });
        expect(list[0].group).toBeUndefined();
      }
    }

    expect(buildsForObjects([mkText()], "in").some((x) => x.value === "lineDraw")).toBe(false);
    expect(isOpenLineObject(line)).toBe(true);
    expect(isOpenLineObject(penOpen)).toBe(true);
    expect(isOpenLineObject(penClosed)).toBe(false);
    expect(isOpenLineObject(rect)).toBe(false);
  });

  it("длительность по умолчанию 2 с и подпись «Прорисовка линии»", () => {
    expect(defaultBuildMs("lineDraw")).toBe(2000);
    expect(hasDuration("lineDraw")).toBe(true);
    expect(
      effectName({
        ...build("ld1"),
        effect: { type: "lineDraw", direction: "startToEnd", includeEndpoints: true, acceleration: "easeInOut" },
      }),
    ).toBe("Прорисовка линии");
  });
});
