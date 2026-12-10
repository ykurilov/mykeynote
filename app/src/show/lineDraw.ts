// Анимация «Прорисовка линии» (Line Draw, как в Keynote 14.5) для живого показа и предпросмотра.
// Чистые расчёты повторяют `crates/render/src/line_draw.rs` 1:1.
import type { Acceleration } from "../bindings/Acceleration";
import type { BuildEffect } from "../bindings/BuildEffect";
import type { BuildPhase } from "../bindings/BuildPhase";
import type { LineDrawDirection } from "../bindings/LineDrawDirection";

export type LineDrawEffect = Extract<BuildEffect, { type: "lineDraw" }>;

const MOVING_END_SCALE_START = 0.3;
const MOVING_END_SCALE_SPAN = 0.2;
const STATIONARY_POP_AMOUNT = 1.3;
const STATIONARY_POP_WINDOW = 0.14;
const OBJECT_FADE_DURATION = 0.5;
const SVG_NS = "http://www.w3.org/2000/svg";

export interface HeadFrame {
  visible: boolean;
  u: number;
  forwardTangent: boolean;
  scale: number;
  opacity: number;
}

export interface LineDrawFrame {
  /** Видимые отрезки пути в долях длины `[u0, u1]`. */
  segments: [number, number][];
  startHead: HeadFrame;
  endHead: HeadFrame;
  /** Непрозрачность заливки и текста фигуры `0..1`. */
  fillOpacity: number;
}

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));

/** Кривая ускорения Keynote (`Acceleration`). */
export function applyAcceleration(t: number, acc: Acceleration): number {
  const x = clamp01(t);
  switch (acc) {
    case "none":
      return x;
    case "easeIn":
      return x * x;
    case "easeOut":
      return 1 - (1 - x) * (1 - x);
    case "easeInOut":
      return x < 0.5 ? 2 * x * x : 1 - Math.pow(-2 * x + 2, 2) * 0.5;
  }
}

function popScale(local: number): [number, number] {
  const u = clamp01(local);
  if (u <= 1e-4) return [0, 0];
  if (u >= 1 - 1e-4) return [1, 1];
  const scale =
    u < 0.55
      ? STATIONARY_POP_AMOUNT * (1 - Math.pow(1 - u / 0.55, 2))
      : STATIONARY_POP_AMOUNT + (1 - STATIONARY_POP_AMOUNT) * ((u - 0.55) / 0.45);
  return [scale, Math.min(1, u * 3)];
}

function movingScale(traveled: number): [number, number] {
  const u = clamp01(traveled);
  if (u <= 0.001) return [0, 0];
  const k = Math.min(1, u / MOVING_END_SCALE_SPAN);
  const ease = 1 - (1 - k) * (1 - k);
  const scale = MOVING_END_SCALE_START + (1 - MOVING_END_SCALE_START) * ease;
  return [scale, Math.min(1, u / 0.05)];
}

/** Рассчитать состояние объекта на кадре `t ∈ [0, 1]` «Прорисовки линии» (Keynote 14.5). */
export function lineDrawFrame(
  t: number,
  phase: BuildPhase,
  direction: LineDrawDirection,
  includeEndpoints: boolean,
  acceleration: Acceleration,
): LineDrawFrame {
  const p = applyAcceleration(t, acceleration);
  const isOut = phase === "out";

  const segments: [number, number][] = [];
  if (!isOut) {
    if (direction === "startToEnd" || direction === "clockwise") {
      if (p > 1e-4) segments.push([0, p]);
    } else if (direction === "endToStart" || direction === "counterClockwise") {
      if (p > 1e-4) segments.push([1 - p, 1]);
    } else if (p > 1e-4) {
      const half = 0.5 * p;
      segments.push([0.5 - half, 0.5 + half]);
    }
  } else {
    if (direction === "startToEnd" || direction === "clockwise") {
      if (p < 1 - 1e-4) segments.push([p, 1]);
    } else if (direction === "endToStart" || direction === "counterClockwise") {
      if (p < 1 - 1e-4) segments.push([0, 1 - p]);
    } else if (p < 1 - 1e-4) {
      const rem = 0.5 * (1 - p);
      segments.push([0, rem], [1 - rem, 1]);
    }
  }

  const tLin = clamp01(t);
  let startHead: HeadFrame;
  let endHead: HeadFrame;

  if (!isOut) {
    if (direction === "startToEnd" || direction === "clockwise") {
      const [ss, so] = popScale(tLin / STATIONARY_POP_WINDOW);
      startHead = { visible: so > 0, u: 0, forwardTangent: false, scale: ss, opacity: so };
      if (includeEndpoints) {
        const [es, eo] = movingScale(p);
        endHead = { visible: eo > 0, u: p, forwardTangent: true, scale: es, opacity: eo };
      } else {
        const [es, eo] = popScale((tLin - (1 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
        endHead = { visible: eo > 0, u: 1, forwardTangent: true, scale: es, opacity: eo };
      }
    } else if (direction === "endToStart" || direction === "counterClockwise") {
      const [es, eo] = popScale(tLin / STATIONARY_POP_WINDOW);
      endHead = { visible: eo > 0, u: 1, forwardTangent: true, scale: es, opacity: eo };
      if (includeEndpoints) {
        const [ss, so] = movingScale(p);
        startHead = { visible: so > 0, u: 1 - p, forwardTangent: false, scale: ss, opacity: so };
      } else {
        const [ss, so] = popScale((tLin - (1 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
        startHead = { visible: so > 0, u: 0, forwardTangent: false, scale: ss, opacity: so };
      }
    } else if (includeEndpoints) {
      const [s, o] = movingScale(p);
      const half = 0.5 * p;
      startHead = { visible: o > 0, u: 0.5 - half, forwardTangent: false, scale: s, opacity: o };
      endHead = { visible: o > 0, u: 0.5 + half, forwardTangent: true, scale: s, opacity: o };
    } else {
      const [s, o] = popScale((tLin - (1 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
      startHead = { visible: o > 0, u: 0, forwardTangent: false, scale: s, opacity: o };
      endHead = { visible: o > 0, u: 1, forwardTangent: true, scale: s, opacity: o };
    }
  } else {
    if (direction === "startToEnd" || direction === "clockwise") {
      if (includeEndpoints) {
        const [ss, so] = movingScale(1 - p);
        startHead = { visible: so > 0, u: p, forwardTangent: false, scale: ss, opacity: so };
      } else {
        const [ss, so] = popScale(1 - tLin / STATIONARY_POP_WINDOW);
        startHead = { visible: so > 0, u: 0, forwardTangent: false, scale: ss, opacity: so };
      }
      const [es, eo] = popScale(1 - (tLin - (1 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
      endHead = { visible: eo > 0, u: 1, forwardTangent: true, scale: es, opacity: eo };
    } else if (direction === "endToStart" || direction === "counterClockwise") {
      if (includeEndpoints) {
        const [es, eo] = movingScale(1 - p);
        endHead = { visible: eo > 0, u: 1 - p, forwardTangent: true, scale: es, opacity: eo };
      } else {
        const [es, eo] = popScale(1 - tLin / STATIONARY_POP_WINDOW);
        endHead = { visible: eo > 0, u: 1, forwardTangent: true, scale: es, opacity: eo };
      }
      const [ss, so] = popScale(1 - (tLin - (1 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
      startHead = { visible: so > 0, u: 0, forwardTangent: false, scale: ss, opacity: so };
    } else {
      const [s, o] = popScale(1 - (tLin - (1 - STATIONARY_POP_WINDOW)) / STATIONARY_POP_WINDOW);
      startHead = { visible: o > 0, u: 0, forwardTangent: false, scale: s, opacity: o };
      endHead = { visible: o > 0, u: 1, forwardTangent: true, scale: s, opacity: o };
    }
  }

  const fillOpacity = !isOut
    ? clamp01((p - (1 - OBJECT_FADE_DURATION)) / OBJECT_FADE_DURATION)
    : clamp01(1 - p / OBJECT_FADE_DURATION);

  return { segments, startHead, endHead, fillOpacity };
}

interface ParsedTip {
  x: number;
  y: number;
  angleDeg: number;
}

function parseTip(el: SVGGElement): ParsedTip | null {
  const raw = el.getAttribute("data-ld-tip");
  if (!raw) return null;
  const parts = raw.split(",").map(Number);
  if (parts.length !== 3 || parts.some((v) => !Number.isFinite(v))) return null;
  return { x: parts[0], y: parts[1], angleDeg: parts[2] };
}

function samplePath(path: SVGPathElement, totalLen: number, u: number): { x: number; y: number; tangentDeg: number } | null {
  if (totalLen <= 0.01) return null;
  try {
    const d = clamp01(u) * totalLen;
    const eps = Math.max(0.5, totalLen * 0.002);
    const p = path.getPointAtLength(d);
    const p0 = path.getPointAtLength(Math.max(0, d - eps));
    const p1 = path.getPointAtLength(Math.min(totalLen, d + eps));
    const dx = p1.x - p0.x;
    const dy = p1.y - p0.y;
    const tangentDeg = Math.hypot(dx, dy) > 1e-4 ? (Math.atan2(dy, dx) * 180) / Math.PI : 0;
    return { x: p.x, y: p.y, tangentDeg };
  } catch {
    return null;
  }
}

function applyStrokeSegments(path: SVGPathElement, totalLen: number, segments: [number, number][]): void {
  if (totalLen <= 0.01 || segments.length === 0) {
    path.style.visibility = "hidden";
    return;
  }
  if (segments.length === 1) {
    const [u0, u1] = segments[0];
    const segLen = (u1 - u0) * totalLen;
    if (segLen <= 0.05) {
      path.style.visibility = "hidden";
      return;
    }
    path.style.visibility = "";
    path.style.strokeDasharray = `${segLen} ${totalLen + 2}`;
    path.style.strokeDashoffset = `${-u0 * totalLen}`;
    return;
  }
  // Два отрезка: разборка «От середины к концам» — [0, rem] и [1 - rem, 1].
  const [[a0, a1], [b0, b1]] = segments;
  const dash1 = Math.max(0, (a1 - a0) * totalLen);
  const gap1 = Math.max(0, (b0 - a1) * totalLen);
  const dash2 = Math.max(0, (b1 - b0) * totalLen);
  if (dash1 <= 0.05 && dash2 <= 0.05) {
    path.style.visibility = "hidden";
    return;
  }
  path.style.visibility = "";
  path.style.strokeDasharray = `${dash1} ${gap1} ${dash2} ${totalLen + 2}`;
  path.style.strokeDashoffset = `${-a0 * totalLen}`;
}

function applyHead(
  el: SVGGElement,
  tip: ParsedTip | null,
  origTransform: string | null,
  head: HeadFrame,
  masterPath: SVGPathElement | undefined,
  masterLen: number,
): void {
  if (!head.visible || head.opacity <= 1e-4 || head.scale <= 1e-4) {
    el.style.visibility = "hidden";
    el.style.opacity = "0";
    return;
  }
  el.style.visibility = "";
  el.style.opacity = String(head.opacity);
  if (!tip) return;
  const sample = masterPath ? samplePath(masterPath, masterLen, head.u) : null;
  const tx = sample ? sample.x : tip.x;
  const ty = sample ? sample.y : tip.y;
  const targetAngle = sample ? (head.forwardTangent ? sample.tangentDeg : sample.tangentDeg + 180) : tip.angleDeg;
  const dAngle = targetAngle - tip.angleDeg;
  const localTf = `translate(${tx} ${ty}) rotate(${dAngle}) scale(${head.scale}) translate(${-tip.x} ${-tip.y})`;
  el.setAttribute("transform", origTransform ? `${origTransform} ${localTf}` : localTf);
}

/**
 * Проиграть «Прорисовку линии» на SVG-обёртке объекта `el` через `requestAnimationFrame`.
 * По завершении (или досрочном `finish`) восстанавливает все временные стили и удаляет временный контур.
 */
export function playLineDraw(
  el: SVGElement,
  effect: LineDrawEffect,
  phase: BuildPhase,
  durationMs: number,
  delayMs: number,
  register: (finish: () => void) => void,
  unregister: (finish: () => void) => void,
): Promise<void> {
  if (durationMs <= 0) return Promise.resolve();

  const strokeGroups = Array.from(el.querySelectorAll<SVGGElement>('[data-ld-part="stroke"]'));
  const fillGroups = Array.from(el.querySelectorAll<SVGGElement>('[data-ld-part="fill"]'));
  const textGroups = Array.from(el.querySelectorAll<SVGGElement>('[data-ld-part="text"]'));
  const headStarts = Array.from(el.querySelectorAll<SVGGElement>('[data-ld-part="head-start"]'));
  const headEnds = Array.from(el.querySelectorAll<SVGGElement>('[data-ld-part="head-end"]'));

  const strokePaths = strokeGroups.flatMap((g) => Array.from(g.querySelectorAll<SVGPathElement>("path")));
  const tempGroups: SVGGElement[] = [];

  // Замкнутая фигура с заливкой без собственной обводки: временный контур цветом заливки (как в Keynote 14.5).
  if (strokePaths.length === 0 && fillGroups.length > 0) {
    for (const fg of fillGroups) {
      const fillPaths = Array.from(fg.querySelectorAll<SVGPathElement>("path"));
      if (fillPaths.length === 0) continue;
      const tempG = document.createElementNS(SVG_NS, "g");
      tempG.setAttribute("data-ld-temp-outline", "");
      for (const fp of fillPaths) {
        const clone = document.createElementNS(SVG_NS, "path");
        const d = fp.getAttribute("d");
        if (d) clone.setAttribute("d", d);
        const rawFill = fp.getAttribute("fill") ?? "";
        const strokeCol = rawFill && rawFill !== "none" && !rawFill.startsWith("url(") ? rawFill : "#007aff";
        clone.setAttribute("fill", "none");
        clone.setAttribute("stroke", strokeCol);
        clone.setAttribute("stroke-width", "2");
        clone.setAttribute("stroke-linejoin", "round");
        tempG.appendChild(clone);
        strokePaths.push(clone);
      }
      fg.parentNode?.insertBefore(tempG, fg.nextSibling);
      tempGroups.push(tempG);
    }
  }

  const savedPaths = strokePaths.map((p) => {
    let len = 0;
    try {
      len = p.getTotalLength();
    } catch {
      len = 0;
    }
    return {
      el: p,
      len,
      dasharray: p.style.strokeDasharray,
      dashoffset: p.style.strokeDashoffset,
      visibility: p.style.visibility,
    };
  });

  const savedFills = [...fillGroups, ...textGroups].map((g) => ({
    el: g,
    opacity: g.style.opacity,
  }));

  const savedHeads = [...headStarts, ...headEnds].map((g) => ({
    el: g,
    isStart: g.getAttribute("data-ld-part") === "head-start",
    tip: parseTip(g),
    transform: g.getAttribute("transform"),
    opacity: g.style.opacity,
    visibility: g.style.visibility,
  }));

  const master = savedPaths[0];

  const render = (t: number) => {
    const f = lineDrawFrame(t, phase, effect.direction, effect.includeEndpoints, effect.acceleration);
    for (const sp of savedPaths) {
      applyStrokeSegments(sp.el, sp.len, f.segments);
    }
    for (const fg of savedFills) {
      fg.el.style.opacity = String(f.fillOpacity);
    }
    for (const h of savedHeads) {
      applyHead(h.el, h.tip, h.transform, h.isStart ? f.startHead : f.endHead, master?.el, master?.len ?? 0);
    }
  };

  return new Promise<void>((resolve) => {
    const began = performance.now();
    let raf = 0;
    let done = false;

    const finish = () => {
      if (done) return;
      done = true;
      cancelAnimationFrame(raf);
      unregister(finish);
      for (const sp of savedPaths) {
        sp.el.style.strokeDasharray = sp.dasharray;
        sp.el.style.strokeDashoffset = sp.dashoffset;
        sp.el.style.visibility = sp.visibility;
      }
      for (const fg of savedFills) {
        fg.el.style.opacity = fg.opacity;
      }
      for (const h of savedHeads) {
        if (h.transform === null) h.el.removeAttribute("transform");
        else h.el.setAttribute("transform", h.transform);
        h.el.style.opacity = h.opacity;
        h.el.style.visibility = h.visibility;
      }
      for (const tg of tempGroups) tg.remove();
      resolve();
    };

    const tick = (now: number) => {
      const elapsed = now - began;
      if (elapsed < delayMs) {
        render(0);
        raf = requestAnimationFrame(tick);
        return;
      }
      const t = (elapsed - delayMs) / durationMs;
      if (t >= 1) {
        finish();
        return;
      }
      render(t);
      raf = requestAnimationFrame(tick);
    };

    register(finish);
    render(0);
    raf = requestAnimationFrame(tick);
  });
}
