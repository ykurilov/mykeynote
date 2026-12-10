// Значки вкладки «Текст», которых нет в общем наборе.
/** Шестерёнка Keynote: зубчатый обод, внутри ступица и три спицы (вправо, вверх-влево, вниз-влево). */
const GEAR_TEETH = 16;
const GEAR_TOOTH_R = 6.1;
const gearToothStep = (2 * Math.PI * GEAR_TOOTH_R) / GEAR_TEETH;
const gearSpokes = [0, 120, 240].map((deg) => {
  const a = (deg * Math.PI) / 180;
  const at = (r: number) => `${(7 + r * Math.cos(a)).toFixed(2)} ${(7 - r * Math.sin(a)).toFixed(2)}`;
  return `M${at(1.5)}L${at(4.6)}`;
});
export const gearIcon = () => (
  <svg width={14} height={14} viewBox="0 0 14 14" fill="none" stroke="currentColor" aria-hidden>
    <circle cx="7" cy="7" r={GEAR_TOOTH_R} strokeWidth={1.4} strokeDasharray={`${(gearToothStep * 0.45).toFixed(3)} ${(gearToothStep * 0.55).toFixed(3)}`} />
    <circle cx="7" cy="7" r="5" strokeWidth={1.2} />
    <circle cx="7" cy="7" r="1.1" strokeWidth={1} />
    <path d={gearSpokes.join("")} strokeWidth={1.1} />
  </svg>
);
