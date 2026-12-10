import { describe, expect, it } from "vitest";

import { makeDeck } from "./navigation";
import {
  clampScrubMs,
  eventAt,
  finishRecording,
  formatRecordingTime,
  nextEventAfter,
  playbackMove,
  positionAt,
  recordPosition,
  slideMarkers,
  spliceRecording,
  truncateEventsAt,
} from "./recording";
import { build, shapeObject, slide } from "./testSlides";

const deck = makeDeck([
  slide("s0", { objects: [shapeObject("a")], builds: [build("a")] }),
  slide("s1"),
  slide("s2"),
]);

describe("запись показа", () => {
  it("запоминает только смену того, что на экране", () => {
    let ev = recordPosition([], 0, "s0", 0);
    ev = recordPosition(ev, 500, "s0", 0);
    ev = recordPosition(ev, 1200, "s0", 1);
    ev = recordPosition(ev, 4000, "s1", 0);
    expect(ev).toEqual([
      { atMs: 0, slide: "s0", step: 0 },
      { atMs: 1200, slide: "s0", step: 1 },
      { atMs: 4000, slide: "s1", step: 0 },
    ]);
  });

  it("два события в один момент — остаётся последнее", () => {
    let ev = recordPosition([], 0, "s0", 0);
    ev = recordPosition(ev, 0, "s1", 0);
    expect(ev).toEqual([{ atMs: 0, slide: "s1", step: 0 }]);
  });

  it("законченная запись: длина не меньше последнего события, голос по желанию", () => {
    const ev = recordPosition(recordPosition([], 0, "s0", 0), 3000, "s1", 0);
    expect(finishRecording(ev, 2000)).toEqual({ durationMs: 3000, events: ev });
    expect(finishRecording(ev, 9000, "m1")).toEqual({ durationMs: 9000, events: ev, audio: "m1" });
  });
});

describe("проигрывание записи", () => {
  const rec = finishRecording(
    [
      { atMs: 0, slide: "s0", step: 0 },
      { atMs: 1200, slide: "s0", step: 1 },
      { atMs: 4000, slide: "s2", step: 0 },
    ],
    6000,
  );

  it("что на экране в момент N", () => {
    expect(eventAt(rec, 0)?.atMs).toBe(0);
    expect(eventAt(rec, 1199)?.atMs).toBe(0);
    expect(eventAt(rec, 1200)?.atMs).toBe(1200);
    expect(eventAt(rec, 5999)?.slide).toBe("s2");
  });

  it("когда следующая смена", () => {
    expect(nextEventAfter(rec, 0)).toBe(1200);
    expect(nextEventAfter(rec, 1200)).toBe(4000);
    expect(nextEventAfter(rec, 4000)).toBeNull();
  });

  it("шаг вперёд проигрывается с анимацией, остальное — прыжком", () => {
    expect(playbackMove(deck, { slide: 0, step: 0 }, { atMs: 0, slide: "s0", step: 1 })).toEqual({ kind: "next" });
    expect(playbackMove(deck, { slide: 0, step: 1 }, { atMs: 0, slide: "s1", step: 0 })).toEqual({ kind: "next" });
    expect(playbackMove(deck, { slide: 0, step: 1 }, { atMs: 0, slide: "s2", step: 0 })).toEqual({ kind: "jump", to: { slide: 2, step: 0 } });
    expect(playbackMove(deck, { slide: 1, step: 0 }, { atMs: 0, slide: "s1", step: 0 })).toEqual({ kind: "none" });
  });

  it("слайд удалён после записи — пропускаем, шагов больше, чем есть, — до последнего", () => {
    expect(playbackMove(deck, { slide: 0, step: 0 }, { atMs: 0, slide: "gone", step: 0 })).toEqual({ kind: "none" });
    expect(playbackMove(deck, { slide: 1, step: 0 }, { atMs: 0, slide: "s0", step: 5 })).toEqual({ kind: "jump", to: { slide: 0, step: 1 } });
  });
});

describe("прокрутка, отметки слайдов и перезапись с места", () => {
  const base = finishRecording(
    [
      { atMs: 0, slide: "s0", step: 0 },
      { atMs: 1200, slide: "s0", step: 1 },
      { atMs: 3000, slide: "s1", step: 0 },
      { atMs: 5500, slide: "s2", step: 0 },
    ],
    8000,
    "voice-old",
  );

  it("positionAt и slideMarkers находят нужный слайд и шаг по времени", () => {
    expect(positionAt(base, deck, 0)).toEqual({ slide: 0, step: 0 });
    expect(positionAt(base, deck, 1500)).toEqual({ slide: 0, step: 1 });
    expect(positionAt(base, deck, 4000)).toEqual({ slide: 1, step: 0 });
    expect(positionAt(base, deck, 9999)).toEqual({ slide: 2, step: 0 });
    expect(slideMarkers(base, deck)).toEqual([
      { atMs: 0, slideIndex: 0, slideId: "s0" },
      { atMs: 3000, slideIndex: 1, slideId: "s1" },
      { atMs: 5500, slideIndex: 2, slideId: "s2" },
    ]);
  });

  it("truncateEventsAt и spliceRecording перезаписывают запись с выбранного момента", () => {
    expect(truncateEventsAt(base.events, 0)).toEqual([]);
    expect(truncateEventsAt(base.events, 3200)).toEqual([
      { atMs: 0, slide: "s0", step: 0 },
      { atMs: 1200, slide: "s0", step: 1 },
      { atMs: 3000, slide: "s1", step: 0 },
    ]);

    // Перезапись с 3200 мс (на слайде s1): дубликат (s1, 0) в момент старта не плодится,
    // старый переход на s2 в 5500 мс заменяется новым в 4800 мс.
    const spliced = spliceRecording(
      base,
      3200,
      [
        { atMs: 3200, slide: "s1", step: 0 },
        { atMs: 4800, slide: "s2", step: 0 },
      ],
      6500,
      "voice-new",
    );
    expect(spliced).toEqual({
      durationMs: 6500,
      audio: "voice-new",
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 1200, slide: "s0", step: 1 },
        { atMs: 3000, slide: "s1", step: 0 },
        { atMs: 4800, slide: "s2", step: 0 },
      ],
    });

    // Перезапись с нуля полностью заменяет старую запись.
    const fresh = spliceRecording(base, 0, [{ atMs: 0, slide: "s0", step: 0 }], 2000);
    expect(fresh).toEqual({
      durationMs: 2000,
      events: [{ atMs: 0, slide: "s0", step: 0 }],
    });
  });

  it("clampScrubMs и formatRecordingTime корректно форматируют и ограничивают время", () => {
    expect(clampScrubMs(-100, 5000)).toBe(0);
    expect(clampScrubMs(7500, 5000)).toBe(5000);
    expect(clampScrubMs(Number.NaN, 5000)).toBe(0);
    expect(formatRecordingTime(0)).toBe("00:00");
    expect(formatRecordingTime(65_400)).toBe("01:05");
    expect(formatRecordingTime(3_723_000)).toBe("1:02:03");
  });
});
