import { describe, expect, it } from "vitest";

import type { Soundtrack } from "../bindings/Soundtrack";
import { nextTrack, soundtrackToPlay } from "./soundtrack";

const track = (n: number) => ({ media: `m${n}`, name: `${n}.mp3` });
const st = (over: Partial<Soundtrack> = {}): Soundtrack => ({ mode: "playOnce", volume: 1, tracks: [track(1), track(2)], ...over });

describe("саундтрек", () => {
  it("«один раз» играет песни по порядку и останавливается после последней", () => {
    expect(nextTrack(0, 2, "playOnce")).toBe(1);
    expect(nextTrack(1, 2, "playOnce")).toBeNull();
  });

  it("«по кругу» после последней песни начинает с первой", () => {
    expect(nextTrack(1, 2, "loop")).toBe(0);
    expect(nextTrack(0, 1, "loop")).toBe(0);
  });

  it("выключенный или пустой саундтрек не играет", () => {
    expect(soundtrackToPlay(st({ mode: "off" }))).toBeNull();
    expect(soundtrackToPlay(st({ tracks: [] }))).toBeNull();
    expect(soundtrackToPlay(st({ volume: 0.3 }))).toEqual({ media: ["m1", "m2"], mode: "playOnce", volume: 0.3 });
  });
});
