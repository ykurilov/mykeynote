import { describe, expect, test } from "vitest";
import type { GalleryDirection } from "../bindings/GalleryDirection";
import type { GalleryTransition } from "../bindings/GalleryTransition";
import golden from "./fixtures/galleryTransitionCases.json";
import { GALLERY_FADE_MOVE_EASE, GALLERY_MOVE_EASE, galleryKeyframes, galleryTransitionFrame, galleryTravelSpans } from "./galleryTransition";

describe("galleryTransitionFrame — сверка с общим эталоном Keynote 14.5", () => {
  test("все 30 случаев из galleryTransitionCases.json совпадают с Rust", () => {
    expect(golden.cases.length).toBeGreaterThanOrEqual(25);
    for (const c of golden.cases) {
      const tr: GalleryTransition =
        c.effect === "dissolve"
          ? { type: "dissolve", durationMs: 500 }
          : c.effect === "moveIn"
            ? { type: "moveIn", durationMs: 500, direction: c.direction as GalleryDirection }
            : { type: "fadeAndMove", durationMs: 500, direction: c.direction as GalleryDirection, travelDistance: c.travelDistance };
      const got = galleryTransitionFrame(tr, c.width, c.progress);
      expect(got.outDx).toBeCloseTo(c.expected.outDx, 2);
      expect(got.outOpacity).toBeCloseTo(c.expected.outOpacity, 4);
      expect(got.inDx).toBeCloseTo(c.expected.inDx, 2);
      expect(got.inOpacity).toBeCloseTo(c.expected.inOpacity, 4);
      expect(got.outCaptionOpacity).toBeCloseTo(c.expected.outCaptionOpacity, 4);
      expect(got.inCaptionOpacity).toBeCloseTo(c.expected.inCaptionOpacity, 4);
    }
  });

  test("ключевые кадры: картинка сдвигается на дистанцию, подпись только плавно меняется", () => {
    const fm: GalleryTransition = { type: "fadeAndMove", durationMs: 500, direction: "left", travelDistance: 50 };
    const imgIn = galleryKeyframes(fm, "in", 800, false)!;
    expect(imgIn.easing).toBe(GALLERY_FADE_MOVE_EASE);
    expect(imgIn.keyframes).toEqual([{ transform: "translateX(400px)", opacity: 0 }, { transform: "translateX(0px)", opacity: 1 }]);
    const capIn = galleryKeyframes(fm, "in", 800, true)!;
    expect(capIn.keyframes).toEqual([{ opacity: 0 }, { opacity: 1 }]);

    const mi: GalleryTransition = { type: "moveIn", durationMs: 500, direction: "right" };
    const miOut = galleryKeyframes(mi, "out", 600, false)!;
    expect(miOut.easing).toBe(GALLERY_MOVE_EASE);
    expect(miOut.keyframes).toEqual([{ transform: "translateX(0px)" }, { transform: "translateX(600px)" }]);

    const dis: GalleryTransition = { type: "dissolve", durationMs: 500 };
    expect(galleryKeyframes(dis, "in", 800, false)!.keyframes).toEqual([{ opacity: 1 }, { opacity: 1 }]);
    expect(galleryKeyframes(dis, "out", 800, false)!.keyframes).toEqual([{ opacity: 1 }, { opacity: 0 }]);
    expect(galleryKeyframes(dis, "in", 800, true)!.keyframes).toEqual([{ opacity: 0 }, { opacity: 1 }]);
  });

  test("пробег до края слайда считается как в Keynote 14.5", () => {
    expect(galleryTravelSpans("left", 94.5, 1731, 1920)).toEqual([1825.5, 1825.5]);
    expect(galleryTravelSpans("left", 100, 400, 1920)).toEqual([500, 1820]);
    expect(galleryTravelSpans("right", 100, 400, 1920)).toEqual([1820, 500]);
  });
});
