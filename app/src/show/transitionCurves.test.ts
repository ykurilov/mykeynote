import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

import {
  BLINDS_BEVEL,
  BLINDS_IN_LIGHT,
  BLINDS_PRISM_ANGLE,
  CLOTHESLINE_IN,
  CLOTHESLINE_OUT,
  DOORS_INCOMING,
  DOORS_SWING,
  FADE_MOVE_IN_OPACITY,
  FADE_MOVE_OUT_OPACITY,
  FADE_MOVE_SHIFT,
  FALL_ANGLE,
  FLOP_BACK_FAR,
  FLOP_BACK_HINGE,
  FLOP_FACE_FAR,
  FLOP_FACE_HINGE,
  FLOP_FACE_MID,
  FLOP_SHADOW_DARK,
  FLOP_SHADOW_END,
  FLOP_SHADOW_STRENGTH,
  FLOP_TURN,
  GRID_SCALE_PTS,
  GRID_SEAM,
  GRID_SHIFT_PTS,
  smoothCurve,
  SWITCH_KEYNOTE,
  TWIRL_LIGHT,
  TWIRL_LIGHT_MIRROR, TWIRL_SHOW_TURN,
  TWIRL_SCALE,
  TWIRL_TURN,
  transitionFrames,
  twistAngle,
  twistTiming,
} from "./effects";
import { DROPLET_NEW_DIM_CORE, DROPLET_NEW_DIM_LIGHT, DROPLET_NEW_DIM_MIX, DROPLET_ARC_END, DROPLET_ARC_FADE, DROPLET_ARC_IN, DROPLET_ARC_MIX, DROPLET_ARC_OUT, DROPLET_HALO_R, DROPLET_HALO_DARK, DROPLET_HALO_WIDTH, DROPLET_BALL_R, DROPLET_BALL_A, DROPLET_BALL_B, DROPLET_BALL_MIX, DROPLET_BALL_SQUASH_Y, DROPLET_BALL_OVAL,
  DROPLET_BALL_EDGE, DROPLET_BALL_GLOW, DROPLET_BALL_TOP, DROPLET_AMP, DROPLET_CRESCENT_MIX, DROPLET_CRESCENT_OUTER, DROPLET_CRESCENT_WIDTH, DROPLET_EARLY_GAP, DROPLET_EARLY_LINE, DROPLET_EARLY_MIX, DROPLET_EARLY_R1, DROPLET_NO_PULL, DROPLET_EARLY_RING, DROPLET_GLINT, DROPLET_GLINT_DOWN, DROPLET_LENS, DROPLET_SHIFT_BEYOND, DROPLET_SHIFT_CORE, DROPLET_SHIFT_X, DROPLET_SHIFT_Y, dropletField, DROPLET_OUTER_SLOPE_POWER, DROPLET_ROUND, DROPLET_SLOPE_POWER, DROPLET_TAIL, DROPLET_TAIL_GROW_FROM, DROPLET_UP } from "./glFlat";
import { COLOR_PLANES_ANGLE, COLOR_PLANES_FOCAL, COLOR_PLANES_SEP, COLOR_PLANES_Z, DOOR_TURN, FLOP_EARLY_LIFT, FLOP_FLEX, MOSAIC_CFG, mosaicTileJitter, REFLECTION_BACK, REFLECTION_TURN, FLOP_PHASE, SWOOSH, SWOOSH_PHASE } from "./glScenes";
import { MAGIC_MOVE_BEZIER, MAGIC_MOVE_EASE, unmatchedAppear, unmatchedVanish } from "./magicMove";

interface CurvesFixture {
  magicMoveKeynote145: { bezier: number[]; easePoints: [number, number][]; unmatchedVanishEnd: number; unmatchedAppearStart: number; unmatchedVanishPoints: [number, number][]; unmatchedAppearPoints: [number, number][] };
  zoomUpBounce: [number, number][];
  zoomInBounce: [number, number][];
  turnBounce: [number, number][];
  flipBounce: [number, number][];
  swingAngles: [number, number][];
  dropYPct: [number, number][];
  fallAngle: [number, number][];
  fadeMoveShiftKeynote: [number, number][];
  fadeMoveOutOpacityKeynote: [number, number][];
  fadeMoveInOpacityKeynote: [number, number][];
  blindsPrismAngle: [number, number][];
  blindsInLight: [number, number][];
  blindsBevel: [number, number][];
  dropletSlopePower: number;
  dropletUp: [number, number][];
  dropletOuterSlopePower: [number, number][];
  dropletTail: [number, number][];
  dropletTailGrowFrom: number;
  dropletLens: [number, number][];
  dropletRound: [number, number][];
  dropletAmp: [number, number][];
  dropletGlint: [number, number][];
  dropletGlintDown: [number, number][];
  dropletShiftCore: number;
  dropletShiftBeyond: number;
  dropletShiftX: number;
  dropletShiftY: number;
  /** [t, x, y, старый x, старый y, новый x, новый y] на 1920×1080, px. */
  dropletProbes: number[][];
  dropletNoPull: [number, number][];
  dropletEarlyR1: [number, number, number];
  dropletEarlyGap: [number, number][];
  dropletEarlyMix: [number, number][];
  dropletEarlyRing: number;
  dropletEarlyLine: number;
  dropletCrescentOuter: [number, number][];
  dropletCrescentWidth: number;
  dropletCrescentMix: [number, number][];
  dropletShadeProbes: number[][];
  dropletHaloR: [number, number][];
  dropletHaloDark: [number, number][];
  dropletHaloWidth: [number, number][];
  dropletArcIn: [number, number][];
  dropletArcOut: [number, number][];
  dropletArcEnd: [number, number][];
  dropletArcMix: [number, number][];
  dropletArcFade: number;
  dropletNewDimMix: [number, number][];
  dropletNewDimCore: [number, number];
  dropletNewDimLight: [number, number];
  dropletNewShareProbes: number[][];
  dropletBallR: [number, number][];
  dropletBallA: [number, number][];
  dropletBallB: [number, number][];
  dropletBallMix: [number, number][];
  dropletBallSquashY: number;
  dropletBallOval: number;
  dropletBallEdge: number;
  dropletBallGlow: [number, number][];
  dropletBallTop: [number, number][];
  gridScale: [number, number][];
  gridShift: [number, number][];
  gridSeam: number;
  doorsSwing: [number, number, number][];
  doorsIncoming: [number, number, number][];
  clotheslineOutKeynote: [number, number, number][];
  clotheslineInKeynote: [number, number, number][];
  switchKeynote: [number, number, number, number, number][];
  twirlTurn: [number, number][];
  twirlShowTurn: [number, number][];
  twirlScale: [number, number][];
  twirlLight: [number, number][];
  twirlLightMirror: number;
  midpointsAtHalf: {
    swingDeg: number;
    cubeLinearDeg: number;
    cubeBounceDeg: number;
    twistTilt33Right: { x0: number; x05: number; x1: number };
  };
  k108: {
    reflectionTurn: [number, number][];
    reflectionBack: [number, number][];
    doorTurnBounce: [number, number][];
    doorTurnCalm: [number, number][];
    flopTurn: [number, number][];
    flopEarlyLift: [number, number][];
    flopFlex: { yFront: number; zFront: number; zBack: number };
    flopFaceHinge: [number, number][];
    flopFaceMid: [number, number][];
    flopFaceFar: [number, number][];
    flopBackHinge: [number, number][];
    flopBackFar: [number, number][];
    flopShadowDark: [number, number][];
    flopShadowEnd: [number, number][];
    flopShadowStrength: [number, number][];
    swooshX: [number, number][];
    swooshY: [number, number][];
    swooshScaleKeynote: [number, number][];
  };
  k108MovieWarp: {
    reflection: [number, number][];
    door: [number, number][];
    swoosh: [number, number][];
    flop: [number, number][];
  };
  mosaic: {
    cols: number;
    rows: number;
    focal: number;
    startOffset: number;
    waveSpan: number;
    jitterSpan: number;
    tileDur: number;
    linearMix: number;
    shadeAmp: number;
    jitterProbes: [number, number, number][];
  };
  colorPlanes: {
    focal: number;
    angle: [number, number][];
    z: [number, number][];
    sep: [number, number][];
  };
}

const fixturePath = resolve(import.meta.dirname, "../../../crates/interop/tests/fixtures/transition_curves.json");
const fixture: CurvesFixture = JSON.parse(readFileSync(fixturePath, "utf8"));

const tr = (effect: Parameters<typeof transitionFrames>[0]["effect"]) => ({
  effect,
  durationMs: 1000,
  trigger: { type: "onClick" as const },
});

const parseNumber = (s: unknown, re: RegExp): number => {
  const m = String(s ?? "").match(re);
  if (!m) throw new Error(`Cannot parse ${re} from ${String(s)}`);
  return Number(m[1]);
};

const evalLinear = (pts: [number, number][], x: number): number => {
  if (x <= pts[0][0]) return pts[0][1];
  for (let i = 0; i < pts.length - 1; i++) {
    const [t0, v0] = pts[i];
    const [t1, v1] = pts[i + 1];
    if (x <= t1) return v0 + (v1 - v0) * ((x - t0) / (t1 - t0));
  }
  return pts[pts.length - 1][1];
};

// Примечание: Drop в экспорте фильма сознательно совпадает с показом (effects.ts) — с Keynote 14.5 его ещё не сверяли.
describe("общий эталон кривых переходов (effects.ts ↔ movie/transitions.rs)", () => {
  it("таблицы «Падения», «Выцветания и перемещения» (K116), «Жалюзи», «Дверей» и «Бельевой верёвки» (G1) — те же, что у фильма", () => {
    expect(FALL_ANGLE).toEqual(fixture.fallAngle);
    expect(FADE_MOVE_SHIFT).toEqual(fixture.fadeMoveShiftKeynote);
    expect(FADE_MOVE_OUT_OPACITY).toEqual(fixture.fadeMoveOutOpacityKeynote);
    expect(FADE_MOVE_IN_OPACITY).toEqual(fixture.fadeMoveInOpacityKeynote);
    expect(BLINDS_PRISM_ANGLE).toEqual(fixture.blindsPrismAngle);
    expect(BLINDS_IN_LIGHT).toEqual(fixture.blindsInLight);
    expect(BLINDS_BEVEL).toEqual(fixture.blindsBevel);
    expect(DROPLET_SLOPE_POWER).toBe(fixture.dropletSlopePower);
    expect(DROPLET_UP).toEqual(fixture.dropletUp);
    expect(DROPLET_OUTER_SLOPE_POWER).toEqual(fixture.dropletOuterSlopePower);
    expect(DROPLET_TAIL).toEqual(fixture.dropletTail);
    expect(DROPLET_TAIL_GROW_FROM).toBe(fixture.dropletTailGrowFrom);
    expect(DROPLET_LENS).toEqual(fixture.dropletLens);
    expect(DROPLET_ROUND).toEqual(fixture.dropletRound);
    expect(DROPLET_AMP).toEqual(fixture.dropletAmp);
    expect(DROPLET_GLINT).toEqual(fixture.dropletGlint);
    expect(DROPLET_GLINT_DOWN).toEqual(fixture.dropletGlintDown);
    expect(DROPLET_SHIFT_CORE).toBe(fixture.dropletShiftCore);
    expect(DROPLET_SHIFT_BEYOND).toBe(fixture.dropletShiftBeyond);
    expect(DROPLET_SHIFT_X).toBe(fixture.dropletShiftX);
    expect(DROPLET_SHIFT_Y).toBe(fixture.dropletShiftY);
  });

  it("«Капля»: показ берёт картинку из тех же точек, что фильм (опорные точки dropletProbes)", () => {
    for (const [t, x, y, oldX, oldY, newX, newY] of fixture.dropletProbes) {
      const p = dropletField(t, { width: 1920, height: 1080 }).at(x, y);
      expect(Math.abs(p.u * 1920 - oldX), `старый x, t=${t} (${x}, ${y})`).toBeLessThan(0.05);
      expect(Math.abs(p.v * 1080 - oldY), `старый y, t=${t} (${x}, ${y})`).toBeLessThan(0.05);
      expect(Math.abs(p.inU * 1920 - newX), `новый x, t=${t} (${x}, ${y})`).toBeLessThan(0.05);
      expect(Math.abs(p.inV * 1080 - newY), `новый y, t=${t} (${x}, ${y})`).toBeLessThan(0.05);
    }
    expect(DROPLET_NO_PULL).toEqual(fixture.dropletNoPull);
    // Ранние кольца и чёрный серп (K101 на 5–20 %): та же тень и тот же блик, что у фильма.
    expect([DROPLET_EARLY_R1.at, DROPLET_EARLY_R1.r, DROPLET_EARLY_R1.speed]).toEqual(fixture.dropletEarlyR1);
    expect(DROPLET_EARLY_GAP).toEqual(fixture.dropletEarlyGap);
    expect(DROPLET_EARLY_MIX).toEqual(fixture.dropletEarlyMix);
    expect(DROPLET_EARLY_RING).toBe(fixture.dropletEarlyRing);
    expect(DROPLET_EARLY_LINE).toBe(fixture.dropletEarlyLine);
    expect(DROPLET_CRESCENT_OUTER).toEqual(fixture.dropletCrescentOuter);
    expect(DROPLET_CRESCENT_WIDTH).toBe(fixture.dropletCrescentWidth);
    expect(DROPLET_CRESCENT_MIX).toEqual(fixture.dropletCrescentMix);
    // Ореол на 0–12 % и шар на 12–28 % — те же таблицы, что у фильма.
    expect(DROPLET_HALO_R).toEqual(fixture.dropletHaloR);
    expect(DROPLET_HALO_DARK).toEqual(fixture.dropletHaloDark);
    expect(DROPLET_HALO_WIDTH).toEqual(fixture.dropletHaloWidth);
    expect(DROPLET_ARC_IN).toEqual(fixture.dropletArcIn);
    expect(DROPLET_ARC_OUT).toEqual(fixture.dropletArcOut);
    expect(DROPLET_ARC_END).toEqual(fixture.dropletArcEnd);
    expect(DROPLET_ARC_MIX).toEqual(fixture.dropletArcMix);
    expect(DROPLET_ARC_FADE).toBe(fixture.dropletArcFade);
    // Доля нового слайда над серединой на 3–15 % — та же, что у фильма.
    expect(DROPLET_NEW_DIM_MIX).toEqual(fixture.dropletNewDimMix);
    expect(DROPLET_NEW_DIM_CORE).toEqual(fixture.dropletNewDimCore);
    expect(DROPLET_NEW_DIM_LIGHT).toEqual(fixture.dropletNewDimLight);
    for (const [t, x, y, share] of fixture.dropletNewShareProbes) {
      const p = dropletField(t, { width: 1920, height: 1080 }).at(x, y);
      expect(Math.abs(p.inShare - share), `доля нового, t=${t} (${x}, ${y})`).toBeLessThan(1e-4);
    }
    expect(DROPLET_BALL_R).toEqual(fixture.dropletBallR);
    expect(DROPLET_BALL_A).toEqual(fixture.dropletBallA);
    expect(DROPLET_BALL_B).toEqual(fixture.dropletBallB);
    expect(DROPLET_BALL_MIX).toEqual(fixture.dropletBallMix);
    expect(DROPLET_BALL_SQUASH_Y).toBe(fixture.dropletBallSquashY);
    expect(DROPLET_BALL_OVAL).toBe(fixture.dropletBallOval);
    expect(DROPLET_BALL_EDGE).toBe(fixture.dropletBallEdge);
    expect(DROPLET_BALL_GLOW).toEqual(fixture.dropletBallGlow);
    expect(DROPLET_BALL_TOP).toEqual(fixture.dropletBallTop);
    for (const [t, x, y, shade, white] of fixture.dropletShadeProbes) {
      const p = dropletField(t, { width: 1920, height: 1080 }).at(x, y);
      expect(Math.abs(p.shade - shade), `тень, t=${t} (${x}, ${y})`).toBeLessThan(1e-4);
      expect(Math.abs(p.white - white), `блик, t=${t} (${x}, ${y})`).toBeLessThan(1e-4);
    }
    expect(GRID_SCALE_PTS).toEqual(fixture.gridScale);
    expect(GRID_SHIFT_PTS).toEqual(fixture.gridShift);
    expect(GRID_SEAM).toBe(fixture.gridSeam);
    expect(DOORS_SWING).toEqual(fixture.doorsSwing);
    expect(DOORS_INCOMING).toEqual(fixture.doorsIncoming);
    expect(CLOTHESLINE_OUT).toEqual(fixture.clotheslineOutKeynote);
    expect(CLOTHESLINE_IN).toEqual(fixture.clotheslineInKeynote);
    expect(SWITCH_KEYNOTE).toEqual(fixture.switchKeynote);
    expect([TWIRL_TURN, TWIRL_SCALE, TWIRL_LIGHT]).toEqual([fixture.twirlTurn, fixture.twirlScale, fixture.twirlLight]);
    expect(TWIRL_LIGHT_MIRROR).toBe(fixture.twirlLightMirror);
    expect(TWIRL_SHOW_TURN).toEqual(fixture.twirlShowTurn);
  });

  it("Zoom с отскоком совпадает с JSON-эталоном", () => {
    const up = transitionFrames(tr({ type: "zoom", motion: "up", bounce: true }));
    expect(up.incoming.map((k) => [k.offset, parseNumber(k.transform, /scale\(([-\d.]+)\)/)])).toEqual(fixture.zoomUpBounce);

    const zIn = transitionFrames(tr({ type: "zoom", motion: "in", bounce: true }));
    expect(zIn.incoming.map((k) => [k.offset, parseNumber(k.transform, /scale\(([-\d.]+)\)/)])).toEqual(fixture.zoomInBounce);
  });

  it("Cube, Flip, Swing и Drop совпадают с JSON-эталоном и серединой при t=0.5", () => {
    const cubeBounce = transitionFrames(tr({ type: "cube", direction: "right", bounce: true }));
    const turnPts = cubeBounce.outgoing.map((k) => [k.offset ?? 0, parseNumber(k.transform, /rotateY\(([-\d.]+)deg\)/)] as [number, number]);
    expect(turnPts).toEqual(fixture.turnBounce);
    expect(evalLinear(turnPts, 0.5)).toBeCloseTo(fixture.midpointsAtHalf.cubeBounceDeg, 4);

    const cubeLinear = transitionFrames(tr({ type: "cube", direction: "right", bounce: false }));
    const linPts: [number, number][] = [
      [0, parseNumber(cubeLinear.outgoing[0].transform, /rotateY\(([-\d.]+)deg\)/)],
      [1, parseNumber(cubeLinear.outgoing[1].transform, /rotateY\(([-\d.]+)deg\)/)],
    ];
    expect(evalLinear(linPts, 0.5)).toBeCloseTo(fixture.midpointsAtHalf.cubeLinearDeg, 4);

    const flipBounce = transitionFrames(tr({ type: "flip", direction: "right", bounce: true }));
    const flipPts = flipBounce.incoming
      .slice(1)
      .map((k) => [k.offset ?? 0, parseNumber(k.transform, /rotateY\(([-\d.]+)deg\)/)] as [number, number]);
    expect(flipPts).toEqual(fixture.flipBounce);

    const swing = transitionFrames(tr({ type: "swing" }));
    const swingPts = swing.incoming.map((k) => [k.offset ?? 0, parseNumber(k.transform, /rotateX\(([-\d.]+)deg\)/)] as [number, number]);
    expect(swingPts).toEqual(fixture.swingAngles);
    expect(evalLinear(swingPts, 0.5)).toBeCloseTo(fixture.midpointsAtHalf.swingDeg, 4);

    const drop = transitionFrames(tr({ type: "drop" }));
    const dropPts = drop.incoming.map((k) => [k.offset ?? 0, parseNumber(k.transform, /translate\(0%, ([-\d.]+)%\)/)] as [number, number]);
    expect(dropPts).toEqual(fixture.dropYPct);
  });

  it("Twist при t=0.5 (tilt=3.3, right) совпадает с JSON-эталоном", () => {
    const timing = twistTiming(3.3);
    expect(twistAngle(0.0, 0.5, "right", timing)).toBeCloseTo(fixture.midpointsAtHalf.twistTilt33Right.x0, 4);
    expect(twistAngle(0.5, 0.5, "right", timing)).toBeCloseTo(fixture.midpointsAtHalf.twistTilt33Right.x05, 4);
    expect(twistAngle(1.0, 0.5, "right", timing)).toBeCloseTo(fixture.midpointsAtHalf.twistTilt33Right.x1, 4);
  });

  it("Clothesline: все направления кроме right идут одинаково (dx=-1)", () => {
    const parseHang = (k: Keyframe): [number, number, number] => [
      Number(k.offset ?? 0),
      Math.round(parseNumber(k.transform, /translate\(([-\d.]+)%,/) * 1e6) / 1e6,
      Math.round(parseNumber(k.transform, /rotate\(([-\d.]+)deg\)/) * 1e6) / 1e6,
    ];
    const right = transitionFrames(tr({ type: "clothesline", direction: "right" }));
    const left = transitionFrames(tr({ type: "clothesline", direction: "left" }));
    const up = transitionFrames(tr({ type: "clothesline", direction: "up" }));
    const down = transitionFrames(tr({ type: "clothesline", direction: "down" }));
    expect(up).toEqual(left);
    expect(down).toEqual(left);
    expect(left.outgoing.map(parseHang)).not.toEqual(right.outgoing.map(parseHang));
  });

  it("K108: кривые glScenes.ts и effects.ts совпадают с разделом k108 в transition_curves.json", () => {
    const check = (fn: (t: number) => number, expected: [number, number][]) => {
      for (const [t, val] of expected) {
        expect(fn(t)).toBeCloseTo(val, 2);
      }
    };
    const k = fixture.k108;
    check(REFLECTION_TURN, k.reflectionTurn);
    check(REFLECTION_BACK, k.reflectionBack);
    check(DOOR_TURN.bounce, k.doorTurnBounce);
    check(DOOR_TURN.calm, k.doorTurnCalm);
    check(SWOOSH.x, k.swooshX);
    check(SWOOSH.y, k.swooshY);
    // Масштаб «Со свистом» в показе — по записи Keynote; таблица фильма (swooshScale) — калибровка G1 по kn_k108.mov.
    check(SWOOSH.scale, k.swooshScaleKeynote);
    // Фаза «Со свистом» показа — та же калибровка, что у фильма.
    check(SWOOSH_PHASE, fixture.k108MovieWarp.swoosh);
    check(FLOP_PHASE, fixture.k108MovieWarp.flop);
    check(FLOP_TURN, k.flopTurn);
    check(FLOP_FACE_HINGE, k.flopFaceHinge);
    check(FLOP_FACE_MID, k.flopFaceMid);
    check(FLOP_FACE_FAR, k.flopFaceFar);
    check(FLOP_BACK_HINGE, k.flopBackHinge);
    check(FLOP_BACK_FAR, k.flopBackFar);
    check(FLOP_SHADOW_DARK, k.flopShadowDark);
    check(FLOP_SHADOW_END, k.flopShadowEnd);
    check(FLOP_SHADOW_STRENGTH, k.flopShadowStrength);

    // Ранний подъём и прогиб створки — общие у показа (glScenes.flopScene) и фильма (k108.rs).
    check(FLOP_EARLY_LIFT, k.flopEarlyLift);
    expect(FLOP_EARLY_LIFT(0.3)).toBeCloseTo(7.5, 6);
    expect(FLOP_FLEX).toEqual(k.flopFlex);
  });

  it("K108: калибровка фазы фильма k108MovieWarp монотонна на [0..1] с точными концами", () => {
    const w = fixture.k108MovieWarp;
    for (const pts of [w.reflection, w.door, w.swoosh, w.flop]) {
      const fn = smoothCurve(pts);
      expect(fn(0)).toBeCloseTo(0, 6);
      expect(fn(1)).toBeCloseTo(1, 6);
      let prev = -1;
      for (let step = 0; step <= 100; step++) {
        const v = fn(step / 100);
        expect(v).toBeGreaterThanOrEqual(prev - 1e-6);
        expect(v).toBeLessThanOrEqual(1 + 1e-6);
        prev = v;
      }
    }
  });
});

/** Значение кривой Безье `cubic-bezier(x1, y1, x2, y2)` в точке x (бисекция по x). */
function bezierAt([x1, y1, x2, y2]: number[], x: number): number {
  const at = (a: number, b: number, s: number) => 3 * a * s * (1 - s) ** 2 + 3 * b * s * s * (1 - s) + s ** 3;
  let lo = 0, hi = 1;
  for (let i = 0; i < 60; i++) { const mid = (lo + hi) / 2; if (at(x1, x2, mid) < x) lo = mid; else hi = mid; }
  return at(y1, y2, (lo + hi) / 2);
}
/** Непрозрачность по ключевым кадрам: у отрезка своя плавность (`easing` у начального кадра) или линейная. */
function opacityAt(frames: Keyframe[], t: number): number {
  const ks = frames.map((k, i) => ({ at: k.offset ?? (i === 0 ? 0 : 1), v: Number(k.opacity), e: k.easing }));
  for (let i = 1; i < ks.length; i++) {
    const [a, b] = [ks[i - 1], ks[i]];
    if (t > b.at) continue;
    const s = b.at > a.at ? (t - a.at) / (b.at - a.at) : 1;
    const m = /cubic-bezier\(([^)]+)\)/.exec(a.e ?? "");
    return a.v + (b.v - a.v) * (m ? bezierAt(m[1].split(",").map(Number), s) : s);
  }
  return ks[ks.length - 1].v;
}

describe("«Волшебный сдвиг» в показе — по эталону Keynote 14.5, как в фильме (magicMoveKeynote145)", () => {
  const ref = fixture.magicMoveKeynote145;
  it("ход общих объектов — ease-in-out Keynote", () => {
    expect(MAGIC_MOVE_BEZIER).toEqual(ref.bezier);
    expect(MAGIC_MOVE_EASE).toBe(`cubic-bezier(${ref.bezier.join(", ")})`);
    for (const [t, v] of ref.easePoints) expect(bezierAt(MAGIC_MOVE_BEZIER, t)).toBeCloseTo(v, 3);
  });
  it("старое без пары гаснет за первую треть, новое проявляется в последнюю — точки эталона", () => {
    const vanish = unmatchedVanish(true)!, appear = unmatchedAppear(true);
    expect(vanish.easing).toBe("linear");
    expect(appear.easing).toBe("linear");
    for (const [t, v] of ref.unmatchedVanishPoints) expect(opacityAt(vanish.keyframes, t)).toBeCloseTo(v, 2);
    for (const [t, v] of ref.unmatchedAppearPoints) expect(opacityAt(appear.keyframes, t)).toBeCloseTo(v, 2);
  });
});

describe("«Мозаика» и «Цветовые плоскости» — общие параметры с фильмом в transition_curves.json", () => {
  it("параметры «Мозаики» совпадают с эталоном", () => {
    const m = fixture.mosaic;
    expect(MOSAIC_CFG).toEqual({
      cols: m.cols,
      rows: m.rows,
      focal: m.focal,
      startOffset: m.startOffset,
      waveSpan: m.waveSpan,
      jitterSpan: m.jitterSpan,
      tileDur: m.tileDur,
      linearMix: m.linearMix,
      shadeAmp: m.shadeAmp,
    });
    for (const [col, row, expected] of m.jitterProbes) {
      expect(mosaicTileJitter(col, row)).toBeCloseTo(expected, 6);
    }
  });

  it("кривые «Цветовых плоскостей» совпадают с эталоном", () => {
    const cp = fixture.colorPlanes;
    expect(COLOR_PLANES_FOCAL).toBeCloseTo(cp.focal, 6);
    for (const [t, v] of cp.angle) expect(COLOR_PLANES_ANGLE(t)).toBeCloseTo(v, 2);
    for (const [t, v] of cp.z) expect(COLOR_PLANES_Z(t)).toBeCloseTo(v, 3);
    for (const [t, v] of cp.sep) expect(COLOR_PLANES_SEP(t)).toBeCloseTo(v, 3);
  });
});
