// Панель студии записи показа в стиле Keynote 14:
// обратный отсчёт 3-2-1, запись/остановка, предпросмотр с полосой прокрутки
// и отметками слайдов, перезапись с выбранного места, отключение микрофона,
// живой индикатор уровня звука и кнопка «Очистить».
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { getCurrentWebviewWindow } from "@tauri-apps/api/webviewWindow";

import type { ShowRecording } from "../bindings/ShowRecording";
import { core } from "../core/api";
import type { AudioClip } from "../editor/logic/audioRecorder";
import { sendNav, type ShowRequest, type ShowState } from "./channel";
import type { ShowDeck, ShowPosition } from "./navigation";
import {
  clampScrubMs,
  formatRecordingTime,
  positionAt,
  slideMarkers,
} from "./recording";
import { RecordingPlayer, ShowRecorder, type RecordedVoice } from "./recordingSession";
import { saveRecording } from "./ShowWindow";
import {
  decodeVoiceClip,
  encodeVoiceWav,
  loadVoice,
  spliceVoiceClips,
  startMicMonitor,
  startVoice,
  type LiveVoiceRecorder,
  type MicMonitor,
  type StartVoiceOptions,
} from "./voice";

export type StudioPhase = "idle" | "countdown" | "recording" | "preview";

export interface RecordingStudioDeps {
  now?: () => number;
  countdownStepMs?: number;
  startVoice?: (opts?: StartVoiceOptions) => Promise<LiveVoiceRecorder | null>;
  startMicMonitor?: (onLevel: (level: number) => void, initialMuted?: boolean) => Promise<MicMonitor | null>;
  loadVoice?: (doc: string, media: string) => Promise<HTMLAudioElement | null>;
  decodeVoiceClip?: (doc: string, media: string) => Promise<AudioClip | null>;
  saveRecording?: (doc: string, rec: ShowRecording, voice: RecordedVoice | null) => Promise<ShowRecording>;
  clearRecording?: (doc: string) => Promise<void>;
  sendNav?: (req: ShowRequest) => Promise<void>;
  /** Подписка на закрытие окна студии (для сохранения идущей записи). */
  onCloseRequested?: (handler: () => void) => () => void;
  /** Подтвердить окну, что запрос на закрытие принят (отменяет запасной таймер Rust). */
  ackClose?: () => Promise<void>;
}

export interface RecordingStudioBarProps {
  doc: string;
  deck: ShowDeck;
  state: ShowState | null;
  recording: ShowRecording | null;
  /** Сигнал родителю: активна ли запись/отсчёт/предпросмотр (для блокировки лишних кликов и рамки REC). */
  onPhaseChange?: (phase: StudioPhase) => void;
  /** Закрыть студию записи (вызывается после сохранения активной записи). */
  onExit: () => void;
  /** Подменить зависимости в модульных и браузерных тестах. */
  deps?: RecordingStudioDeps;
}

type ConfirmKind = "overwrite" | "clear" | null;

export function RecordingStudioBar({
  doc,
  deck,
  state,
  recording: externalRecording,
  onPhaseChange,
  onExit,
  deps,
}: RecordingStudioBarProps) {
  const depsRef = useRef(deps);
  depsRef.current = deps;
  const nowFn = useCallback(() => (depsRef.current?.now ?? (() => performance.now()))(), []);
  const countdownStepMs = deps?.countdownStepMs ?? 1000;
  const startVoiceFn = useCallback((opts?: StartVoiceOptions) => (depsRef.current?.startVoice ?? startVoice)(opts), []);
  const startMicMonitorFn = useCallback(
    (onLevel: (level: number) => void, initialMuted?: boolean) =>
      (depsRef.current?.startMicMonitor ?? startMicMonitor)(onLevel, initialMuted),
    [],
  );
  const loadVoiceFn = useCallback((docId: string, media: string) => (depsRef.current?.loadVoice ?? loadVoice)(docId, media), []);
  const decodeVoiceClipFn = useCallback(
    (docId: string, media: string) => (depsRef.current?.decodeVoiceClip ?? decodeVoiceClip)(docId, media),
    [],
  );
  const saveRecordingFn = useCallback(
    (docId: string, rec: ShowRecording, voice: RecordedVoice | null) =>
      (depsRef.current?.saveRecording ?? saveRecording)(docId, rec, voice),
    [],
  );
  const clearRecordingFn = useCallback(
    (docId: string) =>
      (depsRef.current?.clearRecording ?? (async (id: string) => {
        await core.execute(id, { type: "setRecording", recording: null });
      }))(docId),
    [],
  );
  const sendNavFn = useCallback((req: ShowRequest) => (depsRef.current?.sendNav ?? sendNav)(req), []);
  const ackCloseFn = useCallback(async () => {
    if (depsRef.current?.ackClose) {
      await depsRef.current.ackClose();
      return;
    }
    try {
      await invoke("show_ack_close");
    } catch {
      // вне Tauri (браузерные/юнит-тесты)
    }
  }, []);

  const [recording, setRecording] = useState<ShowRecording | null>(externalRecording);
  const [phase, setPhase] = useState<StudioPhase>("idle");
  const [countdown, setCountdown] = useState<3 | 2 | 1 | null>(null);
  const [playheadMs, setPlayheadMs] = useState(0);
  const [liveDurationMs, setLiveDurationMs] = useState(externalRecording?.durationMs ?? 0);
  const [muted, setMuted] = useState(false);
  const [micAvailable, setMicAvailable] = useState(true);
  const [micLevel, setMicLevel] = useState(0);
  const [micNotice, setMicNotice] = useState<string | null>(null);
  const [confirm, setConfirm] = useState<ConfirmKind>(null);
  const [saving, setSaving] = useState(false);

  // Синхронизировать внешнюю запись документа (когда документ загрузился или обновился).
  useEffect(() => {
    setRecording(externalRecording);
    if (phase === "idle") {
      setLiveDurationMs(externalRecording?.durationMs ?? 0);
      setPlayheadMs((prev) => clampScrubMs(prev, externalRecording?.durationMs ?? 0));
    }
  }, [externalRecording, phase]);

  useEffect(() => {
    onPhaseChange?.(phase);
  }, [phase, onPhaseChange]);

  const phaseRef = useRef<StudioPhase>(phase);
  phaseRef.current = phase;
  const stateRef = useRef<ShowState | null>(state);
  stateRef.current = state;
  const deckRef = useRef<ShowDeck>(deck);
  deckRef.current = deck;
  /** Прыжок показа — и по id слайда: номера у окна показа могли сдвинуться от правок. */
  const jumpTo = useCallback(
    (pos: ShowPosition) => void sendNavFn({ jump: pos, slideId: deckRef.current.slides[pos.slide]?.id }),
    [sendNavFn],
  );
  const mutedRef = useRef(muted);
  mutedRef.current = muted;
  const recordingRef = useRef<ShowRecording | null>(recording);
  recordingRef.current = recording;
  const onExitRef = useRef(onExit);
  onExitRef.current = onExit;

  const countdownTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const startGenRef = useRef(0);
  const closingRef = useRef(false);
  const savingPromiseRef = useRef<Promise<void> | null>(null);
  const recordTickRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const previewTickRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const recorderRef = useRef<ShowRecorder | null>(null);
  const voiceRecorderRef = useRef<LiveVoiceRecorder | null>(null);
  const baseVoiceClipPromiseRef = useRef<Promise<AudioClip | null> | null>(null);
  const recordStartMsRef = useRef(0);
  const micMonitorRef = useRef<MicMonitor | null>(null);

  const previewPlayerRef = useRef<RecordingPlayer | null>(null);
  const previewAudioRef = useRef<HTMLAudioElement | null>(null);
  const lastObservedStateRef = useRef<ShowState | null>(null);

  // Наблюдать за новыми сменами слайда/шага во время активной записи.
  useEffect(() => {
    if (phase !== "recording" || !recorderRef.current || !state) return;
    if (state === lastObservedStateRef.current) return;
    lastObservedStateRef.current = state;
    recorderRef.current.observe(state.position, state.ended, state.slideId);
  }, [phase, state]);

  // Живой индикатор микрофона в покое (до старта записи).
  useEffect(() => {
    if (phase !== "idle") {
      void micMonitorRef.current?.stop();
      micMonitorRef.current = null;
      return;
    }
    let cancelled = false;
    void startMicMonitorFn((lvl) => {
      if (!cancelled) setMicLevel(lvl);
    }, mutedRef.current).then((mon) => {
      if (cancelled) {
        void mon?.stop();
        return;
      }
      micMonitorRef.current = mon;
      setMicAvailable(Boolean(mon));
    });
    return () => {
      cancelled = true;
      void micMonitorRef.current?.stop();
      micMonitorRef.current = null;
    };
  }, [phase, startMicMonitorFn]);

  const stopPreviewInternal = useCallback((finalMs?: number) => {
    if (previewTickRef.current) {
      clearInterval(previewTickRef.current);
      previewTickRef.current = null;
    }
    previewPlayerRef.current?.stop();
    previewPlayerRef.current = null;
    const audio = previewAudioRef.current;
    if (audio) {
      audio.pause();
      if (audio.src.startsWith("blob:")) URL.revokeObjectURL(audio.src);
      previewAudioRef.current = null;
    }
    if (finalMs !== undefined) setPlayheadMs(finalMs);
    if (phaseRef.current === "preview") setPhase("idle");
  }, []);

  const cancelCountdownInternal = useCallback(() => {
    startGenRef.current += 1;
    if (countdownTimerRef.current) {
      clearTimeout(countdownTimerRef.current);
      countdownTimerRef.current = null;
    }
    baseVoiceClipPromiseRef.current = null;
    setCountdown(null);
    if (phaseRef.current === "countdown") setPhase("idle");
  }, []);

  const finishRecordingInternal = useCallback(async () => {
    if (recordTickRef.current) {
      clearInterval(recordTickRef.current);
      recordTickRef.current = null;
    }
    const rec = recorderRef.current;
    const vr = voiceRecorderRef.current;
    const baseClipPromise = baseVoiceClipPromiseRef.current;
    const fromMs = recordStartMsRef.current;
    const prevRec = recordingRef.current;

    recorderRef.current = null;
    voiceRecorderRef.current = null;
    baseVoiceClipPromiseRef.current = null;
    setPhase("idle");
    setMicLevel(0);

    if (!rec) return;
    setSaving(true);
    const task = (async () => {
      try {
        const recordedClip = vr ? await vr.stopClip() : null;
        const baseClip = fromMs > 0 && baseClipPromise ? await baseClipPromise : null;
        if (fromMs > 0 && prevRec?.audio && !baseClip) {
          setMicNotice("Не удалось загрузить прежний голос — сохранён только новый фрагмент.");
        }
        const mergedClip = spliceVoiceClips(baseClip, fromMs, recordedClip);
        const voice = mergedClip ? encodeVoiceWav(mergedClip) : null;

        await rec.finish(async (nextRec) => {
          const saved = await saveRecordingFn(doc, nextRec, voice);
          setRecording(saved);
          setLiveDurationMs(saved.durationMs);
          setPlayheadMs(saved.durationMs);
        });
      } catch (e) {
        console.error("Запись показа не сохранилась:", e);
        if (prevRec) {
          setLiveDurationMs(prevRec.durationMs);
        }
      } finally {
        setSaving(false);
      }
    })();
    savingPromiseRef.current = task;
    try {
      await task;
    } finally {
      if (savingPromiseRef.current === task) {
        savingPromiseRef.current = null;
      }
    }
  }, [doc, saveRecordingFn]);

  // Очистка ресурсов при размонтировании окна.
  useEffect(() => {
    return () => {
      startGenRef.current += 1;
      if (countdownTimerRef.current) clearTimeout(countdownTimerRef.current);
      if (recordTickRef.current) clearInterval(recordTickRef.current);
      if (previewTickRef.current) clearInterval(previewTickRef.current);
      previewPlayerRef.current?.stop();
      const audio = previewAudioRef.current;
      if (audio) {
        audio.pause();
        if (audio.src.startsWith("blob:")) URL.revokeObjectURL(audio.src);
      }
      void micMonitorRef.current?.stop();
      void voiceRecorderRef.current?.stopClip();
    };
  }, []);

  const beginLiveRecording = useCallback(
    async (fromMs: number, gen: number) => {
      if (startGenRef.current !== gen || phaseRef.current !== "countdown") return;
      // Остановить фоновый монитор микрофона, чтобы освободить вход под запись.
      await micMonitorRef.current?.stop();
      micMonitorRef.current = null;
      if (startGenRef.current !== gen || phaseRef.current !== "countdown") return;

      setMicNotice(null);
      const vr = await startVoiceFn({
        initialMuted: mutedRef.current,
        onLevel: (lvl) => setMicLevel(lvl),
        onError: () => setMicNotice("Микрофон недоступен — записываются только переходы слайдов."),
      });
      // Сверяем номер запуска после await: отмена + быстрый повторный старт не должны перехватить чужой запуск.
      if (startGenRef.current !== gen || phaseRef.current !== "countdown") {
        void vr?.stopClip();
        return;
      }
      setMicAvailable(Boolean(vr));

      voiceRecorderRef.current = vr;
      recordStartMsRef.current = fromMs;
      const recorder = new ShowRecorder(() => deckRef.current, nowFn, null, {
        offsetMs: fromMs,
        base: fromMs > 0 ? recordingRef.current : null,
      });
      recorderRef.current = recorder;

      // Сразу зафиксировать текущий слайд в момент старта записи:
      // при перезаписи с места отталкиваемся от позиции записи в `fromMs`, чтобы не записать устаревший кадр.
      const existing = recordingRef.current;
      const initialPos =
        existing && fromMs > 0
          ? positionAt(existing, deckRef.current, fromMs) ?? stateRef.current?.position ?? null
          : stateRef.current?.position ?? (deckRef.current.slides.length > 0 ? { slide: 0, step: 0 } : null);
      if (initialPos) {
        recorder.observe(initialPos, false);
      }
      lastObservedStateRef.current = stateRef.current;

      setCountdown(null);
      setPhase("recording");
      setPlayheadMs(fromMs);
      setLiveDurationMs(fromMs);

      recordTickRef.current = setInterval(() => {
        const cur = recorderRef.current;
        if (!cur) return;
        const ms = cur.elapsedMs();
        setPlayheadMs(ms);
        setLiveDurationMs(ms);
      }, 100);
    },
    [nowFn, startVoiceFn],
  );

  const startCountdownAt = useCallback(
    (fromMs: number) => {
      stopPreviewInternal();
      setConfirm(null);
      if (countdownTimerRef.current) {
        clearTimeout(countdownTimerRef.current);
        countdownTimerRef.current = null;
      }
      const gen = ++startGenRef.current;

      // Перейти на нужный слайд и шаг перед обратным отсчётом.
      const existing = recordingRef.current;
      const targetPos: ShowPosition | null =
        existing && fromMs > 0 ? positionAt(existing, deckRef.current, fromMs) : { slide: 0, step: 0 };
      if (targetPos) {
        jumpTo(targetPos);
      }

      // Пока идёт 3-2-1, заранее декодируем прежний голос (если перезапись с середины).
      if (existing && fromMs > 0 && existing.audio) {
        baseVoiceClipPromiseRef.current = decodeVoiceClipFn(doc, existing.audio);
      } else {
        baseVoiceClipPromiseRef.current = null;
      }

      setPlayheadMs(fromMs);
      setPhase("countdown");
      setCountdown(3);

      const step = (remaining: 3 | 2 | 1) => {
        setCountdown(remaining);
        countdownTimerRef.current = setTimeout(() => {
          if (startGenRef.current !== gen || phaseRef.current !== "countdown") return;
          if (remaining === 3) step(2);
          else if (remaining === 2) step(1);
          else {
            countdownTimerRef.current = null;
            void beginLiveRecording(fromMs, gen);
          }
        }, countdownStepMs);
      };
      step(3);
    },
    [beginLiveRecording, countdownStepMs, decodeVoiceClipFn, doc, sendNavFn, jumpTo, stopPreviewInternal],
  );

  const handleRecordClick = useCallback(() => {
    if (saving) return;
    if (phase === "countdown") {
      cancelCountdownInternal();
      return;
    }
    if (phase === "recording") {
      void finishRecordingInternal();
      return;
    }
    if (phase === "preview") {
      stopPreviewInternal();
    }
    if (recording) {
      setConfirm("overwrite");
      return;
    }
    startCountdownAt(0);
  }, [cancelCountdownInternal, finishRecordingInternal, phase, recording, saving, startCountdownAt, stopPreviewInternal]);

  const handlePreviewToggle = useCallback(async () => {
    if (!recording || saving || phase === "countdown" || phase === "recording") return;
    if (phase === "preview") {
      stopPreviewInternal();
      return;
    }
    const startMs = playheadMs >= Math.max(0, recording.durationMs - 50) ? 0 : playheadMs;
    const startPos = positionAt(recording, deckRef.current, startMs);
    if (startPos) {
      jumpTo(startPos);
    }
    setPlayheadMs(startMs);
    setPhase("preview");

    const audio = recording.audio ? await loadVoiceFn(doc, recording.audio) : null;
    if (phaseRef.current !== "preview") {
      if (audio) {
        audio.pause();
        if (audio.src.startsWith("blob:")) URL.revokeObjectURL(audio.src);
      }
      return;
    }
    if (audio) {
      previewAudioRef.current = audio;
      try {
        audio.currentTime = startMs / 1000;
      } catch {
        // метаданные ещё не готовы — перемотаем после загрузки
      }
      await audio.play().catch((e) => console.warn("Предпросмотр голоса не запустился:", e));
    }
    if (phaseRef.current !== "preview") return;

    const wallStart = nowFn();
    const elapsed = () => {
      const a = previewAudioRef.current;
      if (a && !a.paused && !a.ended && Number.isFinite(a.currentTime)) {
        return Math.max(startMs, a.currentTime * 1000);
      }
      return startMs + (nowFn() - wallStart);
    };

    const player = new RecordingPlayer(
      recording,
      () => deckRef.current,
      {
        get position() {
          return stateRef.current?.position ?? startPos;
        },
        next: () => void sendNavFn("next"),
        jump: (to) => jumpTo(to),
      },
      elapsed,
      undefined,
      () => stopPreviewInternal(recording.durationMs),
    );
    previewPlayerRef.current = player;
    player.start();

    previewTickRef.current = setInterval(() => {
      if (phaseRef.current !== "preview") return;
      const ms = clampScrubMs(elapsed(), recording.durationMs);
      setPlayheadMs(ms);
      if (ms >= recording.durationMs) {
        stopPreviewInternal(recording.durationMs);
      }
    }, 50);
  }, [doc, loadVoiceFn, nowFn, phase, playheadMs, recording, saving, sendNavFn, jumpTo, stopPreviewInternal]);

  const handleScrub = useCallback(
    (rawMs: number) => {
      if (!recording || phase === "countdown" || phase === "recording") return;
      const ms = clampScrubMs(rawMs, recording.durationMs);
      if (phase === "preview") stopPreviewInternal(ms);
      else setPlayheadMs(ms);
      const pos = positionAt(recording, deckRef.current, ms);
      if (pos) jumpTo(pos);
    },
    [phase, recording, sendNavFn, jumpTo, stopPreviewInternal],
  );

  const handleToggleMute = useCallback(() => {
    setMuted((prev) => {
      const next = !prev;
      mutedRef.current = next;
      voiceRecorderRef.current?.setMuted(next);
      micMonitorRef.current?.setMuted(next);
      if (next) setMicLevel(0);
      return next;
    });
  }, []);

  const handleConfirmClear = useCallback(async () => {
    setConfirm(null);
    stopPreviewInternal(0);
    setSaving(true);
    try {
      await clearRecordingFn(doc);
      setRecording(null);
      setLiveDurationMs(0);
      setPlayheadMs(0);
      if (deckRef.current.slides.length > 0) {
        jumpTo({ slide: 0, step: 0 });
      }
    } catch (e) {
      console.error("Не удалось очистить запись:", e);
    } finally {
      setSaving(false);
    }
  }, [clearRecordingFn, doc, sendNavFn, jumpTo, stopPreviewInternal]);

  const handleExitClick = useCallback(async () => {
    if (closingRef.current) return;
    if (phaseRef.current === "countdown") {
      cancelCountdownInternal();
      return;
    }
    if (phaseRef.current === "preview") {
      stopPreviewInternal();
      return;
    }
    closingRef.current = true;
    void ackCloseFn();
    try {
      if (phaseRef.current === "recording") {
        await finishRecordingInternal();
      } else if (savingPromiseRef.current) {
        await savingPromiseRef.current;
      }
    } catch (e) {
      console.error("Ошибка сохранения записи при выходе:", e);
    } finally {
      onExitRef.current();
    }
  }, [ackCloseFn, cancelCountdownInternal, finishRecordingInternal, stopPreviewInternal]);

  // Горячие клавиши студии записи: M — микрофон, Esc — отмена диалога / отсчёта / предпросмотра / выход.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target instanceof Element ? e.target : null;
      if (target?.closest("input, textarea, [contenteditable='true']")) return;
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopImmediatePropagation();
        if (closingRef.current) return;
        if (confirm) {
          setConfirm(null);
        } else {
          void handleExitClick();
        }
        return;
      }
      if (!e.metaKey && !e.ctrlKey && !e.altKey && (e.key === "m" || e.key === "M" || e.key === "ь" || e.key === "Ь")) {
        e.preventDefault();
        handleToggleMute();
        return;
      }
      if (e.key === " " && phaseRef.current === "preview") {
        e.preventDefault();
        e.stopImmediatePropagation();
        void handlePreviewToggle();
      }
    };
    // capture=true, чтобы Esc в студии перехватывался до общего обработчика окна докладчика.
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [confirm, handleExitClick, handlePreviewToggle, handleToggleMute]);

  const handleWindowClose = useCallback(async () => {
    void ackCloseFn();
    if (closingRef.current) return;
    closingRef.current = true;
    try {
      if (phaseRef.current === "countdown") cancelCountdownInternal();
      if (phaseRef.current === "preview") stopPreviewInternal();
      if (phaseRef.current === "recording") {
        await finishRecordingInternal();
      } else if (savingPromiseRef.current) {
        await savingPromiseRef.current;
      }
    } catch (e) {
      console.error("Ошибка сохранения записи при закрытии окна:", e);
    } finally {
      onExitRef.current();
    }
  }, [ackCloseFn, cancelCountdownInternal, finishRecordingInternal, stopPreviewInternal]);

  const handleWindowCloseRef = useRef<() => Promise<void>>(handleWindowClose);
  handleWindowCloseRef.current = handleWindowClose;

  // При закрытии окна студии (красная кнопка окна / ⌘W) — одна подписка за всё время жизни компонента.
  useEffect(() => {
    const custom = depsRef.current?.onCloseRequested;
    if (custom) {
      return custom(() => {
        void handleWindowCloseRef.current();
      });
    }
    let disposed = false;
    let unlisten: (() => void) | undefined;
    try {
      void getCurrentWebviewWindow()
        .listen("show-close-requested", () => {
          if (!disposed) void handleWindowCloseRef.current();
        })
        .then((fn) => {
          if (disposed) fn();
          else unlisten = fn;
        })
        .catch(() => {});
    } catch {
      // вне Tauri (браузерные/юнит-тесты)
    }
    return () => {
      disposed = true;
      unlisten?.();
    };
  }, []);

  const durationMs = phase === "recording" ? Math.max(liveDurationMs, playheadMs) : recording?.durationMs ?? 0;
  const markers = useMemo(() => (recording ? slideMarkers(recording, deck) : []), [recording, deck]);
  const progressPct = durationMs > 0 ? Math.min(100, Math.max(0, (playheadMs / durationMs) * 100)) : 0;
  const micOff = muted || !micAvailable;
  const meterPct = muted ? 0 : Math.min(100, Math.max(0, Math.round(micLevel * 100)));
  const canScrub = Boolean(recording && recording.durationMs > 0 && phase !== "recording" && phase !== "countdown" && !saving);

  const handleRewind = useCallback(() => {
    if (!recording || phase === "recording" || phase === "countdown" || saving) return;
    handleScrub(0);
  }, [handleScrub, phase, recording, saving]);

  return (
    <>
      {phase === "countdown" && countdown !== null && (
        <div className="rec-studio__countdown" role="status" aria-live="assertive" aria-label={`Запись начнётся через ${countdown}`}>
          <div className="rec-studio__countdown-row" aria-hidden="true">
            {([3, 2, 1] as const).map((n) => (
              <span
                key={n}
                className={`rec-studio__countdown-num${countdown === n ? " rec-studio__countdown-num--active" : ""}`}
              >
                {n}
              </span>
            ))}
            <span className="rec-studio__countdown-dot" />
          </div>
        </div>
      )}

      {confirm && (
        <div className="rec-studio__modal-layer" role="dialog" aria-modal="true" aria-label={confirm === "clear" ? "Очистить запись" : "Перезаписать слайд-шоу"}>
          <div className="rec-studio__modal">
            <h3 className="rec-studio__modal-title">
              {confirm === "clear"
                ? "Вы действительно хотите очистить запись?"
                : "Вы действительно хотите выполнить перезапись от текущей точки?"}
            </h3>
            <p className="rec-studio__modal-body">
              {confirm === "clear"
                ? "Записанный голос и тайминги переходов будут удалены."
                : "Текущая запись будет заменена от этой точки до конца."}
            </p>
            <div className="rec-studio__modal-actions">
              <button type="button" className="rec-studio__btn" onClick={() => setConfirm(null)}>
                Отменить
              </button>
              <button
                type="button"
                className="rec-studio__btn rec-studio__btn--primary"
                onClick={() => {
                  if (confirm === "clear") void handleConfirmClear();
                  else startCountdownAt(playheadMs);
                }}
              >
                {confirm === "clear" ? "Очистить" : "Записать"}
              </button>
            </div>
          </div>
        </div>
      )}

      <footer className={`rec-studio__bar${phase === "recording" ? " rec-studio__bar--live" : ""}`} aria-label="Панель записи слайд-шоу">
        {/* Слева направо как в Keynote 14.5: пилюля уровня микрофона → кнопка микрофона → капсула |< ▶ ● → широкая шкала → корзина. */}
        <div className="rec-studio__audio">
          <div
            className={`rec-studio__meter${muted ? " rec-studio__meter--muted" : ""}`}
            role="meter"
            aria-label="Уровень микрофона"
            aria-valuemin={0}
            aria-valuemax={100}
            aria-valuenow={meterPct}
          >
            <span className="rec-studio__meter-fill" style={{ width: `${meterPct}%` }} />
          </div>

          <button
            type="button"
            className={`rec-studio__icon-btn${micOff ? " rec-studio__icon-btn--muted" : ""}`}
            onClick={handleToggleMute}
            aria-pressed={muted}
            title={muted ? "Включить микрофон (M)" : !micAvailable ? "Микрофон недоступен (M)" : "Отключить микрофон (M)"}
            aria-label={muted ? "Включить микрофон" : "Отключить микрофон"}
          >
            {micOff ? (
              <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
                <rect x="7" y="2.5" width="6" height="9" rx="3" fill="none" stroke="currentColor" strokeWidth="1.3" />
                <path d="M4.8 9.8a5.2 5.2 0 0 0 10.4 0M10 15v2.4M7.2 17.5h5.6" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
                <path d="M3 16.5L17 2.5" stroke={muted ? "#ff453a" : "currentColor"} strokeWidth="1.5" strokeLinecap="round" />
              </svg>
            ) : (
              <svg viewBox="0 0 20 20" width="18" height="18" aria-hidden="true">
                <rect x="7" y="2.5" width="6" height="9" rx="3" fill="none" stroke="currentColor" strokeWidth="1.3" />
                <path d="M4.8 9.8a5.2 5.2 0 0 0 10.4 0M10 15v2.4M7.2 17.5h5.6" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
              </svg>
            )}
          </button>
        </div>

        <div className="rec-studio__transport">
          <button
            type="button"
            className="rec-studio__cap-btn"
            onClick={handleRewind}
            disabled={!recording || phase === "recording" || phase === "countdown" || saving}
            title="Перейти в начало записи"
            aria-label="Перейти в начало записи"
          >
            <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
              <rect x="2.5" y="3" width="1.8" height="10" rx="0.5" fill="currentColor" />
              <path d="M13 3L5.2 8L13 13Z" fill="currentColor" />
            </svg>
          </button>

          <button
            type="button"
            className={`rec-studio__cap-btn${phase === "preview" ? " rec-studio__cap-btn--on" : ""}`}
            onClick={() => void handlePreviewToggle()}
            disabled={!recording || phase === "recording" || phase === "countdown" || saving}
            title={phase === "preview" ? "Пауза" : "Предпросмотр записи"}
            aria-label={phase === "preview" ? "Пауза" : "Предпросмотр записи"}
          >
            {phase === "preview" || phase === "recording" ? (
              <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
                <rect x="3.5" y="3" width="3" height="10" rx="0.6" fill="currentColor" />
                <rect x="9.5" y="3" width="3" height="10" rx="0.6" fill="currentColor" />
              </svg>
            ) : (
              <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true">
                <path d="M4 2.5L13.5 8L4 13.5Z" fill="currentColor" />
              </svg>
            )}
          </button>

          <button
            type="button"
            className={`rec-studio__cap-btn rec-studio__rec-btn${phase === "recording" || phase === "countdown" ? " rec-studio__rec-btn--active" : ""}`}
            onClick={handleRecordClick}
            disabled={saving}
            title={
              phase === "recording"
                ? "Остановить запись"
                : phase === "countdown"
                  ? "Отменить обратный отсчёт"
                  : recording && playheadMs > 0
                    ? `Перезаписать с ${formatRecordingTime(playheadMs)}`
                    : "Начать запись"
            }
            aria-label={
              phase === "recording"
                ? "Остановить запись"
                : phase === "countdown"
                  ? "Отменить обратный отсчёт"
                  : recording && playheadMs > 0
                    ? "Перезаписать с текущей позиции"
                    : "Начать запись"
            }
          >
            <span className="rec-studio__rec-dot" />
          </button>
        </div>

        <div className="rec-studio__timeline">
          <div className={`rec-studio__track-wrap${!canScrub ? " rec-studio__track-wrap--disabled" : ""}`}>
            <div className="rec-studio__track">
              {phase === "recording" ? (
                <span className="rec-studio__track-label">Запись…</span>
              ) : (
                <>
                  {recording && (
                    <div
                      className="rec-studio__fill"
                      style={{ width: `${progressPct}%` }}
                    />
                  )}
                  {durationMs > 0 &&
                    markers.map((m) => (
                      <span
                        key={`${m.slideId}-${m.atMs}`}
                        className="rec-studio__marker"
                        style={{ left: `${Math.min(100, (m.atMs / durationMs) * 100)}%` }}
                        title={`Слайд ${m.slideIndex + 1}`}
                      />
                    ))}
                </>
              )}
            </div>
            {canScrub && (
              <svg
                className="rec-studio__playhead"
                style={{ left: `${progressPct}%` }}
                viewBox="0 0 16 18"
                width="14"
                height="16"
                aria-hidden="true"
              >
                <path
                  d="M2.5 1.5h11a1 1 0 0 1 1 1v7.6a2 2 0 0 1-.8 1.6l-4.9 3.7a1.3 1.3 0 0 1-1.6 0l-4.9-3.7a2 2 0 0 1-.8-1.6V2.5a1 1 0 0 1 1-1Z"
                  fill="#1e2432"
                  stroke="#9098a8"
                  strokeWidth="1.2"
                />
              </svg>
            )}
            <input
              type="range"
              className="rec-studio__scrubber"
              min={0}
              max={Math.max(1, durationMs)}
              value={Math.min(playheadMs, Math.max(1, durationMs))}
              disabled={!canScrub}
              title={recording ? `${formatRecordingTime(playheadMs)} / ${formatRecordingTime(durationMs)}` : undefined}
              aria-label="Позиция записи"
              aria-valuetext={`${formatRecordingTime(playheadMs)} из ${formatRecordingTime(durationMs)}`}
              onChange={(e) => handleScrub(Number(e.target.value))}
            />
          </div>
          <span className="rec-studio__sr-time" aria-live="off">
            <span data-testid="rec-current-time">{formatRecordingTime(playheadMs)}</span>
            <span data-testid="rec-total-time">{formatRecordingTime(durationMs)}</span>
          </span>
        </div>

        <button
          type="button"
          className="rec-studio__clear-btn"
          disabled={!recording || phase === "recording" || phase === "countdown" || saving}
          title="Очистить запись"
          aria-label="Очистить запись"
          onClick={() => setConfirm("clear")}
        >
          <svg viewBox="0 0 18 20" width="16" height="18" aria-hidden="true">
            <path
              d="M2.5 5h13M6.5 5V3.5A1.5 1.5 0 0 1 8 2h2a1.5 1.5 0 0 1 1.5 1.5V5M4.5 5l.8 11.6A1.5 1.5 0 0 0 6.8 18h4.4a1.5 1.5 0 0 0 1.5-1.4L13.5 5M7.5 8.5v6M10.5 8.5v6"
              fill="none"
              stroke="currentColor"
              strokeWidth="1.4"
              strokeLinecap="round"
              strokeLinejoin="round"
            />
          </svg>
        </button>

        {micNotice && (
          <div className="rec-studio__notice" role="status">
            <span>{micNotice}</span>
            <button type="button" className="rec-studio__notice-close" aria-label="Скрыть уведомление" onClick={() => setMicNotice(null)}>
              ×
            </button>
          </div>
        )}
      </footer>
    </>
  );
}
