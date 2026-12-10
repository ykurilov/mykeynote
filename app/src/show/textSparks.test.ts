import { describe, expect, it } from "vitest";

import { cursorPlan, letterPlan, shimmerPose, shimmerSparks, shimmerStars, sparkleCrumbs, unitOrder } from "./textSparks";

const KB = { type: "keyboard", order: "forward", cursor: true } as const;
const boxes = Array.from({ length: 16 }, (_, i) => ({ x: i * 20, y: 10, w: 18, h: 30 }));

describe("звёзды, крошка и курсор текстовых эффектов (s64, s65)", () => {
  it("«Мерцание» открывает буквы вразнобой, но каждую ровно раз; остальные — по тексту", () => {
    const order = unitOrder({ type: "shimmer" }, 12);
    expect([...order].sort((a, b) => a - b)).toEqual([...Array(12).keys()]);
    expect(order).not.toEqual([...Array(12).keys()]);
    expect(unitOrder({ type: "shimmer" }, 12)).toEqual(order);
    expect(unitOrder({ type: "sparkle", direction: "right" }, 4)).toEqual([0, 1, 2, 3]);
    expect(unitOrder(KB, 4)).toEqual([0, 1, 2, 3]);
    // «Прилет» слева: первой садится последняя буква, ближняя к месту вылета — позже всех.
    expect(unitOrder({ type: "flyIn", direction: "right" }, 4)).toEqual([3, 2, 1, 0]);
    expect(unitOrder({ type: "flyIn", direction: "left" }, 4)).toEqual([0, 1, 2, 3]);
    expect(unitOrder({ ...KB, order: "backward" }, 4)).toEqual([3, 2, 1, 0]);
  });

  it("«Мерцание»: текст проявляется почти разом во второй половине — с 43 до 70 % длительности (K69, растянутый показ Keynote)", () => {
    const { starts, unitMs } = letterPlan({ type: "shimmer" }, 10, { staggerMs: 0, unitMs: 0, totalMs: 1500 });
    expect(Math.min(...starts)).toBeGreaterThanOrEqual(1500 * 0.43);
    expect(Math.max(...starts) + unitMs).toBeLessThanOrEqual(1500 * 0.7);
    expect(Math.max(...starts) - Math.min(...starts)).toBeLessThanOrEqual(1500 * 0.08);
    expect(letterPlan({ type: "sparkle", direction: "right" }, 3, { staggerMs: 100, unitMs: 50, totalMs: 300 })).toEqual({ starts: [0, 100, 200], unitMs: 50 });
  });

  it("«Кручение и масштабирование» как у Keynote (кадры K80): куски по 1–4 соседние буквы: первый с 6 %, остальные вразнобой с 17 до 35 % длительности, садятся с 55 до 61 %, поздние мельче", () => {
    const plan = letterPlan({ type: "spinAndScale", clockwise: true }, 16, { staggerMs: 100, unitMs: 300, totalMs: 4000 });
    const { starts, units } = plan;
    expect(Math.min(...starts)).toBe(240);
    expect(Math.max(...starts)).toBe(1400);
    // После первого куска — пауза: следующие проявляются не раньше 17 % (у Keynote «ечан» на 0,25 с, затем «т» на 0,7 с).
    expect([...new Set(starts)].sort((a, b) => a - b)[1]).toBeGreaterThanOrEqual(680);
    for (const c of plan.chunks!) expect(c.length).toBeLessThanOrEqual(4);
    const ends = starts.map((s, i) => s + units![i]);
    expect(Math.min(...ends)).toBe(2200);
    expect(Math.max(...ends)).toBe(2440);
    // Куски — подряд идущие буквы, вместе покрывают весь текст.
    expect(plan.chunks!.flat()).toEqual(Array.from({ length: 16 }, (_, i) => i));
    for (const c of plan.chunks!) expect(new Set(c.map((i) => starts[i])).size).toBe(1);
    // Рост первого куска — полный, последнего — 65 % (кадры K80: «П» на 1,0 с в 5,9 раза, «е» на том же шаге пути — в 8).
    const amp = (i: number) => plan.amps![i];
    const first = starts.indexOf(240), last = starts.indexOf(1400);
    expect(amp(first)).toBe(1);
    expect(amp(last)).toBeCloseTo(0.65, 5);
    for (const c of plan.chunks!) expect(new Set(c.map(amp)).size).toBe(1);
    expect(plan.unitMs).toBe(Math.max(...units!));
    // Куски: соседние буквы стартуют вместе; порядок кусков — не по тексту.
    const runs = starts.filter((s, i) => i === 0 || s !== starts[i - 1]).length;
    expect(runs).toBe(plan.chunks!.length);
    expect(starts).not.toEqual([...starts].sort((a, b) => a - b));
    expect(letterPlan({ type: "spinAndScale", clockwise: true }, 16, { staggerMs: 100, unitMs: 300, totalMs: 4000 })).toEqual(plan);
  });

  it("«Кручение и масштабирование»: при любой длине текста куски по 1–4 буквы подряд, их от четверти числа букв до числа букв", () => {
    for (const n of [1, 2, 3, 5, 16, 57, 400]) {
      const { chunks } = letterPlan({ type: "spinAndScale", clockwise: true }, n, { staggerMs: 0, unitMs: 0, totalMs: 4000 });
      expect(chunks!.flat()).toEqual(Array.from({ length: n }, (_, i) => i));
      for (const c of chunks!) expect(c.length).toBeGreaterThanOrEqual(1), expect(c.length).toBeLessThanOrEqual(4);
      expect(chunks!.length).toBeGreaterThanOrEqual(Math.ceil(n / 4));
      expect(chunks!.length).toBeLessThanOrEqual(n);
    }
  });

  it("«Кручение и масштабирование»: пустой текст и очень длинный текст не ломают план", () => {
    expect(letterPlan({ type: "spinAndScale", clockwise: true }, 0, { staggerMs: 0, unitMs: 0, totalMs: 4000 })).toEqual({ starts: [], unitMs: 0, units: [], chunks: [], amps: [] });
    const long = letterPlan({ type: "spinAndScale", clockwise: true }, 300_000, { staggerMs: 0, unitMs: 0, totalMs: 4000 });
    expect(long.unitMs).toBe(2200 - 240);
  });

  it("«Сверкание»: буквы открываются по ходу кромки в сторону направления", () => {
    const t = { staggerMs: 100, unitMs: 50, totalMs: 400 };
    const row = [0, 1, 2].map((i) => ({ x: i * 20, y: 0, w: 18, h: 30 }));
    expect(letterPlan({ type: "sparkle", direction: "right" }, 3, t, row).starts).toEqual([0, 100, 200]);
    expect(letterPlan({ type: "sparkle", direction: "left" }, 3, t, row).starts).toEqual([200, 100, 0]);
    const lines = [
      { x: 0, y: 0, w: 18, h: 30 },
      { x: 20, y: 0, w: 18, h: 30 },
      { x: 0, y: 40, w: 18, h: 30 },
    ];
    expect(letterPlan({ type: "sparkle", direction: "down" }, 3, t, lines).starts).toEqual([0, 0, 200]);
    expect(letterPlan({ type: "sparkle", direction: "up" }, 3, t, lines).starts).toEqual([200, 200, 0]);
  });

  it("«Мерцание»: крупных звёзд мало — одна у начала строки и 3–4 во второй половине через 1–3 буквы до конца; у остальных букв точки", () => {
    const s = shimmerStars(boxes);
    expect(s).toHaveLength(16);
    const big = s.filter((x) => x.size >= 30 * 0.5);
    expect(big.length).toBeGreaterThanOrEqual(3);
    expect(big.length).toBeLessThanOrEqual(6);
    expect(big[0].x).toBeLessThan(40);
    // Как у Keynote (пара K69/M69): после первой звезды остальные идут во второй половине вразбивку до последней буквы.
    const idx = s.map((x, i) => (x.size >= 30 * 0.5 ? i : -1)).filter((i) => i >= 0);
    expect(idx[0]).toBe(0);
    expect(idx[1]).toBeGreaterThanOrEqual(8);
    for (let k = 2; k < idx.length; k++) {
      expect(idx[k] - idx[k - 1]).toBeGreaterThanOrEqual(1);
      expect(idx[k] - idx[k - 1]).toBeLessThanOrEqual(3);
    }
    expect(idx[idx.length - 1]).toBe(15);
    for (const dot of s.filter((x) => x.size < 30 * 0.5)) expect(dot.size).toBeLessThan(30 * 0.4);
    for (const x of s) expect(x.from).toBeLessThanOrEqual(0.2);
    expect(shimmerStars([boxes[0]]).filter((x) => x.size >= 30 * 0.5)).toHaveLength(1);
  });

  it("«Мерцание»: звезда — косой крест, растёт и поворачивается по часовой с ~20° до ~75°, лучи вытягиваются, слабый хвост до ~90 % (K69, замер R: при 1,5 с слабые лучи ещё на ~1,33 с)", () => {
    const at = (p: number) => shimmerPose(p, 0.05);
    expect(at(0.02).opacity).toBe(0);
    expect(at(0.1).opacity).toBeGreaterThan(0);
    // Пара K69/M72: крест с начала повёрнут на ~20° от «плюса» и ровно крутится по часовой до ~75°.
    expect(at(0.15).turn).toBeGreaterThan(15);
    expect(at(0.15).turn).toBeLessThan(30);
    expect(at(0.33).turn).toBeGreaterThan(36);
    expect(at(0.33).turn).toBeLessThan(50);
    expect(at(0.77).turn).toBeGreaterThan(65);
    expect(at(0.77).turn).toBeLessThan(80);
    for (const p of [0.15, 0.3, 0.45, 0.6]) expect(at(p + 0.1).turn).toBeGreaterThan(at(p).turn);
    // Пара K69/M72: к 9 с из 15 крест у Keynote уже почти довёрнут.
    expect(at(0.6).turn).toBeGreaterThan(70);
    // Пара K69/M72: на 4–5 с из 15 звёзды у Keynote короче.
    expect(at(0.3).reach).toBeLessThan(2);
    // Пара K69/M72: ранний крест тонкий, а не мягкий X.
    expect(at(0.18).width).toBeLessThan(at(0.5).width * 0.5);
    for (const p of [0.1, 0.3, 0.5, 0.6]) expect(at(p + 0.05).reach).toBeGreaterThan(at(p).reach);
    expect(at(0.65).reach).toBeGreaterThan(at(0.37).reach * 2);
    expect(at(0.77).width).toBeLessThan(at(0.6).width);
    // Пара K69/M69: к ~0,93 с из 1,5 крест уже почти «плюс», под конец лучи укорачиваются.
    // Пара K69/M69 (R): в самом начале не крест, а маленькая искра.
    expect(at(0.1).reach).toBeLessThan(0.5);
    // Остаток R: к 0,3–0,5 с из 1,5 звёзды у Keynote уже крупные и яркие, со свечением.
    expect(at(0.25).reach).toBeGreaterThan(1);
    expect(at(0.25).opacity).toBeGreaterThan(0.7);
    expect(at(0.25).glow).toBeGreaterThan(0.35);
    expect(at(0.84).reach).toBeLessThan(at(0.75).reach * 0.8);
    // Остаток R: к ~1,33 с из 1,5 лучи ещё слабо видны, к концу гаснут.
    expect(at(0.89).opacity).toBeGreaterThan(0);
    // Пара K69/M72: на 12,7 с из 15 лучи у Keynote ещё заметны.
    expect(at(0.85).opacity).toBeGreaterThan(at(0.7).opacity * 0.4);
    expect(at(0.89).opacity).toBeLessThan(at(0.7).opacity * 0.4);
    expect(at(0.95).opacity).toBe(0);
    expect(at(1).opacity).toBe(0);
  });

  it("«Мерцание»: на ~0,9 с из 1,5 в центре звезды вспыхивает тёмная точка (остаток R по K69)", () => {
    const at = (p: number) => shimmerPose(p, 0.05);
    expect(at(0.6).core).toBeGreaterThan(0.6);
    expect(at(0.4).core).toBe(0);
    expect(at(0.75).core).toBe(0);
  });

  it("«Мерцание»: мелкие искры вдоль букв — на каждой букве, внутри неё, мельче звёзд и в разное время", () => {
    const sp = shimmerSparks(boxes);
    expect(sp.length).toBeGreaterThanOrEqual(boxes.length * 2);
    for (const k of sp) {
      const b = boxes.find((b) => k.x >= b.x && k.x <= b.x + b.w)!;
      expect(b).toBeDefined();
      expect(k.y).toBeGreaterThanOrEqual(b.y);
      expect(k.y).toBeLessThanOrEqual(b.y + b.h);
      expect(k.size).toBeLessThan(30 * 0.3);
      expect(k.from).toBeGreaterThanOrEqual(0.1);
      expect(k.from + k.life).toBeLessThanOrEqual(0.85);
    }
    expect(new Set(sp.map((k) => k.from.toFixed(2))).size).toBeGreaterThan(10);
    expect(shimmerSparks(boxes)).toEqual(sp);
  });

  it("«Мерцание»: на длинном тексте не больше 16 звёзд и 32 точек — в приложении на 520 буквах было 4,7 к/с (R2); идут по всему тексту", () => {
    const many = Array.from({ length: 600 }, (_, i) => ({ x: i * 20, y: 10, w: 18, h: 30 }));
    const s = shimmerStars(many);
    const big = s.filter((x) => x.size >= 30 * 0.5);
    const dots = s.filter((x) => x.size < 30 * 0.5);
    expect(big.length).toBeLessThanOrEqual(16);
    expect(big.length).toBeGreaterThanOrEqual(12);
    expect(dots.length).toBeLessThanOrEqual(32);
    expect(dots.length).toBeGreaterThanOrEqual(24);
    for (const group of [big, dots]) {
      expect(Math.min(...group.map((k) => k.x))).toBeLessThan(600 * 20 * 0.1);
      expect(Math.max(...group.map((k) => k.x))).toBeGreaterThan(600 * 20 * 0.9);
    }
  });

  it("«Мерцание»: на длинном тексте искр не больше 48 на всю надпись — показ не проседает (R2), и они идут по всему тексту", () => {
    const many = Array.from({ length: 600 }, (_, i) => ({ x: i * 20, y: 10, w: 18, h: 30 }));
    const sp = shimmerSparks(many);
    expect(sp.length).toBeLessThanOrEqual(48);
    expect(sp.length).toBeGreaterThanOrEqual(40);
    expect(Math.min(...sp.map((k) => k.x))).toBeLessThan(600 * 20 * 0.1);
    expect(Math.max(...sp.map((k) => k.x))).toBeGreaterThan(600 * 20 * 0.9);
  });

  it("«Сверкание»: крошка у кромки на открытой стороне в широкой полосе (больше высоты строки), к кромке гуще", () => {
    const c = sparkleCrumbs(30, 60, 1);
    expect(c.length).toBeGreaterThan(50);
    expect(Math.min(...c.map((p) => p.u))).toBeLessThan(-30);
    for (const p of c) {
      expect(p.u).toBeLessThanOrEqual(0);
      expect(p.u).toBeGreaterThanOrEqual(-42);
      expect(p.v).toBeGreaterThanOrEqual(0);
      expect(p.v).toBeLessThanOrEqual(60);
    }
    const near = c.filter((p) => p.u > -10.5).length;
    const far = c.filter((p) => p.u < -31.5).length;
    expect(near).toBeGreaterThan(far * 2);
  });

  it("«Клавиатура»: курсор высотой со строку прыгает за новой буквой и пропадает после печати, до конца длительности", () => {
    const line = [
      { x: 0, y: 10, w: 18, h: 30 },
      { x: 20, y: 20, w: 18, h: 20 },
      { x: 0, y: 60, w: 18, h: 30 },
    ];
    expect(cursorPlan(line, [0, 500, 700], 1000)).toEqual([
      { x: 18, y: 10, h: 30, fromMs: 0, toMs: 500 },
      { x: 38, y: 10, h: 30, fromMs: 500, toMs: 700 },
      { x: 18, y: 60, h: 30, fromMs: 700, toMs: 800 },
    ]);
  });

  it("«Клавиатура»: печать начинается не сразу — сначала один курсор перед первой буквой (K71: первая буква к ~0,15 с)", () => {
    const row = [0, 1, 2].map((i) => ({ x: i * 20, y: 0, w: 18, h: 30 }));
    const { starts, unitMs } = letterPlan(KB, 3, { staggerMs: 600, unitMs: 1800, totalMs: 3000 });
    expect(starts[0]).toBe(150);
    expect(starts[2] - starts[0]).toBe(1200);
    expect(starts[2] + unitMs).toBeLessThanOrEqual(3000);
    expect(cursorPlan(row, starts, 3000)[0]).toEqual({ x: 0, y: 0, h: 30, fromMs: 0, toMs: starts[0] });
    const back = letterPlan({ ...KB, order: "backward" }, 3, { staggerMs: 600, unitMs: 1800, totalMs: 3000 }).starts;
    expect(cursorPlan(row, back, 3000, true)[0]).toEqual({ x: 58, y: 0, h: 30, fromMs: 0, toMs: back[2] });
  });

  it("«Клавиатура» со своей задержкой между буквами: курсор не гаснет раньше последней буквы", () => {
    // 500 мс на букву, 21 буква, задержка 200 мс: последняя буква на 4150 мс из 4500.
    const row = Array.from({ length: 21 }, (_, i) => ({ x: i * 20, y: 0, w: 18, h: 30 }));
    const { starts } = letterPlan(KB, 21, { staggerMs: 200, unitMs: 500, totalMs: 4500 });
    expect(starts[20]).toBe(4150);
    const spans = cursorPlan(row, starts, 4500);
    for (const s of spans) expect(s.toMs).toBeGreaterThanOrEqual(s.fromMs);
    expect(spans[spans.length - 1]).toMatchObject({ fromMs: 4150, toMs: 4450 });
    // Эффект короче вступления (50 мс, задержка 1 с): последняя буква после конца эффекта — отрезок не выворачивается.
    const late = letterPlan(KB, 21, { staggerMs: 1000, unitMs: 50, totalMs: 20050 }).starts;
    expect(late[20]).toBeGreaterThan(20050);
    for (const s of cursorPlan(row, late, 20050)) expect(s.toMs).toBeGreaterThanOrEqual(s.fromMs);
  });

  it("«Клавиатура» «Назад»: набор с последней буквы, курсор слева от набранной", () => {
    const row = [0, 1, 2].map((i) => ({ x: i * 20, y: 0, w: 18, h: 30 }));
    const { starts } = letterPlan({ ...KB, order: "backward" }, 3, { staggerMs: 100, unitMs: 50, totalMs: 300 });
    expect(starts).toEqual([215, 115, 15]);
    expect(cursorPlan(row, starts, 300, true)).toEqual([
      { x: 58, y: 0, h: 30, fromMs: 0, toMs: 15 },
      { x: 0, y: 0, h: 30, fromMs: 215, toMs: 240 },
      { x: 20, y: 0, h: 30, fromMs: 115, toMs: 215 },
      { x: 40, y: 0, h: 30, fromMs: 15, toMs: 115 },
    ]);
  });
});
