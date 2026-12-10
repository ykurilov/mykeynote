// Лист прогресса и отмены перекодирования медиафайлов (Keynote 14.5).
import { useEffect } from "react";

import { cancelActiveMediaTranscode, useMediaTranscode } from "../mediaTranscodeState";
import "../../password/password.css";
import "./mediaTranscode.css";

export interface MediaTranscodeModalProps {
  title: string;
  progress: number | null;
  cancelling: boolean;
  onCancel: () => void;
}

export function MediaTranscodeModal({ title, progress, cancelling, onCancel }: MediaTranscodeModalProps) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      if (!cancelling) onCancel();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [cancelling, onCancel]);

  const determinate = progress !== null;
  const pct = determinate ? Math.round(Math.max(0, Math.min(1, progress)) * 100) : null;

  return (
    <div className="pw-overlay mt-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <div className="mt-sheet" role="dialog" aria-modal="true" aria-label={title}>
        <p className="mt-sheet__title">{title}</p>
        <div
          className="mt-sheet__track"
          role="progressbar"
          aria-label={title}
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={pct ?? undefined}
        >
          <span
            className={`mt-sheet__fill${determinate ? "" : " mt-sheet__fill--indeterminate"}`}
            style={determinate ? { width: `${pct}%` } : undefined}
          />
        </div>
        <div className="mt-sheet__actions">
          <button type="button" className="pw-btn mt-sheet__cancel" disabled={cancelling} onClick={onCancel}>
            {cancelling ? "Отмена…" : "Отменить"}
          </button>
        </div>
      </div>
    </div>
  );
}

export function MediaTranscodeModalHost() {
  const job = useMediaTranscode((s) => s.job);
  if (!job || !job.visible) return null;
  return (
    <MediaTranscodeModal
      title={job.title}
      progress={job.progress}
      cancelling={job.cancelling}
      onCancel={cancelActiveMediaTranscode}
    />
  );
}
