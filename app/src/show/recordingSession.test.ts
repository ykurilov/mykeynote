import { describe, expect, it } from "vitest";

import { makeDeck, type ShowPosition } from "./navigation";
import { RecordingPlayer, ShowRecorder, type RecordedVoice } from "./recordingSession";
import { build, shapeObject, slide } from "./testSlides";

const deck = makeDeck([
  slide("s0", { objects: [shapeObject("a")], builds: [build("a")] }),
  slide("s1"),
  slide("s2"),
]);

function fakeClock() {
  let t = 0;
  return { now: () => t, advance: (ms: number) => (t += ms) };
}

describe("запись в окне показа", () => {
  it("во время правок пишет слайд по id от окна показа, даже если колода окна ещё старая", async () => {
    const clock = fakeClock();
    const rec = new ShowRecorder(() => deck, clock.now, null);
    rec.observe({ slide: 1, step: 0 }, false, "s2");
    clock.advance(100);
    const saved: unknown[] = [];
    await rec.finish(async (r) => void saved.push(r));
    expect(saved).toEqual([{ durationMs: 100, events: [{ atMs: 0, slide: "s2", step: 0 }] }]);
  });

  it("пишет смены на экране от начала записи и сохраняет с голосом", async () => {
    const clock = fakeClock();
    clock.advance(100);
    const voice: RecordedVoice = { bytes: new Uint8Array([1, 2]), mime: "audio/mp4" };
    const rec = new ShowRecorder(() => deck, clock.now, { stop: async () => voice });
    rec.observe({ slide: 0, step: 0 }, false);
    clock.advance(1500);
    rec.observe({ slide: 0, step: 1 }, false);
    clock.advance(2000);
    rec.observe({ slide: 1, step: 0 }, false);
    rec.observe({ slide: 1, step: 0 }, true);
    clock.advance(500);
    const saved: unknown[] = [];
    await rec.finish(async (r, v) => void saved.push(r, v));
    expect(saved).toEqual([
      {
        durationMs: 4000,
        events: [
          { atMs: 0, slide: "s0", step: 0 },
          { atMs: 1500, slide: "s0", step: 1 },
          { atMs: 3500, slide: "s1", step: 0 },
        ],
      },
      voice,
    ]);
  });

  it("без микрофона пишет только тайминги; пустую запись не сохраняет", async () => {
    const clock = fakeClock();
    const empty = new ShowRecorder(() => deck, clock.now, null);
    let calls = 0;
    await empty.finish(async () => void calls++);
    expect(calls).toBe(0);

    const rec = new ShowRecorder(() => deck, clock.now, null);
    rec.observe({ slide: 2, step: 0 }, false);
    clock.advance(800);
    let voice: RecordedVoice | null | undefined;
    await rec.finish(async (_, v) => void (voice = v));
    expect(voice).toBeNull();
  });

  it("при перезаписи с места сохраняет начало прежней записи и дописывает новые смены", async () => {
    const clock = fakeClock();
    const base = {
      durationMs: 7000,
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 1500, slide: "s0", step: 1 },
        { atMs: 4000, slide: "s1", step: 0 },
      ],
    };
    const rec = new ShowRecorder(() => deck, clock.now, null, { offsetMs: 2000, base });
    rec.observe({ slide: 0, step: 1 }, false);
    clock.advance(1200);
    rec.observe({ slide: 2, step: 0 }, false);
    clock.advance(800);
    let saved: unknown;
    await rec.finish(async (r) => void (saved = r));
    expect(saved).toEqual({
      durationMs: 4000,
      events: [
        { atMs: 0, slide: "s0", step: 0 },
        { atMs: 1500, slide: "s0", step: 1 },
        { atMs: 3200, slide: "s2", step: 0 },
      ],
    });
  });
});

describe("проигрывание записи в окне показа", () => {
  function setup() {
    const clock = fakeClock();
    const timers: Array<{ at: number; fn: () => void }> = [];
    const moves: string[] = [];
    let position: ShowPosition = { slide: 0, step: 0 };
    const steer = {
      get position() {
        return position;
      },
      next: () => {
        moves.push("next");
        position = position.slide === 0 && position.step === 0 ? { slide: 0, step: 1 } : { slide: position.slide + 1, step: 0 };
      },
      jump: (to: ShowPosition) => {
        moves.push(`jump ${to.slide}:${to.step}`);
        position = to;
      },
    };
    const player = new RecordingPlayer(
      {
        durationMs: 6000,
        events: [
          { atMs: 0, slide: "s0", step: 0 },
          { atMs: 1000, slide: "s0", step: 1 },
          { atMs: 2500, slide: "s2", step: 0 },
        ],
      },
      () => deck,
      steer,
      clock.now,
      {
        set: (fn, ms) => {
          timers.push({ at: clock.now() + ms, fn });
          return timers.length;
        },
        clear: () => {},
      },
    );
    /** Прокрутить время до `ms`, запуская сработавшие таймеры по порядку. */
    const runTo = (ms: number) => {
      for (;;) {
        timers.sort((a, b) => a.at - b.at);
        const t = timers[0];
        if (!t || t.at > ms) break;
        timers.shift();
        clock.advance(t.at - clock.now());
        t.fn();
      }
      clock.advance(ms - clock.now());
    };
    return { player, moves, runTo };
  }

  it("листает по записанным моментам и в конце записи замирает на месте, ничего не закрывая", () => {
    const { player, moves, runTo } = setup();
    player.start();
    runTo(999);
    expect(moves).toEqual([]);
    runTo(1000);
    expect(moves).toEqual(["next"]);
    runTo(2500);
    expect(moves).toEqual(["next", "jump 2:0"]);
    expect(player.finished).toBe(false);
    runTo(6000);
    expect(player.finished).toBe(true);
    runTo(60_000);
    expect(moves).toEqual(["next", "jump 2:0"]);
  });

  it("после остановки больше не листает", () => {
    const { player, moves, runTo } = setup();
    player.start();
    player.stop();
    runTo(7000);
    expect(moves).toEqual([]);
    expect(player.finished).toBe(false);
  });
});
