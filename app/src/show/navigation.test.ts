import { describe, expect, it } from "vitest";

import { autoAdvanceDelay, backInHistory, hasTransitionBadge, linkMove, slideAfterLeaving, goToNumber, makeDeck, next, nextSlideMove, prev, prevSlideMove, skipMove, startAt, visitSlide } from "./navigation";
import { build, shapeObject, slide } from "./testSlides";

const withBuilds = (id: string, n: number) =>
  slide(id, { objects: [shapeObject("a")], builds: Array.from({ length: n }, () => build("a")) });

describe("навигация показа", () => {
  const dissolve = (durationMs: number) => ({ effect: { type: "dissolve" as const }, durationMs, trigger: { type: "onClick" as const } });
  const deck = makeDeck([
    { ...withBuilds("s0", 1), transition: dissolve(800) },
    slide("s1", { skipped: true, transition: dissolve(900) }),
    slide("s2", { transition: dissolve(700) }),
  ]);

  it("старт пропускает пропущенные слайды", () => {
    expect(startAt(deck, 1)).toEqual({ slide: 2, step: 0 });
    expect(startAt(deck, 0)).toEqual({ slide: 0, step: 0 });
  });

  it("щелчок сначала проигрывает builds, потом переходит, минуя пропущенные; переход — слайда, с которого уходим, как у Keynote", () => {
    const m1 = next(deck, { slide: 0, step: 0 });
    expect(m1).toEqual({ kind: "build", to: { slide: 0, step: 1 }, step: 0 });
    const m2 = next(deck, m1.kind === "build" ? m1.to : { slide: 0, step: 0 });
    expect(m2.kind).toBe("slide");
    if (m2.kind === "slide") {
      expect(m2.to).toEqual({ slide: 2, step: 0 });
      expect(m2.transition?.durationMs).toBe(800);
    }
    expect(next(deck, { slide: 2, step: 0 })).toEqual({ kind: "end" });
  });

  it("с повтором показа переход последнего слайда играет при возврате к первому", () => {
    const looped = makeDeck(deck.slides, { ...deck.settings, loopShow: true });
    const m = next(looped, { slide: 2, step: 0 });
    expect(m).toEqual({ kind: "slide", to: { slide: 0, step: 0 }, transition: dissolve(700) });
  });

  it("назад: шаг назад без анимации, затем предыдущий показываемый слайд целиком", () => {
    expect(prev(deck, { slide: 0, step: 1 })).toEqual({ kind: "jump", to: { slide: 0, step: 0 } });
    expect(prev(deck, { slide: 2, step: 0 })).toEqual({ kind: "jump", to: { slide: 0, step: 1 } });
    expect(prev(deck, { slide: 0, step: 0 })).toEqual({ kind: "none" });
  });

  it("номер слайда — позиция в общем списке; пропущенный ведёт к следующему показываемому", () => {
    expect(goToNumber(deck, 3)).toEqual({ kind: "jump", to: { slide: 2, step: 0 } });
    expect(goToNumber(deck, 2)).toEqual({ kind: "jump", to: { slide: 2, step: 0 } });
    expect(goToNumber(deck, 99)).toEqual({ kind: "jump", to: { slide: 2, step: 0 } });
    expect(goToNumber(deck, 0)).toEqual({ kind: "jump", to: { slide: 0, step: 0 } });
  });

  it("автопереход: когда все builds сыграны и у текущего слайда переход «автоматически»", () => {
    const auto = { effect: { type: "dissolve" as const }, durationMs: 500, trigger: { type: "automatic" as const, delayMs: 1500 } };
    const d = makeDeck([{ ...withBuilds("a", 1), transition: auto }, slide("b", { transition: auto })]);
    expect(autoAdvanceDelay(d, { slide: 0, step: 0 })).toBeNull();
    expect(autoAdvanceDelay(d, { slide: 0, step: 1 })).toBe(1500);
    // У последнего без повтора показа идти некуда.
    expect(autoAdvanceDelay(d, { slide: 1, step: 0 })).toBeNull();
    expect(autoAdvanceDelay(makeDeck(d.slides, { ...d.settings, loopShow: true }), { slide: 1, step: 0 })).toBe(1500);
  });
});

describe("переходы как в Keynote: к слайду, без анимации, по истории", () => {
  const deck = makeDeck([
    slide("a", { objects: [shapeObject("o")], builds: [build("o"), build("o")], transition: { effect: { type: "dissolve" }, durationMs: 500, trigger: { type: "onClick" } } }),
    slide("b", { skipped: true }),
    slide("c"),
    slide("d"),
  ]);

  it("к следующему слайду минуя оставшиеся анимации, с переходом слайда", () => {
    const m = nextSlideMove(deck, { slide: 0, step: 1 });
    expect(m.kind).toBe("slide");
    if (m.kind === "slide") expect(m).toEqual({ kind: "slide", to: { slide: 2, step: 0 }, transition: deck.slides[0].transition });
    expect(nextSlideMove(deck, { slide: 3, step: 0 })).toEqual({ kind: "end" });
  });

  it("к предыдущему слайду — его начало; с середины анимаций — начало текущего", () => {
    expect(prevSlideMove(deck, { slide: 2, step: 0 })).toEqual({ kind: "jump", to: { slide: 0, step: 0 } });
    expect(prevSlideMove(deck, { slide: 0, step: 2 })).toEqual({ kind: "jump", to: { slide: 0, step: 0 } });
    expect(prevSlideMove(deck, { slide: 0, step: 0 })).toEqual({ kind: "none" });
  });

  it("вперёд, пропустив анимацию: тот же шаг, но сразу, без анимации", () => {
    expect(skipMove(deck, { slide: 0, step: 0 })).toEqual({ kind: "jump", to: { slide: 0, step: 1 } });
    expect(skipMove(deck, { slide: 0, step: 2 })).toEqual({ kind: "jump", to: { slide: 2, step: 0 } });
    expect(skipMove(deck, { slide: 3, step: 0 })).toEqual({ kind: "end" });
  });

  it("история просмотренных слайдов: Z возвращает к прошлым, повторы склеиваются", () => {
    let h = visitSlide<number>([], 0);
    h = visitSlide(h, 0);
    h = visitSlide(h, 3);
    h = visitSlide(h, 2);
    expect(h).toEqual([0, 3, 2]);
    const r = backInHistory(h);
    expect(r).toEqual({ slide: 3, history: [0, 3] });
    expect(backInHistory([0])).toEqual({ slide: null, history: [0] });
  });
});

describe("куда ведёт переход слайда (для «Просмотреть»)", () => {
  const slides = [slide("a"), slide("b", { skipped: true }), slide("c")];
  it("к следующему показываемому; у последнего — к первому при повторе, иначе никуда", () => {
    expect(slideAfterLeaving(slides, 0, false)).toBe(2);
    expect(slideAfterLeaving(slides, 2, false)).toBeNull();
    expect(slideAfterLeaving(slides, 2, true)).toBe(0);
    expect(slideAfterLeaving([slide("a")], 0, true)).toBeNull();
  });
});

describe("уголок перехода на миниатюре", () => {
  const cube = { effect: { type: "dissolve" as const }, durationMs: 900, trigger: { type: "onClick" as const } };
  const slides = [slide("a", { transition: cube }), slide("b", { skipped: true, transition: cube }), slide("c"), slide("d", { transition: cube })];
  it("у показываемого слайда с переходом, и у последнего без повтора (кадры K92); у пропущенного — нет", () => {
    expect(hasTransitionBadge(slides, 0)).toBe(true);
    expect(hasTransitionBadge(slides, 1)).toBe(false);
    expect(hasTransitionBadge(slides, 2)).toBe(false);
    expect(hasTransitionBadge(slides, 3)).toBe(true);
  });
});

describe("щелчок по объекту со ссылкой, как в Keynote", () => {
  const fade = { effect: { type: "dissolve" as const }, durationMs: 500, trigger: { type: "onClick" as const } };
  const deck = makeDeck([{ ...withBuilds("s0", 2), transition: fade }, slide("s1", { skipped: true }), withBuilds("s2", 1), slide("s3")]);
  const at = { slide: 0, step: 0 };

  it("«Следующий слайд» минует оставшиеся анимации и пропущенные, с переходом текущего", () => {
    expect(linkMove(deck, at, { type: "nextSlide" })).toEqual({ kind: "slide", to: { slide: 2, step: 0 }, transition: fade });
    expect(linkMove(deck, { slide: 3, step: 0 }, { type: "nextSlide" })).toEqual({ kind: "end" });
  });

  it("«Предыдущий», «Первый», «Последний» — к началу слайда", () => {
    expect(linkMove(deck, { slide: 2, step: 1 }, { type: "previousSlide" })).toEqual({ kind: "jump", to: { slide: 0, step: 0 } });
    expect(linkMove(deck, at, { type: "previousSlide" })).toEqual({ kind: "none" });
    expect(linkMove(deck, { slide: 3, step: 0 }, { type: "firstSlide" })).toEqual({ kind: "jump", to: { slide: 0, step: 0 } });
    expect(linkMove(deck, at, { type: "lastSlide" })).toEqual({ kind: "jump", to: { slide: 3, step: 0 } });
  });

  it("ссылка на слайд ведёт и на пропущенный; удалённый — никуда; «Завершение» — конец показа", () => {
    expect(linkMove(deck, at, { type: "slide", slide: "s1" })).toEqual({ kind: "jump", to: { slide: 1, step: 0 } });
    expect(linkMove(deck, at, { type: "slide", slide: "gone" })).toEqual({ kind: "none" });
    expect(linkMove(deck, at, { type: "endShow" })).toEqual({ kind: "end" });
  });

  it("веб, e‑mail и телефон слайд не листают: их открывает система", () => {
    expect(linkMove(deck, at, { type: "webPage", url: "example.com" })).toEqual({ kind: "none" });
    expect(linkMove(deck, at, { type: "email", to: "a@b.ru", subject: "" })).toEqual({ kind: "none" });
    expect(linkMove(deck, at, { type: "phone", number: "1" })).toEqual({ kind: "none" });
  });
});
