// Часы и таймер окна докладчика, как в Keynote: «Прошло» или «Осталось», ЧЧ:ММ:СС.

export interface TimerSettings {
  mode: "elapsed" | "remaining";
  /** Длительность для обратного отсчёта, мс. */
  durationMs: number;
}

const two = (n: number) => String(n).padStart(2, "0");

function hms(ms: number): string {
  const total = Math.floor(ms / 1000);
  return `${two(Math.floor(total / 3600))}:${two(Math.floor((total % 3600) / 60))}:${two(total % 60)}`;
}

/** Текст таймера; `overtime` — обратный отсчёт ушёл за ноль. */
export function timerText(nowMs: number, startMs: number, s: TimerSettings): { text: string; overtime: boolean } {
  const elapsed = Math.max(0, nowMs - startMs);
  if (s.mode === "elapsed") return { text: hms(elapsed), overtime: false };
  const left = s.durationMs - elapsed;
  if (left >= 0) return { text: hms(Math.ceil(left / 1000) * 1000), overtime: false };
  return { text: `-${hms(-left)}`, overtime: true };
}

export function clockText(d: Date, seconds = false): string {
  const hm = `${two(d.getHours())}:${two(d.getMinutes())}`;
  return seconds ? `${hm}:${two(d.getSeconds())}` : hm;
}
