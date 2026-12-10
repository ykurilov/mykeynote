import { describe, expect, it } from "vitest";
import {
  audioBadgeSide,
  classifyMediaPath,
  effectiveTrimSeconds,
  fitVideoFrame,
  formatMediaTime,
  formatShortTime,
  newAudioObject,
  newVideoObject,
  parseMediaTime,
} from "./media";

describe("media logic", () => {
  it("classifies supported images, videos, audios and rejects unsupported files", () => {
    expect(classifyMediaPath("/tmp/photo.JPG")).toBe("image");
    expect(classifyMediaPath("/tmp/clip.mp4")).toBe("video");
    expect(classifyMediaPath("/tmp/clip.MOV")).toBe("video");
    expect(classifyMediaPath("/tmp/clip.m4v")).toBe("video");
    expect(classifyMediaPath("/tmp/voice.mp3")).toBe("audio");
    expect(classifyMediaPath("/tmp/voice.m4a")).toBe("audio");
    expect(classifyMediaPath("/tmp/voice.aac")).toBe("audio");
    expect(classifyMediaPath("/tmp/voice.WAV")).toBe("audio");
    expect(classifyMediaPath("/tmp/movie.avi")).toBe("unsupported");
    expect(classifyMediaPath("/tmp/movie.mkv")).toBe("unsupported");
    expect(classifyMediaPath("/tmp/audio.ogg")).toBe("unsupported");
  });

  it("fits video frame inside slide keeping aspect ratio and centers audio badge at Keynote size", () => {
    const slide = { width: 1920, height: 1080 };
    expect(fitVideoFrame(slide, [1280, 720])).toEqual({ x: 320, y: 180, width: 1280, height: 720, rotation: 0 });
    expect(fitVideoFrame(slide, [3840, 2160])).toEqual({ x: 0, y: 0, width: 1920, height: 1080, rotation: 0 });
    expect(audioBadgeSide(slide)).toBe(127);
    expect(audioBadgeSide({ width: 960, height: 540 })).toBe(63);

    const v = newVideoObject({ id: "v1", mime: "video/mp4", pixelSize: [1280, 720], durationMs: 4000, byteLen: 100 }, slide, { id: "p1", mime: "image/jpeg", byteLen: 10 }, "/dir/demo.mp4");
    expect(v.lockAspect).toBe(true);
    expect(v.content).toMatchObject({ type: "video", media: "v1", poster: "p1", durationMs: 4000, volume: 1, repeat: "none", fileName: "demo.mp4" });

    const a = newAudioObject({ id: "a1", mime: "audio/mp4", durationMs: 3975, byteLen: 50 }, slide, "/dir/track.m4a");
    expect(a.lockAspect).toBe(false);
    expect(a.frame).toEqual({ x: 897, y: 477, width: 127, height: 127, rotation: 0 });
    expect(a.content).toMatchObject({ type: "audio", media: "a1", durationMs: 3975, volume: 1, repeat: "none", fileName: "track.m4a" });
  });

  it("formats and parses Keynote media timecodes and computes trim bounds", () => {
    expect(formatMediaTime(0)).toBe("00:00:00,000");
    expect(formatMediaTime(3975)).toBe("00:00:03,975");
    expect(formatMediaTime(3_723_040)).toBe("01:02:03,040");
    expect(formatShortTime(65_000)).toBe("1:05");
    expect(parseMediaTime("00:00:03,975")).toBe(3975);
    expect(parseMediaTime("01:02.5")).toBe(62_500);
    expect(parseMediaTime("12.3")).toBe(12_300);
    expect(parseMediaTime("bad")).toBeNull();
    expect(effectiveTrimSeconds(4000, 500, 3500)).toEqual({ startS: 0.5, endS: 3.5 });
    expect(effectiveTrimSeconds(4000, 500, undefined)).toEqual({ startS: 0.5, endS: 4 });
  });
});
