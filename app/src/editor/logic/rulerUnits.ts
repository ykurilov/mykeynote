// Единицы линейки («Настройки › Линейки», замер k87). Модель хранит пункты; здесь — только запись и чтение длины:
// пункты целыми («200 пт»), сантиметры и дюймы до сотых без хвостовых нулей («7,06 см», «8,9″»).

export type RulerUnits = "points" | "inches" | "centimetres";

export const POINTS_PER: Record<RulerUnits, number> = { points: 1, inches: 72, centimetres: 72 / 2.54 };

function hundredths(v: number): string {
  return String(Math.round(v * 100) / 100 + 0).replace(".", ",");
}

export function formatLength(pt: number, units: RulerUnits): string {
  if (units === "points") return `${Math.round(pt) + 0} пт`;
  const n = hundredths(pt / POINTS_PER[units]);
  return units === "inches" ? `${n}″` : `${n} см`;
}

/** Длина из поля в пунктах: единицы из записи («2,54 см», «1″», «100 пт»), иначе — выбранные. */
export function parseLength(raw: string, units: RulerUnits): number | undefined {
  const m = raw.trim().replace(",", ".").match(/^(-?\d*\.?\d+)\s*(.*)$/);
  if (!m) return undefined;
  const unit = m[2].trim().toLowerCase();
  const written: RulerUnits | undefined =
    unit === "" ? units : /^(см|cm)$/.test(unit) ? "centimetres" : /^(″|"|дюйм|in)$/.test(unit) ? "inches" : /^(пт|pt)$/.test(unit) ? "points" : undefined;
  return written ? Number(m[1]) * POINTS_PER[written] : undefined;
}

/** Шаг кнопок со стрелками у длины, в пунктах (замер k90): 1 пт, 0,5 см, 0,25″. */
export function lengthStep(units: RulerUnits): number {
  return units === "points" ? 1 : units === "inches" ? 0.25 * POINTS_PER.inches : 0.5 * POINTS_PER.centimetres;
}
