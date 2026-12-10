// «Настройки › Слайд‑шоу › Применить к анимациям размывание движения», как у Keynote 14.5.
// Замер Keynote (квадрат 200 pt идёт 750 pt/с; снимки окна показа и кадры его фильма): объект размыт
// только вдоль пути, в том числе по диагонали; край ступенчатый — Keynote складывает несколько копий
// объекта, сдвинутых во времени («выдержка»), её длина ≈ 0,8 сдвига за 1/60 с; поперёк пути и стоящее резкое.
// Здесь так же: каждый кадр меряем сдвиг всего, что движут анимации показа (сборки, действия, переходы,
// «Волшебный сдвиг»), и рисуем объект средним из STREAK_SAMPLES копий вдоль пути.

const FRAME_MS = 1000 / 60;
/** Длина «выдержки» в долях сдвига за 1/60 с (замер K: край 10–90 % ≈ 0,7 сдвига в показе, полоса ≈ 0,75–0,9 в фильме). */
const STREAK_PER_SHIFT = 0.8;
/** Копий вдоль пути: у Keynote в профиле края видно 7–8 ступеней. */
export const STREAK_SAMPLES = 8;
/** Короче — не видно, только лишняя перерисовка. */
const MIN_STREAK = 1;
/** Рывок (пропуск кадров, доигрывание по щелчку) не превращает объект в полосу. */
const MAX_STREAK = 120;
const SVG_NS = "http://www.w3.org/2000/svg";

type Vec2 = { x: number; y: number };
const ZERO: Vec2 = { x: 0, y: 0 };

/**
 * «Выдержка» вдоль пути в единицах объекта: сдвиг на экране `dx, dy` за `dtMs`, переведённый
 * в собственные оси объекта `toLocal` (учитывает масштаб и поворот). Ноль — объект не размывать.
 */
export function motionBlurStreak(dx: number, dy: number, dtMs: number, toLocal: (v: Vec2) => Vec2 = (v) => v): Vec2 {
  if (!(dtMs > 0)) return ZERO;
  const k = (STREAK_PER_SHIFT * FRAME_MS) / dtMs;
  const v = toLocal({ x: dx * k, y: dy * k });
  const len = Math.hypot(v.x, v.y);
  if (!(len >= MIN_STREAK)) return ZERO;
  const s = len > MAX_STREAK ? MAX_STREAK / len : 1;
  return { x: v.x * s, y: v.y * s };
}

interface Streak {
  /** Свой inline‑filter объекта — вернуть, когда он остановится. */
  ownFilter: string;
  filter: SVGFilterElement;
  offsets: SVGFEOffsetElement[];
  smooth: SVGFEGaussianBlurElement;
  on: boolean;
}

let nextId = 0;

/** Размывание движения внутри `root` (кадр показа). Выключено, пока не включат `enabled`. */
export class MotionBlur {
  private on = false;
  private loop: number | null = null;
  private last = new Map<Element, { x: number; y: number; t: number }>();
  /** Фильтр объекта живёт, пока объект в показе: остановка и новое движение только меняют числа. */
  private streaks = new Map<Element, Streak>();
  private defs: SVGSVGElement | null = null;

  constructor(private readonly root: HTMLElement) {}

  get enabled(): boolean {
    return this.on;
  }

  set enabled(v: boolean) {
    if (v === this.on) return;
    this.on = v;
    if (v) this.start();
    else this.stop();
  }

  /** Один кадр: `targets` — что сейчас движут анимации. Снаружи — для проверок. */
  frame(now: number, targets: Element[]): void {
    if (!this.on) return;
    const seen = new Set<Element>();
    for (const el of targets) {
      if (seen.has(el)) continue;
      seen.add(el);
      const r = el.getBoundingClientRect();
      const x = r.left + r.width / 2;
      const y = r.top + r.height / 2;
      const prev = this.last.get(el);
      this.last.set(el, { x, y, t: now });
      const s = prev ? motionBlurStreak(x - prev.x, y - prev.y, now - prev.t, screenToLocal(el, r)) : ZERO;
      if (s.x || s.y) this.blur(el, s);
      else this.unblur(el);
    }
    for (const el of [...this.last.keys()]) if (!seen.has(el)) this.last.delete(el);
    for (const el of [...this.streaks.keys()]) {
      if (seen.has(el)) continue;
      this.unblur(el);
      if (!el.isConnected) this.forget(el);
    }
  }

  stop(): void {
    if (this.loop !== null) cancelAnimationFrame(this.loop);
    this.loop = null;
    this.on = false;
    for (const el of [...this.streaks.keys()]) this.forget(el);
    this.last.clear();
    this.defs?.remove();
    this.defs = null;
  }

  private start(): void {
    const tick = (now: number) => {
      this.frame(now, movingTargets(this.root));
      this.loop = requestAnimationFrame(tick);
    };
    this.loop = requestAnimationFrame(tick);
  }

  private blur(el: Element, s: Vec2): void {
    let b = this.streaks.get(el);
    if (!b) {
      b = this.createStreak(el);
      this.streaks.set(el, b);
    }
    // Копии от −½ до +½ «выдержки», с центром в текущем положении (как у K).
    const n = b.offsets.length;
    b.offsets.forEach((o, i) => {
      const f = i / (n - 1) - 0.5;
      o.setAttribute("dx", `${round(s.x * f)}`);
      o.setAttribute("dy", `${round(s.y * f)}`);
    });
    // Длинная «выдержка» — копии редко: чуть сгладить ступени вдоль пути, поперёк не трогать.
    const step = Math.hypot(s.x, s.y) / (n - 1);
    const soft = Math.max(0, step - 2) * 0.5;
    const len = Math.hypot(s.x, s.y);
    b.smooth.setAttribute("stdDeviation", `${round((soft * Math.abs(s.x)) / len)} ${round((soft * Math.abs(s.y)) / len)}`);
    if (!b.on) {
      const own = el as HTMLElement | SVGElement;
      b.ownFilter = own.style.filter;
      own.style.filter = `url("#${b.filter.id}")`;
      b.on = true;
    }
  }

  private unblur(el: Element): void {
    const b = this.streaks.get(el);
    if (!b?.on) return;
    b.on = false;
    (el as HTMLElement | SVGElement).style.filter = b.ownFilter;
  }

  private forget(el: Element): void {
    this.unblur(el);
    this.streaks.get(el)?.filter.remove();
    this.streaks.delete(el);
  }

  /** Фильтр: STREAK_SAMPLES сдвинутых копий, сложенных поровну (среднее нарастающим итогом). */
  private createStreak(_el: Element): Streak {
    const filter = document.createElementNS(SVG_NS, "filter");
    filter.id = `mk-motion-blur-${++nextId}`;
    // Запас под полосу, цвета без сдвига от линейного пространства.
    for (const [k, v] of [["x", "-50%"], ["y", "-50%"], ["width", "200%"], ["height", "200%"], ["color-interpolation-filters", "sRGB"]]) filter.setAttribute(k, v);
    const offsets: SVGFEOffsetElement[] = [];
    for (let i = 0; i < STREAK_SAMPLES; i++) {
      const o = document.createElementNS(SVG_NS, "feOffset");
      o.setAttribute("in", "SourceGraphic");
      o.setAttribute("result", `s${i}`);
      filter.append(o);
      offsets.push(o);
      if (i === 0) continue;
      // acc_i = acc_{i−1}·i/(i+1) + s_i/(i+1): в итоге каждая копия с весом 1/N.
      const c = document.createElementNS(SVG_NS, "feComposite");
      c.setAttribute("in", i === 1 ? "s0" : `a${i - 1}`);
      c.setAttribute("in2", `s${i}`);
      c.setAttribute("operator", "arithmetic");
      c.setAttribute("k1", "0");
      c.setAttribute("k2", `${i / (i + 1)}`);
      c.setAttribute("k3", `${1 / (i + 1)}`);
      c.setAttribute("k4", "0");
      c.setAttribute("result", `a${i}`);
      filter.append(c);
    }
    const smooth = document.createElementNS(SVG_NS, "feGaussianBlur");
    smooth.setAttribute("in", `a${STREAK_SAMPLES - 1}`);
    smooth.setAttribute("stdDeviation", "0 0");
    filter.append(smooth);
    this.ensureDefs().append(filter);
    return { ownFilter: "", filter, offsets, smooth, on: false };
  }

  private ensureDefs(): SVGSVGElement {
    if (this.defs?.isConnected) return this.defs;
    const svg = document.createElementNS(SVG_NS, "svg");
    svg.setAttribute("width", "0");
    svg.setAttribute("height", "0");
    svg.setAttribute("aria-hidden", "true");
    svg.style.position = "absolute";
    this.root.ownerDocument.body.append(svg);
    this.defs = svg;
    return svg;
  }
}

/**
 * Что сейчас может двигаться: цели идущих анимаций показа, меняющих положение или размер,
 * и обёртки действий (`g.show-action`) — их показ двигает по кадрам сам, без анимаций браузера.
 * Стоящее отсеется по нулевому сдвигу.
 */
export function movingTargets(root: HTMLElement): Element[] {
  const out: Element[] = [...root.querySelectorAll("g.show-action")];
  if (typeof root.getAnimations !== "function") return out;
  for (const a of root.getAnimations({ subtree: true })) {
    if (a.playState !== "running") continue;
    const effect = a.effect as KeyframeEffect | null;
    const target = effect?.target;
    if (!target || !effect.getKeyframes().some((k) => "transform" in k || "translate" in k)) continue;
    out.push(target);
  }
  return out;
}

/**
 * Перевод экранного вектора в собственные оси объекта: фильтр рисуется до его преобразования,
 * поэтому у повёрнутого или уменьшенного объекта путь на экране — другой вектор в его осях.
 */
export function screenToLocal(el: Element, r: DOMRect): (v: Vec2) => Vec2 {
  const m = linearToScreen(el, r);
  const det = m.a * m.d - m.b * m.c;
  if (!Number.isFinite(det) || Math.abs(det) < 1e-9) return (v) => v;
  return (v) => ({ x: (m.d * v.x - m.c * v.y) / det, y: (-m.b * v.x + m.a * v.y) / det });
}

type Linear = { a: number; b: number; c: number; d: number };

function linearToScreen(el: Element, r: DOMRect): Linear {
  if (typeof SVGGraphicsElement !== "undefined" && el instanceof SVGGraphicsElement && typeof el.getScreenCTM === "function") {
    const m = safe(() => el.getScreenCTM());
    if (m) return { a: m.a, b: m.b, c: m.c, d: m.d };
    return uniform(r.width / (safe(() => el.getBBox().width) || r.width || 1));
  }
  if (el instanceof HTMLElement) {
    const own = ownLinear(el);
    // Предки (кадр показа) только масштабируют: их масштаб — по родителю, у которого рамка не повёрнута.
    const parent = el.parentElement;
    const pw = parent?.offsetWidth ?? 0;
    const k = parent && pw > 0 ? parent.getBoundingClientRect().width / pw : own ? 1 : el.offsetWidth > 0 ? r.width / el.offsetWidth : 1;
    const o = own ?? { a: 1, b: 0, c: 0, d: 1 };
    return { a: o.a * k, b: o.b * k, c: o.c * k, d: o.d * k };
  }
  return uniform(1);
}

function ownLinear(el: HTMLElement): Linear | null {
  const t = getComputedStyle(el).transform;
  if (!t || t === "none" || typeof DOMMatrixReadOnly === "undefined") return null;
  const m = safe(() => new DOMMatrixReadOnly(t));
  return m ? { a: m.a, b: m.b, c: m.c, d: m.d } : null;
}

const uniform = (k: number): Linear => ({ a: k, b: 0, c: 0, d: k });

function safe<T>(f: () => T): T | null {
  try {
    return f() ?? null;
  } catch {
    return null;
  }
}

const round = (v: number) => Math.round(v * 100) / 100;
