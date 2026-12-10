// Звёзды, крошка и курсор текстовых эффектов Keynote на показе (кадры s64/s65):
// «Мерцание» — на нескольких буквах вспыхивают звёзды цвета текста косым крестом, у остальных точки;
// кресты растут, поворачиваются по часовой в «плюс» и вытягиваются в длинные размытые лучи, текст
// проявляется под ними почти разом во второй половине, к 90 % лучи гаснут (растянутый показ, K69);
// «Сверкание» — буквы открываются сразу чёрными, по кромке — пиксельная крошка;
// «Клавиатура» — текстовый курсор стоит за последней набранной буквой.
import type { BuildEffect } from "../bindings/BuildEffect";
import { keyboardPace } from "./schedule";

export interface Box {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Одна звезда «Мерцания»: центр, размах лучей и когда вспыхивает (доля длительности). */
export interface Star {
  x: number;
  y: number;
  size: number;
  from: number;
}

/** Отрезок жизни курсора: стоит справа от буквы с `fromMs` до `toMs`. */
export interface CursorSpan {
  x: number;
  y: number;
  h: number;
  fromMs: number;
  toMs: number;
}

/** Предсказуемый генератор случайных чисел: показ и тесты видят одно и то же. */
function random(seed: number): () => number {
  let a = seed >>> 0;
  return () => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = a;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** Место каждой буквы в очереди: у «Мерцания» и «Кручения и масштабирования» вразнобой, у «Клавиатуры» «Назад» — с конца, у остальных — по тексту. */
export function unitOrder(effect: BuildEffect, count: number): number[] {
  const order = Array.from({ length: count }, (_, i) => i);
  if (effect.type === "keyboard" && effect.order === "backward") return order.reverse();
  // «Прилет» слева: первой садится последняя буква.
  if (effect.type === "flyIn" && effect.direction === "right") return order.reverse();
  if (effect.type !== "shimmer" && effect.type !== "spinAndScale") return order;
  const rnd = random(count * 7919 + 17);
  for (let i = count - 1; i > 0; i--) {
    const j = Math.floor(rnd() * (i + 1));
    [order[i], order[j]] = [order[j], order[i]];
  }
  return order;
}

/**
 * Когда появляется каждая буква. У «Мерцания» текст проявляется почти разом с 43 до 68 %
 * длительности (растянутый показ Keynote, K69) и дальше не пропадает. У «Сверкания» кромка идёт по слайду в сторону направления:
 * буква открывается, когда до неё дошла кромка (`boxes` — рамки букв). У остальных — по
 * расписанию показа (`staggerMs`, `unitMs`).
 */
export function letterPlan(
  effect: BuildEffect,
  count: number,
  timing: { staggerMs: number; unitMs: number; totalMs: number },
  boxes?: Box[],
): { starts: number[]; unitMs: number; units?: number[]; chunks?: number[][]; amps?: number[] } {
  const order = unitOrder(effect, count);
  if (effect.type === "shimmer") {
    const d = timing.totalMs;
    const step = count > 1 ? (d * 0.05) / (count - 1) : 0;
    return { starts: order.map((k) => Math.round(d * 0.43 + k * step)), unitMs: Math.round(d * 0.2) };
  }
  if (effect.type === "sparkle" && boxes && boxes.length === count && count > 1) {
    const axis = axisOf(effect);
    const far = boxes.map((b) => Math.max(b.x * axis.ux + b.y * axis.uy, (b.x + b.w) * axis.ux + (b.y + b.h) * axis.uy));
    const lo = Math.min(...far);
    const span = Math.max(...far) - lo;
    const last = (count - 1) * timing.staggerMs;
    return { starts: far.map((f) => Math.round(span > 0 ? ((f - lo) / span) * last : 0)), unitMs: timing.unitMs };
  }
  if (effect.type === "spinAndScale") {
    // Кадры K80 (4 с): буквы проявляются кусками по 1–4 соседних. Первый кусок — с 6 % длительности, остальные
    // вразнобой с 17 до 35 % (у Keynote «ечан» на 0,25 с, «т» на 0,7 с, «И» на 1,3 с); поздние летят короче
    // (первые садятся к 55 %, последние к 61 %) и мельче: рост над обычным размером — до 65 %.
    const d = timing.totalMs;
    const rnd = random(count * 7919 + 17);
    const chunks: number[][] = [];
    for (let i = 0; i < count; ) {
      const size = Math.min(count - i, 1 + Math.floor(rnd() * 4));
      chunks.push(Array.from({ length: size }, (_, k) => i + k));
      i += size;
    }
    const slots = chunks.map((_, k) => k);
    for (let i = slots.length - 1; i > 0; i--) {
      const j = Math.floor(rnd() * (i + 1));
      [slots[i], slots[j]] = [slots[j], slots[i]];
    }
    // Перемешивание могло оставить куски по тексту — у Keynote они всегда вразнобой.
    if (slots.length > 1 && slots.every((v, k) => v === k)) [slots[0], slots[1]] = [slots[1], slots[0]];
    const starts: number[] = [];
    const units: number[] = [];
    const amps: number[] = [];
    const last = Math.max(1, chunks.length - 1);
    chunks.forEach((chunk, c) => {
      const f = chunks.length > 1 ? slots[c] / last : 0;
      const start = Math.round(d * (f === 0 ? 0.06 : 0.17 + 0.18 * f));
      const end = Math.round(d * (0.55 + 0.06 * f));
      for (const i of chunk) {
        starts[i] = start;
        units[i] = end - start;
        amps[i] = 1 - 0.35 * f;
      }
    });
    return { starts, unitMs: units.reduce((m, u) => Math.max(m, u), 0), units, chunks, amps };
  }
  if (effect.type === "keyboard") {
    const lead = keyboardPace(timing.totalMs).leadMs;
    return { starts: order.map((k) => lead + k * timing.staggerMs), unitMs: Math.max(1, timing.unitMs - lead) };
  }
  return { starts: order.map((k) => k * timing.staggerMs), unitMs: timing.unitMs };
}


/** Куда идёт кромка «Сверкания» (единичный вектор в осях слайда); у Keynote по умолчанию — вправо. */
export function axisOf(effect: BuildEffect): Axis {
  const d = effect.type === "sparkle" ? effect.direction : "right";
  return d === "left" ? { ux: -1, uy: 0 } : d === "down" ? { ux: 0, uy: 1 } : d === "up" ? { ux: 0, uy: -1 } : { ux: 1, uy: 0 };
}

/** Предел крупных звёзд и точек «Мерцания» на надпись: на 16 буквах их 4–6 и 10–12. */
const MAX_STARS = 16;
const MAX_DOTS = 32;

/** Не больше `max` элементов, равномерно по всему списку. */
function spread<T>(list: T[], max: number): T[] {
  return list.length <= max ? list : Array.from({ length: max }, (_, k) => list[Math.floor((k * list.length) / max)]);
}

/**
 * Звёзды «Мерцания»: по одной на букву. Крупные — у первой буквы и 3–4 во второй половине строки;
 * у остальных букв мелкие точки. На длинном тексте — не больше MAX_STARS и MAX_DOTS, вразбивку по всему тексту.
 */
export function shimmerStars(boxes: Box[]): Star[] {
  const rnd = random(boxes.length * 104729 + 3);
  // Как у Keynote: на каждые 16 букв одна звезда в начале и 3–4 звезды во второй половине, через 1–3 буквы до конца.
  const big = new Set<number>();
  for (let c = 0; c < boxes.length; c += 16) {
    const len = Math.min(16, boxes.length - c);
    big.add(c);
    if (len < 6) continue;
    const from = c + Math.floor(len * (0.5 + rnd() * 0.1));
    const count = 3 + Math.floor(rnd() * 2);
    const last = c + len - 1;
    for (let k = 0; k < count; k++) big.add(from + Math.round((k * (last - from)) / (count - 1)));
  }
  const stars = boxes.map((b, i) => {
    const isBig = big.has(i);
    return {
      x: b.x + b.w * (0.2 + rnd() * 0.6),
      y: b.y + b.h * (0.35 + rnd() * 0.3),
      size: isBig ? b.h * (0.8 + rnd() * 0.5) : b.h * (0.2 + rnd() * 0.2),
      from: isBig ? 0.03 + rnd() * 0.07 : 0.08 + rnd() * 0.12,
    };
  });
  // На длинном тексте — не все: у каждой звезды и точки свои анимации с размытием, сотни их роняют показ
  // до ~5 к/с (замер в приложении на 520 буквах).
  const keep = new Set([...spread(stars.filter((_, i) => big.has(i)), MAX_STARS), ...spread(stars.filter((_, i) => !big.has(i)), MAX_DOTS)]);
  return stars.filter((x) => keep.has(x));
}

/** Мелкая искра «Мерцания» на букве: вспыхивает в доле `from` длительности и гаснет за `life`. */
export interface Spark {
  x: number;
  y: number;
  size: number;
  from: number;
  life: number;
}

/** Сколько мелких искр «Мерцания» на всю надпись: на длинном тексте больше — показ проседает (замер на 520 буквах). */
const MAX_SPARKS = 48;

/** Мелкие искры вдоль букв «Мерцания» (остаток R по K69): по две на букву в разное время, на длинном тексте — вразбивку по всему тексту. */
export function shimmerSparks(boxes: Box[]): Spark[] {
  const rnd = random(boxes.length * 7919 + 11);
  const count = Math.min(boxes.length * 2, MAX_SPARKS);
  return Array.from({ length: count }, (_, k) => {
    const b = boxes[Math.floor((k * boxes.length) / count)];
    return {
      x: b.x + b.w * (0.1 + rnd() * 0.8),
      y: b.y + b.h * (0.1 + rnd() * 0.8),
      size: b.h * (0.12 + rnd() * 0.12),
      from: 0.1 + rnd() * 0.6,
      life: 0.08 + rnd() * 0.06,
    };
  });
}

/** Поза крупной звезды «Мерцания» в доле `p` длительности: угол креста, длина и толщина лучей. */
export interface ShimmerPose {
  opacity: number;
  /** Угол первого луча по часовой от горизонтали, второй — на 90° меньше: с ~20° до ~75° (K69). */
  turn: number;
  /** Длина луча в высотах строки (у звезды обычного размера). */
  reach: number;
  /** Толщина луча: 1 — полная. */
  width: number;
  /** Непрозрачность свечения вокруг звезды. */
  glow: number;
  /** Непрозрачность тёмной точки-вспышки в центре. */
  core: number;
}

/** Фазы сжаты в эту долю длительности: яркие лучи гаснут к ~84 %, слабый хвост — до ~93 % (замер R: при 1,5 с слабые лучи ещё на ~1,33 с). */
const SHIMMER_PACE = 0.95;
const ramp = (p: number, a: number, b: number) => Math.min(1, Math.max(0, (p - a) / (b - a)));

/**
 * Как крупная звезда «Мерцания» меняется по ходу эффекта: порядок фаз — по растянутому показу
 * Keynote (K69), конец — по замеру R: при 1,5 с слабые лучи ещё видны на ~1,33 с.
 */
export function shimmerPose(at: number, from: number): ShimmerPose {
  const p = at / SHIMMER_PACE;
  if (p < from || p >= 0.98) return { opacity: 0, turn: 0, reach: 0, width: 1, glow: 0, core: 0 };
  // Сначала маленькая искра, но уже к ~0,25 — длинный тонкий крест с небольшим свечением (пара K69/M72); дальше вытягивается к ~0,75.
  const reach = p < 0.25 ? 0.1 + 1.4 * ramp(p, from, 0.2) ** 2 : p < 0.45 ? 1.5 + 0.6 * ramp(p, 0.25, 0.45) : p < 0.75 ? 2.1 + 3.65 * ramp(p, 0.45, 0.75) : 5.75 - 3 * ramp(p, 0.75, 0.9);
  // Яркие лучи бледнеют к 0,88, дальше — хвост, ещё заметный на 12,7 с из 15 (K69).
  const tail = p < 0.88 ? 1 - 0.55 * ramp(p, 0.72, 0.88) : 0.45 * (1 - ramp(p, 0.9, 0.98));
  const opacity = 0.9 * ramp(p, from, from + 0.15) * (0.85 + 0.15 * ramp(p, 0.4, 0.6)) * tail;
  return {
    opacity,
    turn: 20 + 55 * ramp(p, 0.1, 0.6) + 4 * ramp(p, 0.6, 0.85),
    reach,
    width: (0.3 + 0.7 * ramp(p, 0.2, 0.5) ** 1.5) * (1 - 0.7 * ramp(p, 0.75, 0.9)),
    glow: opacity * 0.5,
    core: 0.9 * ramp(p, 0.56, 0.62) * (1 - ramp(p, 0.66, 0.74)),
  };
}

/** Курсор «Клавиатуры»: стоит у места первой буквы, прыгает за каждой новой и пропадает чуть раньше конца. */
export function cursorPlan(boxes: Box[], starts: number[], totalMs: number, backward = false): CursorSpan[] {
  // Высота курсора — вся строка: от верха самой высокой до низа самой низкой буквы в ней.
  // Буквы идут по тексту, поэтому строка — подряд идущие буквы с близкой серединой; один проход.
  const tallest = Math.max(0, ...boxes.map((b) => b.h));
  const lineOf: number[] = [];
  const lines: { mid: number; top: number; bottom: number }[] = [];
  for (const b of boxes) {
    const mid = b.y + b.h / 2;
    const last = lines[lines.length - 1];
    if (last && Math.abs(mid - last.mid) < tallest * 0.6) {
      last.top = Math.min(last.top, b.y);
      last.bottom = Math.max(last.bottom, b.y + b.h);
    } else lines.push({ mid, top: b.y, bottom: b.y + b.h });
    lineOf.push(lines.length - 1);
  }
  // Курсор держится до следующей набранной буквы; «Назад» набирает справа налево — курсор слева от буквы.
  const byTime = boxes.map((_, i) => i).sort((a, b) => (starts[a] ?? 0) - (starts[b] ?? 0));
  const toMs: number[] = [];
  // Со своей задержкой между буквами печать может идти позже обычного конца курсора: тогда он держится короткий хвост после последней буквы.
  const lastStart = Math.max(0, ...starts);
  const paceEnd = keyboardPace(totalMs).cursorEndMs;
  const end = paceEnd > lastStart ? paceEnd : Math.max(lastStart, Math.min(totalMs, lastStart + KEYBOARD_CURSOR_TAIL_MS));
  byTime.forEach((i, k) => (toMs[i] = k + 1 < byTime.length ? (starts[byTime[k + 1]] ?? end) : end));
  const spans = boxes.map((b, i) => {
    const line = lines[lineOf[i]];
    return { x: backward ? b.x : b.x + b.w, y: line.top, h: line.bottom - line.top, fromMs: starts[i] ?? 0, toMs: toMs[i] };
  });
  // До первой буквы курсор уже мигает там, где она встанет.
  const first = byTime[0];
  const lead = first === undefined ? 0 : (starts[first] ?? 0);
  if (lead <= 0) return spans;
  const b = boxes[first];
  const line = lines[lineOf[first]];
  return [{ x: backward ? b.x + b.w : b.x, y: line.top, h: line.bottom - line.top, fromMs: 0, toMs: lead }, ...spans];
}

/** «Клавиатура»: самое меньшее, сколько курсор стоит после последней буквы. */
const KEYBOARD_CURSOR_TAIL_MS = 300;

/** Зерно «Сверкания» уходит с текста к этой доле длительности (K66: держится до ~1,8 с из 2 с). */
const SPARKLE_GRAIN_END = 0.9;
/** Ширина полосы зерна за кромкой: у Keynote она широкая, больше высоты строки. */
export const sparkleBand = (h: number) => h * 1.4;

/**
 * Крошка «Сверкания»: дырки-пиксели в полосе у кромки открытой части. Координаты — от кромки
 * (`u` ≤ 0 — открытая сторона) и поперёк (`v` от 0 до `across`); к кромке дырок больше.
 */
export function sparkleCrumbs(h: number, across: number, seed: number): { u: number; v: number; s: number }[] {
  const rnd = random(seed);
  const s = Math.max(1, h * 0.05);
  const band = sparkleBand(h);
  const count = Math.min(900, Math.round(((band * across) / (s * s)) * 0.35));
  return Array.from({ length: count }, () => {
    const r = rnd();
    return { u: -band * r * r, v: rnd() * across, s };
  });
}

const SVG = "http://www.w3.org/2000/svg";
const uid = () => Math.random().toString(36).slice(2, 8);

export interface SparkTiming {
  startMs: number;
  starts: number[];
  unitMs: number;
  totalMs: number;
  phase: "in" | "out";
}

/**
 * Рисует звёзды, крошку или курсор поверх букв цели и запускает их анимации. Слой лежит в
 * обёртке цели — двигается и прячется вместе с ней — и убирается, когда всё догорело.
 */
export function playSparks(wrap: SVGGElement, units: SVGElement[][], fx: BuildEffect, timing: SparkTiming): Animation[] {
  const effect = fx.type;
  if (effect !== "keyboard" && effect !== "shimmer" && effect !== "sparkle") return [];
  const boxes = unitBoxes(wrap, units);
  if (!boxes) return [];
  const layer = document.createElementNS(SVG, "g");
  layer.setAttribute("class", "show-sparks");
  layer.setAttribute("pointer-events", "none");
  wrap.appendChild(layer);
  const opts: KeyframeAnimationOptions = { duration: timing.totalMs, delay: timing.startMs, fill: "both", easing: "linear" };
  let anims: Animation[];
  let cleanup = () => {};
  if (fx.type === "keyboard") anims = fx.cursor ? cursor(layer, boxes, textColor(units[0]?.[0]), timing, opts, fx.order === "backward") : [];
  else if (effect === "shimmer") anims = shimmer(layer, boxes, textColor(units[0]?.[0]), opts);
  else [anims, cleanup] = sparkle(wrap, layer, boxes, timing, opts, axisOf(fx));
  Promise.all(anims.map((a) => a.finished.catch(() => undefined))).then(() => {
    cleanup();
    layer.remove();
  });
  return anims;
}

function cursor(layer: SVGGElement, boxes: Box[], color: string, timing: SparkTiming, opts: KeyframeAnimationOptions, backward: boolean): Animation[] {
  const at = (ms: number) => Math.min(1, Math.max(0, ms / Math.max(1, timing.totalMs)));
  return cursorPlan(boxes, timing.starts, timing.totalMs, backward).map((span) => {
    const bar = document.createElementNS(SVG, "rect");
    const w = Math.max(1, span.h * 0.06);
    bar.setAttribute("x", String(span.x + w));
    bar.setAttribute("y", String(span.y));
    bar.setAttribute("width", String(w));
    bar.setAttribute("height", String(span.h));
    bar.setAttribute("fill", color);
    layer.appendChild(bar);
    return bar.animate(
      [
        { opacity: 0, offset: 0 },
        { opacity: 0, offset: at(span.fromMs) },
        { opacity: 1, offset: at(span.fromMs) },
        { opacity: 1, offset: at(span.toMs) },
        { opacity: 0, offset: at(span.toMs) },
        { opacity: 0, offset: 1 },
      ],
      opts,
    );
  });
}

/** Луч: тонкий ромб длиной 2 (от -1 до 1) по оси x. */
const RAY = "M-1 0 L0 -0.012 L1 0 L0 0.012 Z";
/** Мягкий луч «Мерцания»: длина 2 (от -1 до 1), толщина 2 в середине — масштабом задаётся отдельно. */
const SOFT_RAY = "M-1 0 Q0 -1 1 0 Q0 1 -1 0 Z";
/** Мелкая искра «Мерцания»: четырёхлучевая звёздочка радиусом 1. */
const SPARK = "M0 -1 L0.18 -0.18 L1 0 L0.18 0.18 L0 1 L-0.18 0.18 L-1 0 L-0.18 -0.18 Z";
/** Пятно в середине крупной звезды «Мерцания»: круг радиусом 1. */
const GLOW = "M-1 0 A1 1 0 1 0 1 0 A1 1 0 1 0 -1 0 Z";

function blurDef(layer: SVGGElement, deviation: number): string {
  const id = `show-spark-blur-${uid()}`;
  const defs = document.createElementNS(SVG, "defs");
  const filter = document.createElementNS(SVG, "filter");
  filter.setAttribute("id", id);
  for (const [k, v] of [
    ["x", "-50%"],
    ["y", "-50%"],
    ["width", "200%"],
    ["height", "200%"],
  ])
    filter.setAttribute(k, v);
  const blur = document.createElementNS(SVG, "feGaussianBlur");
  blur.setAttribute("stdDeviation", String(deviation));
  filter.appendChild(blur);
  defs.appendChild(filter);
  layer.appendChild(defs);
  return id;
}

function shimmer(layer: SVGGElement, boxes: Box[], color: string, opts: KeyframeAnimationOptions): Animation[] {
  const h = Math.max(...boxes.map((b) => b.h));
  const rayId = blurDef(layer, 0.6);
  const glowId = blurDef(layer, 0.5);
  const anims: Animation[] = [];
  // Размытие (SVG-фильтр) дорогое: только у лучей и пятна крупных звёзд; мелкие искры и точки — без него.
  const add = (d: string, filter?: string) => {
    const el = document.createElementNS(SVG, "path");
    el.setAttribute("d", d);
    el.setAttribute("fill", color);
    if (filter) el.setAttribute("filter", `url(#${filter})`);
    el.style.transformBox = "view-box";
    el.style.transformOrigin = "0 0";
    layer.appendChild(el);
    return el;
  };
  const steps = Array.from({ length: 31 }, (_, i) => i / 30);
  for (const s of shimmerStars(boxes)) {
    if (s.size < h * 0.5) {
      // Точка: крошечный косой крестик, вспыхивает и гаснет к середине.
      const r = s.size / 2;
      const place = (k: number) => `translate(${s.x}px, ${s.y}px) rotate(45deg) scale(${r * k})`;
      for (const turn of [0, 90]) {
        const el = add(RAY);
        el.setAttribute("transform", `rotate(${turn})`);
        const g = document.createElementNS(SVG, "g");
        layer.appendChild(g);
        g.appendChild(el);
        g.style.transformBox = "view-box";
        g.style.transformOrigin = "0 0";
        anims.push(
          g.animate(
            [
              { opacity: 0, transform: place(0.01), offset: 0 },
              { opacity: 0, transform: place(0.01), offset: s.from },
              { opacity: 0.8, transform: place(1), offset: Math.min(s.from + 0.1, 0.3) },
              { opacity: 0, transform: place(0.8), offset: 0.5 },
              { opacity: 0, transform: place(0.8), offset: 1 },
            ],
            opts,
          ),
        );
      }
      continue;
    }
    // Крупная звезда: два луча и тёмное пятно в середине; пологий луч к концу длиннее крутого.
    const poses = steps.map((p) => ({ p, ...shimmerPose(p, s.from) }));
    const ray = (base: number, longer: number) =>
      add(SOFT_RAY, rayId).animate(
        poses.map(({ p, opacity, turn, reach, width }) => {
          const len = Math.max(0.01, s.size * reach * (1 + longer * ramp(p, 0.45, 0.75)));
          return { offset: p, opacity, transform: `translate(${s.x}px, ${s.y}px) rotate(${base + turn}deg) scale(${len}, ${h * 0.18 * width})` };
        }),
        opts,
      );
    anims.push(ray(0, 0.2), ray(-90, 0.45));
    anims.push(
      add(GLOW, glowId).animate(
        poses.map(({ p, glow, reach }) => ({
          offset: p,
          opacity: glow,
          transform: `translate(${s.x}px, ${s.y}px) scale(${Math.max(0.01, s.size * 1.8 * Math.max(0.15, Math.min(1, (reach - 1) / 4.75)))})`,
        })),
        opts,
      ),
    );
    // Тёмная вспышка в центре звезды: чёткая звёздочка, как у Keynote (K69).
    anims.push(
      add(SPARK).animate(
        poses.map(({ p, core, turn }) => ({ offset: p, opacity: core, transform: `translate(${s.x}px, ${s.y}px) rotate(${turn}deg) scale(${s.size * 0.45})` })),
        opts,
      ),
    );
  }
  for (const k of shimmerSparks(boxes)) {
    // Мелкая искра: четырёхлучевая звёздочка, короткая вспышка.
    const g = add(SPARK);
    const place = (z: number) => `translate(${k.x}px, ${k.y}px) rotate(45deg) scale(${(k.size / 2) * z})`;
    anims.push(
      g.animate(
        [
          { opacity: 0, transform: place(0.01), offset: 0 },
          { opacity: 0, transform: place(0.01), offset: k.from },
          { opacity: 0.85, transform: place(1), offset: k.from + k.life / 2 },
          { opacity: 0, transform: place(0.6), offset: k.from + k.life },
          { opacity: 0, transform: place(0.6), offset: 1 },
        ],
        opts,
      ),
    );
  }
  return anims;
}

/** Куда идёт кромка «Сверкания» в осях слайда (единичный вектор). */
export interface Axis {
  ux: number;
  uy: number;
}

/**
 * «Сверкание»: буквы открываются сразу чёрными (кадры букв — ступенька), а у кромки на открытой
 * части — дырки-пиксели маской. Кромку на каждом кадре ставит ведущая анимация.
 */
function sparkle(
  wrap: SVGGElement,
  layer: SVGGElement,
  boxes: Box[],
  timing: SparkTiming,
  opts: KeyframeAnimationOptions,
  axis: Axis,
): [Animation[], () => void] {
  const out = timing.phase === "out";
  const u = (x: number, y: number) => x * axis.ux + y * axis.uy;
  const vx = -axis.uy;
  const vy = axis.ux;
  const minX = Math.min(...boxes.map((b) => b.x));
  const minY = Math.min(...boxes.map((b) => b.y));
  const maxX = Math.max(...boxes.map((b) => b.x + b.w));
  const maxY = Math.max(...boxes.map((b) => b.y + b.h));
  const h = Math.max(...boxes.map((b) => b.h));
  const pad = h;
  // Буква i открыта целиком к своему началу: кромка тогда у её дальнего края.
  const points = boxes
    .map((b, i) => {
      const a = u(b.x, b.y);
      const c = u(b.x + b.w, b.y + b.h);
      return { t: (timing.starts[i] ?? 0) + (out ? timing.unitMs : 0), e: out ? Math.min(a, c) : Math.max(a, c) };
    })
    .sort((p, q) => p.t - q.t);
  const edgeAt = (ms: number) => {
    if (ms <= points[0].t) return points[0].e;
    for (let k = 1; k < points.length; k++) {
      if (ms <= points[k].t) {
        const a = points[k - 1];
        const b = points[k];
        return a.e + ((b.e - a.e) * (ms - a.t)) / Math.max(1, b.t - a.t);
      }
    }
    // После последней буквы кромка медленно уходит дальше: зерно тает на хвосте текста и
    // уходит с него к 90 % длительности, как на показе Keynote (K66).
    const b = points[points.length - 1];
    const left = Math.max(1, timing.totalMs * SPARKLE_GRAIN_END - b.t);
    return b.e + (sparkleBand(h) * (ms - b.t)) / left;
  };
  const maskId = `show-sparkle-mask-${uid()}`;
  const mask = document.createElementNS(SVG, "mask");
  mask.setAttribute("id", maskId);
  mask.setAttribute("maskUnits", "userSpaceOnUse");
  const area = { x: minX - pad, y: minY - pad, width: maxX - minX + 2 * pad, height: maxY - minY + 2 * pad };
  const all = document.createElementNS(SVG, "rect");
  for (const [k, v] of Object.entries(area)) {
    mask.setAttribute(k, String(v));
    all.setAttribute(k, String(v));
  }
  all.setAttribute("fill", "#fff");
  const crumbs = document.createElementNS(SVG, "g");
  const corners = [
    [area.x, area.y],
    [area.x + area.width, area.y],
    [area.x, area.y + area.height],
    [area.x + area.width, area.y + area.height],
  ].map(([x, y]) => x * vx + y * vy);
  const v0 = Math.min(...corners);
  const across = Math.max(...corners) - v0;
  for (const c of sparkleCrumbs(h, across, boxes.length * 131 + 7)) {
    const sq = document.createElementNS(SVG, "rect");
    const cu = out ? -c.u : c.u;
    sq.setAttribute("x", String(cu * axis.ux + (v0 + c.v) * vx - c.s / 2));
    sq.setAttribute("y", String(cu * axis.uy + (v0 + c.v) * vy - c.s / 2));
    sq.setAttribute("width", String(c.s));
    sq.setAttribute("height", String(c.s));
    sq.setAttribute("fill", "#000");
    crumbs.appendChild(sq);
  }
  mask.append(all, crumbs);
  const defs = document.createElementNS(SVG, "defs");
  defs.appendChild(mask);
  layer.appendChild(defs);
  const before = wrap.getAttribute("mask");
  const restore = () => (before === null ? wrap.removeAttribute("mask") : wrap.setAttribute("mask", before));
  // Ведущая анимация: по её времени кромка встаёт на место; досрочный конец показа — тоже по ней.
  const driver = layer.animate([{ opacity: 1 }, { opacity: 1 }], opts);
  let frame = 0;
  const move = () => {
    const ms = Number(driver.currentTime ?? 0) - timing.startMs;
    if (ms >= 0 && ms <= timing.totalMs && driver.playState === "running") {
      wrap.setAttribute("mask", `url(#${maskId})`);
      const e = edgeAt(ms);
      crumbs.setAttribute("transform", `translate(${e * axis.ux} ${e * axis.uy})`);
    } else restore();
    if (driver.playState === "running" || driver.playState === "paused") frame = requestAnimationFrame(move);
  };
  frame = requestAnimationFrame(move);
  return [
    [driver],
    () => {
      cancelAnimationFrame(frame);
      restore();
    },
  ];
}

/** Рамки единиц текста (букв) в координатах обёртки цели; null — если глифы не измерить. */
export function unitBoxes(wrap: SVGGElement, units: SVGElement[][]): Box[] | null {
  const toWrap = wrap.getCTM?.()?.inverse();
  if (!toWrap) return null;
  const maybe = units.map((group) => unionBox(group, toWrap));
  return maybe.some((b) => b === null) ? null : (maybe as Box[]);
}

function textColor(el: SVGElement | undefined): string {
  if (!el) return "#000000";
  const fill = getComputedStyle(el).fill;
  return fill && fill !== "none" && !fill.startsWith("url(") ? fill : "#000000";
}

/** Рамка группы глифов в координатах обёртки цели. */
function unionBox(group: SVGElement[], toWrap: DOMMatrix): Box | null {
  let x0 = Infinity;
  let y0 = Infinity;
  let x1 = -Infinity;
  let y1 = -Infinity;
  for (const el of group) {
    const g = el as SVGGraphicsElement;
    const ctm = g.getCTM?.();
    const b = g.getBBox?.();
    if (!ctm || !b) return null;
    const m = toWrap.multiply(ctm);
    for (const [px, py] of [
      [b.x, b.y],
      [b.x + b.width, b.y],
      [b.x, b.y + b.height],
      [b.x + b.width, b.y + b.height],
    ]) {
      const p = new DOMPoint(px, py).matrixTransform(m);
      x0 = Math.min(x0, p.x);
      y0 = Math.min(y0, p.y);
      x1 = Math.max(x1, p.x);
      y1 = Math.max(y1, p.y);
    }
  }
  return Number.isFinite(x0) ? { x: x0, y: y0, w: x1 - x0, h: y1 - y0 } : null;
}
