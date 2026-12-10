import { describe, expect, it } from "vitest";

import type { ShowSettings } from "../bindings/ShowSettings";
import { autoAdvanceDelay, idleRestartMs, isActionAllowed, makeDeck, next } from "./navigation";
import { build, shapeObject, slide } from "./testSlides";

const settings = (over: Partial<ShowSettings> = {}): ShowSettings => ({
  autoplayOnOpen: false,
  loopShow: false,
  kind: { type: "normal" },
  soundtrack: { mode: "off", volume: 1, tracks: [] },
  ...over,
});

const slides = [
  slide("s0", { objects: [shapeObject("a")], builds: [build("a")] }),
  slide("s1", { skipped: true }),
  slide("s2", { transition: { effect: { type: "dissolve" }, durationMs: 800, trigger: { type: "onClick" } } }),
];

describe("повтор слайд-шоу", () => {
  it("без повтора последний щелчок заканчивает показ", () => {
    expect(next(makeDeck(slides, settings()), { slide: 2, step: 0 })).toEqual({ kind: "end" });
  });

  it("с повтором после последнего слайда показ возвращается к первому показываемому", () => {
    const deck = makeDeck(slides, settings({ loopShow: true }));
    const move = next(deck, { slide: 2, step: 0 });
    expect(move.kind).toBe("slide");
    if (move.kind === "slide") expect(move.to).toEqual({ slide: 0, step: 0 });
  });
});

describe("автовоспроизведение", () => {
  const selfPlaying = settings({ kind: { type: "selfPlaying", transitionDelayMs: 3000, buildDelayMs: 1000 } });
  const deck = makeDeck(slides, selfPlaying);

  it("между сборками ждёт задержку сборки", () => {
    expect(autoAdvanceDelay(deck, { slide: 0, step: 0 })).toBe(1000);
  });

  it("после всех сборок ждёт задержку перехода", () => {
    expect(autoAdvanceDelay(deck, { slide: 0, step: 1 })).toBe(3000);
  });

  it("на последнем слайде без повтора сам не идёт, с повтором — идёт к первому", () => {
    expect(autoAdvanceDelay(deck, { slide: 2, step: 0 })).toBeNull();
    expect(autoAdvanceDelay(makeDeck(slides, { ...selfPlaying, loopShow: true }), { slide: 2, step: 0 })).toBe(3000);
  });

  it("обычная презентация сама не идёт, пока нет автоматического перехода", () => {
    expect(autoAdvanceDelay(makeDeck(slides, settings()), { slide: 0, step: 1 })).toBeNull();
  });

  it("автоматический переход слайда главнее общей задержки", () => {
    // Переход — у слайда, с которого уходим.
    const auto = [{ ...slides[0], transition: { effect: { type: "dissolve" as const }, durationMs: 500, trigger: { type: "automatic" as const, delayMs: 7000 } } }, slide("s3")];
    expect(autoAdvanceDelay(makeDeck(auto, selfPlaying), { slide: 0, step: 1 })).toBe(7000);
  });
});

describe("«только ссылки»", () => {
  const deck = makeDeck(slides, settings({ kind: { type: "linksOnly" } }));

  it("щелчок, стрелки и номер слайда не листают", () => {
    for (const a of ["next", "prev", "first", "last"] as const) expect(isActionAllowed(deck, a)).toBe(false);
    expect(isActionAllowed(deck, { goTo: 2 })).toBe(false);
  });

  it("выход из показа работает всегда", () => {
    expect(isActionAllowed(deck, "end")).toBe(true);
  });

  it("в остальных типах листать можно", () => {
    expect(isActionAllowed(makeDeck(slides, settings()), "next")).toBe(true);
  });
});

describe("перезапуск при простое", () => {
  it("секунды настройки — миллисекунды таймера; не задано — таймера нет", () => {
    expect(idleRestartMs(settings({ restartAfterIdleS: 300 }))).toBe(300_000);
    expect(idleRestartMs(settings())).toBeNull();
    expect(idleRestartMs(settings({ restartAfterIdleS: 0 }))).toBeNull();
  });
});
