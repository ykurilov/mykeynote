// Линейки холста («Вид › Показать линейки», замеры k93, k95): деления и подписи в единицах линейки.
// Подписи — расстояние от начала без знака минус; начало — левый верхний угол слайда или его центр.

import { POINTS_PER, type RulerUnits } from "./rulerUnits";

export type RulerTickSize = "fine" | "minor" | "mid" | "major";

export interface RulerTick {
  /** Место деления в точках слайда от его левого (верхнего) края. */
  at: number;
  size: RulerTickSize;
  /** Подпись у длинного деления. */
  label?: string;
}

/** Шаги делений в точках слайда: мелкое, среднее (половина подписи) и подписанное. */
export interface RulerStep {
  minor: number;
  mid: number;
  major: number;
  /** Сетка обычных мелких делений; мелкие деления вне неё — самые короткие. */
  coarse: number;
}

/** Самое мелкое деление и самый частый шаг подписей на экране, в точках экрана (кадры k93, k95). */
const MIN_MINOR_SCREEN = 5;
const MIN_LABEL_SCREEN = 50;

const powers = (base: number, from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => base ** (from + i));
const first = (steps: number[], unitPt: number, scale: number, minScreen: number) =>
  steps.find((s) => s * unitPt * scale >= minScreen) ?? steps[steps.length - 1];

/** Шаги в единицах линейки: подписи, мелкие деления и ряд долей единицы, из которого берутся мелкие. */
function stepsIn(kind: RulerUnits | "percent", unitPt: number, scale: number): { major: number; minor: number; fractions: number[] } {
  if (kind === "points") {
    // Подписи через 10ⁿ пунктов, мелкие — десятая часть.
    const major = first(powers(10, 0, 6), 1, scale, MIN_LABEL_SCREEN);
    return { major, minor: major / 10, fractions: [] };
  }
  if (kind === "centimetres") {
    // Подписи через 2ⁿ см, не чаще 1 см; доли сантиметра — 0,5, 0,1, 0,05.
    const fractions = [0.01, 0.05, 0.1, 0.5];
    const major = first(powers(2, 0, 10), unitPt, scale, MIN_LABEL_SCREEN);
    const minor = major >= 2 ? Math.max(major / 8, 0.5) : first(fractions, unitPt, scale, MIN_MINOR_SCREEN);
    return { major, minor, fractions };
  }
  // Дюймы и проценты: доли единицы — ½, ¼, ⅛ …; дюймы подписаны через 2ⁿ, проценты — через 1, 2, 10, 20, 100.
  const fractions = powers(2, -8, -1);
  const majors = kind === "inches" ? powers(2, 0, 10) : [1, 2, 10, 20, 100];
  const minors = kind === "inches" ? [...fractions, ...powers(2, 0, 10)] : [...fractions, 1, 2, 5, 10, 20, 50];
  const major = first(majors, unitPt, scale, MIN_LABEL_SCREEN);
  return { major, minor: Math.min(first(minors, unitPt, scale, MIN_MINOR_SCREEN), major), fractions };
}

/**
 * Шаги делений при масштабе `scale` (точек экрана на точку слайда). `percentOf` — длина слайда по этой оси:
 * подписи в процентах от неё («Показывать единицы линейки в процентах»).
 */
export function rulerStep(units: RulerUnits, scale: number, percentOf?: number): RulerStep {
  const kind = percentOf ? "percent" : units;
  const unitPt = percentOf ? percentOf / 100 : POINTS_PER[units];
  const { major, minor, fractions } = stepsIn(kind, unitPt, scale);
  // Мелкие доли единицы короче, кроме тех, что попадают на следующую, более крупную долю.
  const coarse = minor < 1 ? [...fractions, 1].find((f) => f > minor + 1e-9)! : minor;
  return { minor: minor * unitPt, mid: (major / 2) * unitPt, major: major * unitPt, coarse: coarse * unitPt };
}

/** Подпись: целое без минуса; дробное — с запятой, до сотых. */
function labelOf(value: number): string {
  const v = Math.round(Math.abs(value) * 100) / 100 + 0;
  return String(v).replace(".", ",");
}

export interface RulerSpan {
  /** Видимый кусок оси в точках слайда от его края. */
  from: number;
  to: number;
  /** Длина слайда по оси: начало в центре — её половина, проценты — от неё. */
  slideLength: number;
  scale: number;
  units: RulerUnits;
  originCentre: boolean;
  percent: boolean;
}

/** Деления видимого куска линейки. */
export function rulerTicks(span: RulerSpan): RulerTick[] {
  const step = rulerStep(span.units, span.scale, span.percent ? span.slideLength : undefined);
  const origin = span.originCentre ? span.slideLength / 2 : 0;
  const unitPt = span.percent ? span.slideLength / 100 : POINTS_PER[span.units];
  const ticks: RulerTick[] = [];
  const first = Math.ceil((span.from - origin) / step.minor - 1e-9);
  const last = Math.floor((span.to - origin) / step.minor + 1e-9);
  const on = (d: number, s: number) => Math.abs(d / s - Math.round(d / s)) < 1e-6;
  for (let i = first; i <= last && ticks.length < 5000; i++) {
    const d = i * step.minor;
    const at = origin + d;
    if (on(d, step.major)) ticks.push({ at, size: "major", label: labelOf(d / unitPt) });
    else ticks.push({ at, size: on(d, step.mid) ? "mid" : on(d, step.coarse) ? "minor" : "fine" });
  }
  return ticks;
}
