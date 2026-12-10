// Замер плавности показа: время между кадрами → частота, пропуски, худший кадр.
// Включается только для замеров (переменная окружения MYKEYNOTE_FRAME_LOG).
import { invoke } from "@tauri-apps/api/core";

export interface FrameStats {
  frames: number;
  fps: number;
  /** Сколько кадров пропущено при частоте 60 к/с. */
  dropped: number;
  worstMs: number;
  p95Ms: number;
}

const FRAME_MS = 1000 / 60;

export function frameStats(intervalsMs: number[]): FrameStats {
  const n = intervalsMs.length;
  if (!n) return { frames: 0, fps: 0, dropped: 0, worstMs: 0, p95Ms: 0 };
  const total = intervalsMs.reduce((a, b) => a + b, 0);
  const dropped = intervalsMs.reduce((d, ms) => d + Math.max(0, Math.round(ms / FRAME_MS) - 1), 0);
  const sorted = [...intervalsMs].sort((a, b) => a - b);
  return {
    frames: n,
    fps: (n * 1000) / total,
    dropped,
    worstMs: sorted[n - 1],
    p95Ms: sorted[Math.ceil(n * 0.95) - 1],
  };
}

/** Счётчик кадров на время анимации: begin → кадры через requestAnimationFrame → end пишет итог в журнал. */
export async function createFrameProbe(): Promise<{ begin(label: string): void; end(): void; note(line: string): void } | null> {
  const enabled = await invoke<boolean>("show_frame_log_enabled").catch(() => false);
  if (!enabled) return null;
  let label = "";
  let intervals: number[] = [];
  let last = 0;
  let raf = 0;
  const tick = (t: number) => {
    if (last) intervals.push(t - last);
    last = t;
    raf = requestAnimationFrame(tick);
  };
  return {
    note(line) {
      void invoke("show_frame_log", { line }).catch(() => {});
    },
    begin(l) {
      cancelAnimationFrame(raf);
      label = l;
      intervals = [];
      last = 0;
      raf = requestAnimationFrame(tick);
    },
    end() {
      cancelAnimationFrame(raf);
      if (!label) return;
      const s = frameStats(intervals);
      const line = `${label}\tкадров ${s.frames}\t${s.fps.toFixed(1)} к/с\tпропущено ${s.dropped}\tхудший ${s.worstMs.toFixed(1)} мс\tp95 ${s.p95Ms.toFixed(1)} мс`;
      label = "";
      void invoke("show_frame_log", { line }).catch(() => {});
    },
  };
}
