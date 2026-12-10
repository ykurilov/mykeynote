// Математика и ключевые кадры смены кадра «Галереи изображений» (Keynote 14.5):
// кривые `GalleryMove` (0.5, 0, 0.5, 1) и `GalleryFadeAndMove` (0.4, 0.2, 0.2, 1).
// Сверяется с Rust (`crates/render/src/gallery_transition.rs`) по общему эталону
// `app/src/show/fixtures/galleryTransitionCases.json`.
import type { BuildPhase } from "../bindings/BuildPhase";
import type { GalleryDirection } from "../bindings/GalleryDirection";
import type { GalleryTransition } from "../bindings/GalleryTransition";
import { DISSOLVE_EASE } from "./effects";

export interface GalleryTransitionFrame {
  outDx: number;
  outOpacity: number;
  inDx: number;
  inOpacity: number;
  outCaptionOpacity: number;
  inCaptionOpacity: number;
}

export const GALLERY_DISSOLVE_EASE = DISSOLVE_EASE;
export const GALLERY_MOVE_EASE = "cubic-bezier(0.5, 0, 0.5, 1)";
export const GALLERY_FADE_MOVE_EASE = "cubic-bezier(0.4, 0.2, 0.2, 1)";

/** Пробег уходящего и входящего кадра до края слайда (замер живого .mov Keynote 14.5). */
export function galleryTravelSpans(direction: GalleryDirection, frameX: number, frameWidth: number, slideWidth: number): [number, number] {
  const w = Math.max(0, frameWidth);
  const toLeft = Math.max(w, frameX + w);
  const toRight = Math.max(w, slideWidth - frameX);
  return direction === "left" ? [toLeft, toRight] : [toRight, toLeft];
}

function cubicBezierY(x1: number, y1: number, x2: number, y2: number, x: number): number {
  const cx = Math.max(0, Math.min(1, x));
  if (cx <= 0) return 0;
  if (cx >= 1) return 1;
  let lo = 0;
  let hi = 1;
  for (let i = 0; i < 48; i++) {
    const t = 0.5 * (lo + hi);
    const mt = 1 - t;
    const bx = 3 * mt * mt * t * x1 + 3 * mt * t * t * x2 + t * t * t;
    if (bx < cx) lo = t;
    else hi = t;
  }
  const t = 0.5 * (lo + hi);
  const mt = 1 - t;
  return 3 * mt * mt * t * y1 + 3 * mt * t * t * y2 + t * t * t;
}

export function galleryTransitionFrame(transition: GalleryTransition, span: number, progress: number): GalleryTransitionFrame {
  return galleryTransitionFrameSpans(transition, span, span, progress);
}

export function galleryTransitionFrameSpans(
  transition: GalleryTransition,
  outSpan: number,
  inSpan: number,
  progress: number,
): GalleryTransitionFrame {
  const p = Math.max(0, Math.min(1, progress));
  const os = Math.max(0, outSpan);
  const is = Math.max(0, inSpan);
  switch (transition.type) {
    case "none":
      return { outDx: 0, outOpacity: 1, inDx: 0, inOpacity: 0, outCaptionOpacity: 1, inCaptionOpacity: 0 };
    case "appear": {
      const done = p >= 1 ? 1 : 0;
      return { outDx: 0, outOpacity: 1 - done, inDx: 0, inOpacity: done, outCaptionOpacity: 1 - done, inCaptionOpacity: done };
    }
    case "dissolve": {
      // Кадр `from` (k) лежит поверх `to` (k+1), поэтому `inOpacity = 1` убирает просвечивание фона слайда.
      const e = cubicBezierY(0.42, 0, 0.58, 1, p);
      return { outDx: 0, outOpacity: 1 - e, inDx: 0, inOpacity: 1, outCaptionOpacity: 1 - e, inCaptionOpacity: e };
    }
    case "moveIn": {
      const sign = transition.direction === "left" ? 1 : -1;
      const e = cubicBezierY(0.5, 0, 0.5, 1, p);
      return { outDx: -sign * os * e, outOpacity: 1, inDx: sign * is * (1 - e), inOpacity: 1, outCaptionOpacity: 1 - e, inCaptionOpacity: e };
    }
    case "fadeAndMove": {
      const sign = transition.direction === "left" ? 1 : -1;
      const frac = Math.max(0, Math.min(100, transition.travelDistance)) / 100;
      const e = cubicBezierY(0.4, 0.2, 0.2, 1, p);
      return {
        outDx: -sign * os * frac * e,
        outOpacity: 1 - e,
        inDx: sign * is * frac * (1 - e),
        inOpacity: e,
        outCaptionOpacity: 1 - e,
        inCaptionOpacity: e,
      };
    }
  }
}

/** Ключевые кадры Web Animations для уходящего (`out`) или входящего (`in`) кадра галереи. */
export function galleryKeyframes(
  transition: GalleryTransition,
  phase: BuildPhase,
  span: number,
  isCaption: boolean,
): { keyframes: Keyframe[]; easing: string } | null {
  if (transition.type === "none" || transition.type === "appear") return null;
  const isIn = phase === "in";
  if (transition.type === "dissolve") {
    if (isCaption) {
      return {
        keyframes: isIn ? [{ opacity: 0 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0 }],
        easing: GALLERY_DISSOLVE_EASE,
      };
    }
    return {
      keyframes: isIn ? [{ opacity: 1 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0 }],
      easing: GALLERY_DISSOLVE_EASE,
    };
  }
  const sign = transition.direction === "left" ? 1 : -1;
  if (transition.type === "moveIn") {
    if (isCaption) {
      return {
        keyframes: isIn ? [{ opacity: 0 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0 }],
        easing: GALLERY_MOVE_EASE,
      };
    }
    const w = Math.max(0, span);
    return {
      keyframes: isIn
        ? [{ transform: `translateX(${sign * w}px)` }, { transform: "translateX(0px)" }]
        : [{ transform: "translateX(0px)" }, { transform: `translateX(${-sign * w}px)` }],
      easing: GALLERY_MOVE_EASE,
    };
  }
  // fadeAndMove
  if (isCaption) {
    return {
      keyframes: isIn ? [{ opacity: 0 }, { opacity: 1 }] : [{ opacity: 1 }, { opacity: 0 }],
      easing: GALLERY_FADE_MOVE_EASE,
    };
  }
  const dist = (Math.max(0, span) * Math.max(0, Math.min(100, transition.travelDistance))) / 100;
  return {
    keyframes: isIn
      ? [{ transform: `translateX(${sign * dist}px)`, opacity: 0 }, { transform: "translateX(0px)", opacity: 1 }]
      : [{ transform: "translateX(0px)", opacity: 1 }, { transform: `translateX(${-sign * dist}px)`, opacity: 0 }],
    easing: GALLERY_FADE_MOVE_EASE,
  };
}
