// Плавающая панель «Запись звука» («Вставить › Запись звука») и окно «Правка записи»,
// по замерам Keynote 14: запись с микрофона с бегущей волной, остановка, прослушивание,
// дозапись/перезапись с иглы, правка (обрезка/удаление фрагмента) и вставка WAV на слайд.
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import {
  type AudioClip,
  MAX_RECORD_MS,
  type MicSession,
  type StartMicOptions,
  clipDurationMs,
  computeWaveformPeaks,
  deleteClipRange,
  emptyClip,
  encodeWav,
  formatRecordClock,
  micErrorMessage,
  spliceOverwriteChunks,
  startMicSession,
  trimClip,
} from "../logic/audioRecorder";
import { closeRecordAudio, insertRecordedAudioBytes } from "../mediaActions";
import "./record-audio.css";

type RecorderMode = "idle" | "recording" | "recorded" | "edit";

/** Замеры Keynote 14: панель 312 пт, шаг штрихов 2 пт, след за 2 с ≈ 111 пт (0,356 ширины → 56 пт/с). */
const WAVE_PX_PER_SEC = 56;
const PANEL_WIDTH = 312;
const BAR_STEP_PX = 2;
const BAR_INTERVAL_MS = (BAR_STEP_PX / WAVE_PX_PER_SEC) * 1000;
const EDIT_SVG_WIDTH = 634;
const EDIT_WAVE_PAD = 30;
const EDIT_BAR_STEP_PX = 3;

export interface RecordAudioPanelProps {
  onClose: () => void;
  /** Инъекция для тестов (по умолчанию — живой захват микрофона Web Audio). */
  startMic?: (opts: StartMicOptions) => Promise<MicSession>;
  /** Инъекция для тестов (по умолчанию — вставка WAV в текущий слайд). */
  onInsertBytes?: (bytes: Uint8Array, fileName: string) => Promise<boolean>;
  /** Предел длительности одной записи в мс (по умолчанию 30 минут). */
  maxRecordMs?: number;
}

function formatLimitLabel(ms: number): string {
  if (ms >= 60_000) return `${Math.round(ms / 60_000)} мин`;
  return `${Math.max(1, Math.round(ms / 1000))} с`;
}

export function RecordAudioPanelHost() {
  const open = useEditor((e) => e.recordAudioOpen);
  if (!open) return null;
  return <RecordAudioPanel onClose={closeRecordAudio} />;
}

export function RecordAudioPanel({
  onClose,
  startMic = startMicSession,
  onInsertBytes = insertRecordedAudioBytes,
  maxRecordMs = MAX_RECORD_MS,
}: RecordAudioPanelProps) {
  const slideId = useDocument((s) => s.currentSlide);
  const initialSlideRef = useRef(slideId);

  const [mode, setMode] = useState<RecorderMode>("idle");
  const [clip, setClip] = useState<AudioClip>(() => emptyClip());
  const [playheadMs, setPlayheadMs] = useState(0);
  const [liveMs, setLiveMs] = useState(0);
  const [livePeaks, setLivePeaks] = useState<number[]>([]);
  const [playing, setPlaying] = useState(false);
  const [inserting, setInserting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [trimStartMs, setTrimStartMs] = useState(0);
  const [trimEndMs, setTrimEndMs] = useState(0);
  const [offset, setOffset] = useState({ x: 0, y: 0 });

  const micRef = useRef<MicSession | null>(null);
  const closedRef = useRef(false);
  const startingRef = useRef(false);
  const stoppingRef = useRef(false);
  const clipRef = useRef<AudioClip>(clip);
  clipRef.current = clip;
  const recordStartOffsetRef = useRef(0);
  const playbackRef = useRef<{ ctx: AudioContext; src: AudioBufferSourceNode; raf: number } | null>(null);

  const durationMs = clipDurationMs(clip);

  const stopPreview = useCallback(() => {
    const p = playbackRef.current;
    if (!p) return;
    playbackRef.current = null;
    cancelAnimationFrame(p.raf);
    try {
      p.src.onended = null;
      p.src.stop();
    } catch {
      // уже остановлен
    }
    void p.ctx.close().catch(() => {});
    setPlaying(false);
  }, []);

  const cleanupAll = useCallback(() => {
    closedRef.current = true;
    stopPreview();
    const mic = micRef.current;
    micRef.current = null;
    if (mic) void mic.stop().catch(() => {});
  }, [stopPreview]);

  useEffect(() => {
    closedRef.current = false;
    return () => cleanupAll();
  }, [cleanupAll]);

  // Смена слайда закрывает панель (как в Keynote, чтобы запись не ушла не на тот слайд).
  useEffect(() => {
    if (slideId !== initialSlideRef.current) {
      cleanupAll();
      onClose();
    }
  }, [slideId, cleanupAll, onClose]);

  const handleClose = useCallback(() => {
    cleanupAll();
    onClose();
  }, [cleanupAll, onClose]);

  // Esc закрывает окно «Правка записи» (возврат к панели) или саму панель записи.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        if (mode === "edit") {
          stopPreview();
          setMode("recorded");
        } else {
          handleClose();
        }
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [handleClose, mode, stopPreview]);

  const finishRecordingSession = useCallback(
    async (mic: MicSession, limitNotice?: string) => {
      if (stoppingRef.current) return;
      stoppingRef.current = true;
      if (micRef.current === mic) micRef.current = null;
      try {
        const chunks = mic.stopChunks ? await mic.stopChunks() : [await mic.stop()];
        if (closedRef.current) return;
        let recordedSrcSamples = 0;
        for (const c of chunks) recordedSrcSamples += c.length;
        const curClip = clipRef.current;
        const merged = spliceOverwriteChunks(curClip, recordStartOffsetRef.current, chunks, mic.sampleRate, maxRecordMs);
        const appendedMs = mic.sampleRate > 0 ? Math.round((recordedSrcSamples / mic.sampleRate) * 1000) : 0;
        const mergedDur = clipDurationMs(merged);
        const endPos = Math.min(mergedDur, recordStartOffsetRef.current + appendedMs);
        clipRef.current = merged;
        setClip(merged);
        setPlayheadMs(endPos);
        setMode(merged.samples.length > 0 ? "recorded" : "idle");
        if (limitNotice) setError(limitNotice);
      } catch (e) {
        if (!closedRef.current) {
          const msg = (e as { message?: string })?.message;
          setError(msg ? `Не удалось завершить запись: ${msg}` : "Не удалось завершить запись.");
          setMode(clipRef.current.samples.length > 0 ? "recorded" : "idle");
        }
      } finally {
        stoppingRef.current = false;
      }
    },
    [maxRecordMs],
  );

  const stopRecording = useCallback(async () => {
    const mic = micRef.current;
    if (!mic) return;
    await finishRecordingSession(mic);
  }, [finishRecordingSession]);

  const startRecording = useCallback(
    async (explicitStartMs?: number) => {
      if (startingRef.current || micRef.current || closedRef.current) return;
      stopPreview();
      const startAt = explicitStartMs ?? (mode === "recorded" ? playheadMs : 0);
      if (startAt >= maxRecordMs) {
        setError(`Достигнут предел длительности записи (${formatLimitLabel(maxRecordMs)}).`);
        return;
      }
      setError(null);
      startingRef.current = true;
      recordStartOffsetRef.current = startAt;
      const curClip = clipRef.current;
      const basePeaks =
        curClip.samples.length > 0 && startAt > 0
          ? computeWaveformPeaks(
              curClip.samples.subarray(0, Math.min(curClip.samples.length, Math.round((startAt / 1000) * curClip.sampleRate))),
              Math.max(1, Math.round(((startAt / 1000) * WAVE_PX_PER_SEC) / BAR_STEP_PX)),
            )
          : [];
      setLivePeaks(basePeaks);
      setLiveMs(startAt);
      let hitLimit = false;
      let nextBarMs = startAt + BAR_INTERVAL_MS;
      let pendingPeak = 0;
      const limitMsg = `Достигнут предел длительности записи (${formatLimitLabel(maxRecordMs)}). Запись остановлена.`;
      try {
        const session = await startMic({
          onProgress: (recordedMs, chunk) => {
            if (closedRef.current || hitLimit) return;
            const total = startAt + recordedMs;
            setLiveMs(Math.min(total, maxRecordMs));
            let peak = 0;
            for (let i = 0; i < chunk.length; i++) {
              const a = Math.abs(chunk[i]);
              if (a > peak) peak = a;
            }
            pendingPeak = Math.max(pendingPeak, Math.min(1, peak));
            // Привязываем число штрихов строго к прошедшему времени (56 пт/с, как в Keynote 14),
            // независимо от размера буфера микрофона.
            const barsToAdd: number[] = [];
            while (total >= nextBarMs) {
              barsToAdd.push(pendingPeak);
              nextBarMs += BAR_INTERVAL_MS;
            }
            if (barsToAdd.length > 0) {
              pendingPeak = 0;
              setLivePeaks((prev) => {
                const next = [...prev, ...barsToAdd];
                const maxBars = Math.ceil(PANEL_WIDTH / BAR_STEP_PX) + 16;
                return next.length > maxBars ? next.slice(next.length - maxBars) : next;
              });
            }
            if (total >= maxRecordMs) {
              hitLimit = true;
              const active = micRef.current;
              if (active) void finishRecordingSession(active, limitMsg);
            }
          },
        });
        if (closedRef.current) {
          void session.stop().catch(() => {});
          return;
        }
        micRef.current = session;
        setMode("recording");
        if (hitLimit) {
          void finishRecordingSession(session, limitMsg);
        }
      } catch (e) {
        if (!closedRef.current) setError(micErrorMessage(e));
      } finally {
        startingRef.current = false;
      }
    },
    [finishRecordingSession, maxRecordMs, mode, playheadMs, startMic, stopPreview],
  );

  const togglePreview = useCallback(() => {
    if (playing) {
      stopPreview();
      return;
    }
    if (clip.samples.length === 0) return;
    const AudioCtx = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
    if (!AudioCtx) {
      setError("Прослушивание недоступно в этом окне.");
      return;
    }
    const ctx = new AudioCtx();
    const buf = ctx.createBuffer(1, clip.samples.length, clip.sampleRate);
    buf.getChannelData(0).set(clip.samples);
    const src = ctx.createBufferSource();
    src.buffer = buf;
    src.connect(ctx.destination);

    const startMs = mode === "edit" ? trimStartMs : playheadMs >= durationMs - 20 ? 0 : playheadMs;
    const endMs = mode === "edit" ? trimEndMs : durationMs;
    const playLenSec = Math.max(0.01, (endMs - startMs) / 1000);
    const startedAt = ctx.currentTime;

    src.onended = () => {
      if (playbackRef.current?.src === src) {
        stopPreview();
        setPlayheadMs(mode === "edit" ? trimStartMs : endMs);
      }
    };
    src.start(0, startMs / 1000, playLenSec);
    setPlaying(true);

    const tick = () => {
      if (!playbackRef.current || playbackRef.current.src !== src) return;
      const elapsedMs = (ctx.currentTime - startedAt) * 1000;
      setPlayheadMs(Math.min(endMs, startMs + elapsedMs));
      playbackRef.current.raf = requestAnimationFrame(tick);
    };
    playbackRef.current = { ctx, src, raf: requestAnimationFrame(tick) };
  }, [clip, durationMs, mode, playheadMs, playing, stopPreview, trimEndMs, trimStartMs]);

  const enterEdit = useCallback(() => {
    stopPreview();
    setTrimStartMs(0);
    setTrimEndMs(durationMs);
    setMode("edit");
  }, [durationMs, stopPreview]);

  const applyTrim = useCallback(() => {
    stopPreview();
    const trimmed = trimClip(clip, trimStartMs, trimEndMs);
    setClip(trimmed);
    const nextDur = clipDurationMs(trimmed);
    setTrimStartMs(0);
    setTrimEndMs(nextDur);
    setPlayheadMs(nextDur);
    if (trimmed.samples.length === 0) setMode("idle");
  }, [clip, stopPreview, trimEndMs, trimStartMs]);

  const applyDeleteRange = useCallback(() => {
    stopPreview();
    const remaining = deleteClipRange(clip, trimStartMs, trimEndMs);
    setClip(remaining);
    const nextDur = clipDurationMs(remaining);
    setTrimStartMs(0);
    setTrimEndMs(nextDur);
    setPlayheadMs(Math.min(playheadMs, nextDur));
    if (remaining.samples.length === 0) setMode("idle");
  }, [clip, playheadMs, stopPreview, trimEndMs, trimStartMs]);

  const handleInsert = useCallback(async () => {
    if (clip.samples.length === 0 || inserting) return;
    stopPreview();
    setInserting(true);
    setError(null);
    try {
      const wav = encodeWav(clip);
      const ok = await onInsertBytes(wav, "Аудиозапись.wav");
      if (ok) {
        onClose();
      } else {
        setError("Не удалось вставить аудиозапись.");
      }
    } catch (e) {
      setError(`Не удалось вставить запись: ${String((e as { message?: string })?.message ?? e)}`);
    } finally {
      setInserting(false);
    }
  }, [clip, inserting, onClose, onInsertBytes, stopPreview]);

  // Перетаскивание панели за шапку (как утилитарная панель macOS).
  const onHeaderPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    e.preventDefault();
    const startX = e.clientX;
    const startY = e.clientY;
    const orig = { ...offset };
    const onMove = (ev: PointerEvent) => setOffset({ x: orig.x + (ev.clientX - startX), y: orig.y + (ev.clientY - startY) });
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  // Прокрутка волны в режиме recorded: перетягивание смещает иглу по клипу.
  const onWaveScrubDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (mode !== "recorded" || durationMs <= 0) return;
    stopPreview();
    const startX = e.clientX;
    const startPlayhead = playheadMs;
    const onMove = (ev: PointerEvent) => {
      const dx = ev.clientX - startX;
      const deltaMs = (-dx / WAVE_PX_PER_SEC) * 1000;
      setPlayheadMs(Math.max(0, Math.min(durationMs, Math.round(startPlayhead + deltaMs))));
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  // Перетаскивание синих ручек обрезки в окне «Правка записи».
  const startTrimDrag = (which: "start" | "end") => (e: React.PointerEvent<HTMLButtonElement>) => {
    e.preventDefault();
    e.stopPropagation();
    const wrap = e.currentTarget.parentElement;
    if (!wrap || durationMs <= 0) return;
    const rect = wrap.getBoundingClientRect();
    const usable = Math.max(1, rect.width - EDIT_WAVE_PAD * 2);
    const onMove = (ev: PointerEvent) => {
      const ratio = Math.max(0, Math.min(1, (ev.clientX - rect.left - EDIT_WAVE_PAD) / usable));
      const ms = Math.round(ratio * durationMs);
      if (which === "start") {
        setTrimStartMs(Math.min(ms, Math.max(0, trimEndMs - 50)));
      } else {
        setTrimEndMs(Math.max(ms, Math.min(durationMs, trimStartMs + 50)));
      }
    };
    const onUp = () => {
      window.removeEventListener("pointermove", onMove);
      window.removeEventListener("pointerup", onUp);
    };
    window.addEventListener("pointermove", onMove);
    window.addEventListener("pointerup", onUp);
  };

  const recordedBarCount = useMemo(() => {
    if (durationMs <= 0) return 0;
    return Math.max(1, Math.round(((durationMs / 1000) * WAVE_PX_PER_SEC) / BAR_STEP_PX));
  }, [durationMs]);

  const recordedPeaks = useMemo(
    () => (recordedBarCount > 0 ? computeWaveformPeaks(clip.samples, recordedBarCount) : []),
    [clip.samples, recordedBarCount],
  );

  const editPeaks = useMemo(() => {
    const bars = Math.floor((EDIT_SVG_WIDTH - EDIT_WAVE_PAD * 2) / EDIT_BAR_STEP_PX);
    return clip.samples.length > 0 ? computeWaveformPeaks(clip.samples, bars) : [];
  }, [clip.samples]);

  // ---------- Модальное окно «Правка записи» (как в Keynote 14: 634×294 пт)
  if (mode === "edit") {
    const usable = EDIT_SVG_WIDTH - EDIT_WAVE_PAD * 2;
    const startRatio = durationMs > 0 ? trimStartMs / durationMs : 0;
    const endRatio = durationMs > 0 ? trimEndMs / durationMs : 1;
    const startPx = EDIT_WAVE_PAD + startRatio * usable;
    const endPx = EDIT_WAVE_PAD + endRatio * usable;
    const startPct = (startPx / EDIT_SVG_WIDTH) * 100;
    const endPct = (endPx / EDIT_SVG_WIDTH) * 100;

    return (
      <div className="rec-edit-backdrop">
        <div className="rec-edit" role="dialog" aria-modal="true" aria-label="Правка записи">
          <div className="rec-edit__header">
            <h2 className="rec-edit__title">Правка записи</h2>
          </div>

          <div className="rec-edit__wave-wrap">
            <svg className="rec-edit__wave-svg" viewBox={`0 0 ${EDIT_SVG_WIDTH} 174`} preserveAspectRatio="none" aria-hidden="true">
              <line className="rec-audio__axis" x1="0" y1="87" x2={EDIT_SVG_WIDTH} y2="87" />
              <line x1={EDIT_SVG_WIDTH / 2 + 0.5} y1="0" x2={EDIT_SVG_WIDTH / 2 + 0.5} y2="174" stroke="rgba(0, 0, 0, 0.12)" strokeWidth="1" />
              {editPeaks.map((p, i) => {
                const ratio = editPeaks.length > 1 ? i / (editPeaks.length - 1) : 0;
                const x = Math.round(EDIT_WAVE_PAD + i * EDIT_BAR_STEP_PX) + 0.5;
                const inRange = ratio >= startRatio && ratio <= endRatio;
                const h = Math.max(2, Math.round(p * 60));
                return (
                  <line
                    key={i}
                    className={inRange ? "rec-audio__bar" : "rec-audio__bar rec-audio__bar--dim"}
                    shapeRendering="crispEdges"
                    x1={x}
                    y1={87 - h}
                    x2={x}
                    y2={87 + h}
                  />
                );
              })}
            </svg>
            <div className="rec-edit__selection" style={{ left: `${startPct}%`, width: `${Math.max(0, endPct - startPct)}%` }}>
              <span className="rec-edit__time rec-edit__time--start">{formatRecordClock(trimStartMs)}</span>
              <span className="rec-edit__time rec-edit__time--end">{formatRecordClock(trimEndMs)}</span>
            </div>
            <button
              type="button"
              className="rec-edit__handle rec-edit__handle--start"
              style={{ left: `${startPct}%` }}
              onPointerDown={startTrimDrag("start")}
              aria-label="Начало обрезки"
            >
              <span className="rec-edit__handle-grip" />
              <span className="rec-edit__handle-grip" />
            </button>
            <button
              type="button"
              className="rec-edit__handle rec-edit__handle--end"
              style={{ left: `${endPct}%` }}
              onPointerDown={startTrimDrag("end")}
              aria-label="Конец обрезки"
            >
              <span className="rec-edit__handle-grip" />
              <span className="rec-edit__handle-grip" />
            </button>
          </div>

          <div className="rec-edit__footer">
            <button type="button" className="rec-edit__btn" onClick={togglePreview}>
              {playing ? "Стоп" : "Прослушать"}
            </button>
            <div className="rec-edit__center-tools">
              <button
                type="button"
                className="rec-edit__tool"
                onClick={() => void startRecording(trimStartMs)}
                aria-label="Перезаписать с начала выделения"
                title="Перезаписать"
              >
                <span className="rec-edit__record-dot" />
              </button>
              <button
                type="button"
                className="rec-edit__tool"
                onClick={applyTrim}
                aria-label="Обрезать"
                title="Обрезать до выделенного"
              >
                <svg width="20" height="16" viewBox="0 0 22 18" fill="none" aria-hidden="true">
                  <circle cx="5.2" cy="5.2" r="2.6" stroke="currentColor" strokeWidth="1.45" />
                  <circle cx="5.2" cy="12.8" r="2.6" stroke="currentColor" strokeWidth="1.45" />
                  <path d="M7.5 6.5L19.5 13.4M7.5 11.5L19.5 4.6" stroke="currentColor" strokeWidth="1.45" strokeLinecap="round" />
                </svg>
              </button>
              <button
                type="button"
                className="rec-edit__tool"
                onClick={applyDeleteRange}
                aria-label="Удалить"
                title="Удалить выделенный фрагмент"
              >
                <svg width="18" height="19" viewBox="0 0 18 20" fill="none" aria-hidden="true">
                  <path d="M2.5 5h13M6.5 5V3.4c0-.5.4-.9.9-.9h3.2c.5 0 .9.4.9.9V5M4.5 5l.8 11.2c.06.75.65 1.3 1.4 1.3h4.6c.75 0 1.34-.55 1.4-1.3L13.5 5M7.2 8.2v6.3M9 8.2v6.3M10.8 8.2v6.3" stroke="currentColor" strokeWidth="1.25" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
              </button>
            </div>
            <button
              type="button"
              className="rec-edit__btn rec-edit__btn--primary"
              onClick={() => {
                stopPreview();
                setMode("recorded");
              }}
            >
              Готово
            </button>
          </div>
        </div>
      </div>
    );
  }

  // ---------- Плавающая HUD-панель «Запись звука» (312×150 пт)
  const shownMs = mode === "recording" ? liveMs : mode === "recorded" ? (playing ? playheadMs : durationMs) : 0;
  const headerTitle = mode === "idle" ? "Запись звука" : `Запись звука — ${formatRecordClock(shownMs)}`;

  const renderWaveBars = () => {
    const cy = 30;
    const maxHalf = 21;
    if (mode === "recording") {
      const center = PANEL_WIDTH / 2;
      const visible = Math.floor(center / BAR_STEP_PX);
      const slice = livePeaks.slice(-visible);
      return slice.map((p, i) => {
        const x = Math.round(center - (slice.length - i) * BAR_STEP_PX);
        const h = Math.max(2, Math.round(p * maxHalf));
        return <rect key={i} className="rec-audio__bar" x={x} y={cy - h} width={1} height={h * 2} shapeRendering="crispEdges" />;
      });
    }
    if (mode === "recorded") {
      const center = PANEL_WIDTH / 2;
      const playheadPx = (playheadMs / 1000) * WAVE_PX_PER_SEC;
      return recordedPeaks.map((p, i) => {
        const barPx = (i + 0.5) * BAR_STEP_PX;
        const x = Math.round(center + (barPx - playheadPx));
        if (x < -2 || x > PANEL_WIDTH + 2) return null;
        const h = Math.max(2, Math.round(p * maxHalf));
        return <rect key={i} className="rec-audio__bar" x={x} y={cy - h} width={1} height={h * 2} shapeRendering="crispEdges" />;
      });
    }
    return null;
  };

  return (
    <div
      className="rec-audio"
      role="dialog"
      aria-label="Запись звука"
      style={{ transform: `translate(calc(-50% + ${offset.x}px), ${offset.y}px)` }}
    >
      <div className="rec-audio__header" onPointerDown={onHeaderPointerDown}>
        <button type="button" className="rec-audio__close" onClick={handleClose} aria-label="Закрыть панель записи звука">
          <svg width="7" height="7" viewBox="0 0 7 7" aria-hidden="true">
            <path d="M1 1l5 5M6 1L1 6" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
          </svg>
        </button>
        <span className="rec-audio__title">{headerTitle}</span>
        {mode === "recorded" ? (
          <button type="button" className="rec-audio__edit-btn" onClick={enterEdit}>
            Правка
          </button>
        ) : null}
      </div>

      <div className={`rec-audio__body ${error ? "rec-audio__body--error" : ""}`}>
        {mode === "idle" ? (
          <button type="button" className="rec-audio__record-idle" onClick={() => void startRecording()} aria-label="Начать запись">
            <span className="rec-audio__record-idle-dot" />
          </button>
        ) : (
          <>
            <div
              className={`rec-audio__wave-wrap ${mode === "recorded" ? "rec-audio__wave-wrap--scrub" : ""}`}
              onPointerDown={onWaveScrubDown}
            >
              <svg className="rec-audio__wave-svg" viewBox={`0 0 ${PANEL_WIDTH} 60`} preserveAspectRatio="none" aria-hidden="true">
                <line className="rec-audio__axis" x1="0" y1="30" x2={PANEL_WIDTH} y2="30" />
                {renderWaveBars()}
              </svg>
              <div className={`rec-audio__needle ${mode === "recording" ? "rec-audio__needle--recording" : ""}`} />
            </div>

            <div className="rec-audio__controls">
              {mode === "recording" ? (
                <button type="button" className="rec-audio__stop-btn" onClick={() => void stopRecording()} aria-label="Остановить запись">
                  <span className="rec-audio__stop-sq" />
                </button>
              ) : (
                <>
                  <button type="button" className="rec-audio__push" onClick={togglePreview}>
                    {playing ? "Стоп" : "Прослушать"}
                  </button>
                  <button
                    type="button"
                    className="rec-audio__record-small"
                    onClick={() => void startRecording()}
                    aria-label="Записать с текущей позиции"
                    title="Дозаписать или перезаписать с текущей позиции"
                  >
                    <span className="rec-audio__record-small-dot" />
                  </button>
                  <button type="button" className="rec-audio__push" onClick={() => void handleInsert()} disabled={inserting}>
                    Вставить
                  </button>
                </>
              )}
            </div>
          </>
        )}

        {error ? (
          <div className="rec-audio__error" role="alert">
            {error}
          </div>
        ) : null}
      </div>
    </div>
  );
}
