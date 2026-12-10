// Состояние окна прогресса перекодирования медиафайлов (вставка HEVC/ProRes/HDR/аудио и «Оптимизировать для iPhone и iPad»).
import { create } from "zustand";

export interface MediaTranscodeJob {
  jobId: string;
  title: string;
  /** `null` — подготовка до первого события прогресса; `0..1` — прогресс AVAssetExportSession. */
  progress: number | null;
  /** Показывается после первого события прогресса или через короткую паузу (чтобы не мигать на быстрых файлах). */
  visible: boolean;
  cancelling: boolean;
}

interface MediaTranscodeStore {
  job: MediaTranscodeJob | null;
  onCancel: (() => void) | null;
}

export const useMediaTranscode = create<MediaTranscodeStore>(() => ({
  job: null,
  onCancel: null,
}));

const REVEAL_DELAY_MS = 250;
let revealTimer: ReturnType<typeof setTimeout> | null = null;
let jobSeq = 0;

function clearRevealTimer() {
  if (revealTimer !== null) {
    clearTimeout(revealTimer);
    revealTimer = null;
  }
}

export function nextMediaTranscodeJobId(prefix = "media"): string {
  jobSeq += 1;
  return `${prefix}-${Date.now()}-${jobSeq}`;
}

export function startMediaTranscode(
  jobId: string,
  title: string,
  onCancel: () => void,
  revealDelayMs = REVEAL_DELAY_MS,
): void {
  clearRevealTimer();
  useMediaTranscode.setState({
    job: { jobId, title, progress: null, visible: revealDelayMs <= 0, cancelling: false },
    onCancel,
  });
  if (revealDelayMs > 0) {
    revealTimer = setTimeout(() => {
      revealTimer = null;
      useMediaTranscode.setState((s) =>
        s.job && s.job.jobId === jobId ? { ...s, job: { ...s.job, visible: true } } : s,
      );
    }, revealDelayMs);
  }
}

export function updateMediaTranscode(jobId: string, patch: { progress?: number; title?: string; visible?: boolean }): void {
  if (patch.progress !== undefined || patch.visible) {
    clearRevealTimer();
  }
  useMediaTranscode.setState((s) => {
    if (!s.job || s.job.jobId !== jobId) return s;
    const progress =
      patch.progress !== undefined ? Math.max(0, Math.min(1, patch.progress)) : s.job.progress;
    const visible = patch.visible ?? (patch.progress !== undefined ? true : s.job.visible);
    return {
      ...s,
      job: {
        ...s.job,
        title: patch.title ?? s.job.title,
        progress,
        visible,
      },
    };
  });
}

export function cancelActiveMediaTranscode(): void {
  const { job, onCancel } = useMediaTranscode.getState();
  if (!job || job.cancelling) return;
  useMediaTranscode.setState({ job: { ...job, cancelling: true } });
  onCancel?.();
}

export function finishMediaTranscode(jobId: string): void {
  const current = useMediaTranscode.getState().job;
  if (!current || current.jobId !== jobId) return;
  clearRevealTimer();
  useMediaTranscode.setState({ job: null, onCancel: null });
}

export function isCancelledError(err: unknown): boolean {
  return typeof err === "object" && err !== null && (err as { code?: unknown }).code === "cancelled";
}
