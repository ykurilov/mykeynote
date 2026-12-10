// Голос для записи показа: захват с микрофона с живым отключением звука
// и индикатором уровня, точная склейка при перезаписи с выбранного места,
// декодирование и воспроизведение голоса из документа.
import {
  computeRmsLevel,
  concatChunks,
  encodeWav,
  micErrorMessage,
  resampleLinear,
  type AudioClip,
} from "../editor/logic/audioRecorder";
import type { RecordedVoice, VoiceRecorder } from "./recordingSession";

/** Частота дискретизации голоса показа: чистая речь при вдвое меньшем размере WAV (~2,6 МБ/мин). */
export const VOICE_SAMPLE_RATE = 22_050;

/** Максимальная длительность голосовой дорожки показа (60 минут ≈ 158 МБ WAV 22,05 кГц моно). */
export const MAX_SHOW_VOICE_MS = 60 * 60 * 1000;

export interface StartVoiceOptions {
  initialMuted?: boolean;
  onLevel?: (level: number) => void;
  onError?: (message: string) => void;
}

export interface LiveVoiceRecorder extends VoiceRecorder {
  setMuted(muted: boolean): void;
  isMuted(): boolean;
  /** Остановить захват и вернуть сырой моно-клип (для склейки с прежней записью). */
  stopClip(): Promise<AudioClip | null>;
}

export interface MicMonitor {
  setMuted(muted: boolean): void;
  stop(): Promise<void>;
}

/**
 * Склеить голос при перезаписи с момента `fromMs`:
 * - `fromMs <= 0` или без прежнего голоса — только новая запись `recorded`;
 * - `fromMs > 0` — оставить прежний голос до `fromMs` (с тишиной, если прежний короче)
 *   и приклеить `recorded` сразу после `fromMs` (с ресэмплингом при разной частоте);
 * - итоговая длина всегда ограничена `maxDurationMs` (по умолчанию `MAX_SHOW_VOICE_MS`).
 */
export function spliceVoiceClips(
  base: AudioClip | null,
  fromMs: number,
  recorded: AudioClip | null,
  maxDurationMs = MAX_SHOW_VOICE_MS,
): AudioClip | null {
  const cutMs = Math.max(0, Math.round(fromMs));
  const hasBase = Boolean(base && base.sampleRate > 0 && base.samples.length > 0);
  const hasRec = Boolean(recorded && recorded.sampleRate > 0 && recorded.samples.length > 0);
  const clampLen = (len: number, sr: number) =>
    maxDurationMs > 0 && Number.isFinite(maxDurationMs)
      ? Math.min(len, Math.max(0, Math.round((maxDurationMs / 1000) * sr)))
      : len;

  if (cutMs === 0 || !hasBase) {
    if (!hasRec || !recorded) return null;
    const sr = recorded.sampleRate;
    const prefixLen = cutMs === 0 ? 0 : Math.round((cutMs / 1000) * sr);
    const total = clampLen(prefixLen + recorded.samples.length, sr);
    if (total === 0) return null;
    if (prefixLen === 0 && total === recorded.samples.length) return recorded;
    const out = new Float32Array(total);
    const copyLen = Math.max(0, Math.min(recorded.samples.length, total - prefixLen));
    if (copyLen > 0) out.set(recorded.samples.subarray(0, copyLen), prefixLen);
    return { sampleRate: sr, samples: out };
  }

  const baseClip = base!;
  const sr = baseClip.sampleRate;
  const prefixLen = Math.round((cutMs / 1000) * sr);
  const tail = hasRec && recorded
    ? recorded.sampleRate === sr
      ? recorded.samples
      : resampleLinear(recorded.samples, recorded.sampleRate, sr)
    : new Float32Array(0);
  const total = clampLen(prefixLen + tail.length, sr);
  if (total === 0) return null;
  const out = new Float32Array(total);
  const keep = Math.min(prefixLen, baseClip.samples.length, total);
  if (keep > 0) out.set(baseClip.samples.subarray(0, keep), 0);
  const tailTake = Math.max(0, Math.min(tail.length, total - prefixLen));
  if (tailTake > 0) out.set(tail.subarray(0, tailTake), prefixLen);
  return { sampleRate: sr, samples: out };
}

/** Закодировать моно-клип голоса в компактный 16-битный WAV (22,05 кГц). Полная тишина не сохраняется; длина ограничена `maxDurationMs`. */
export function encodeVoiceWav(clip: AudioClip, maxDurationMs = MAX_SHOW_VOICE_MS): RecordedVoice | null {
  if (clip.sampleRate <= 0 || clip.samples.length === 0) return null;
  const targetRate = clip.sampleRate > VOICE_SAMPLE_RATE ? VOICE_SAMPLE_RATE : clip.sampleRate;
  let samples = targetRate === clip.sampleRate ? clip.samples : resampleLinear(clip.samples, clip.sampleRate, targetRate);
  if (maxDurationMs > 0 && Number.isFinite(maxDurationMs)) {
    const maxSamples = Math.max(0, Math.round((maxDurationMs / 1000) * targetRate));
    if (samples.length > maxSamples) samples = samples.subarray(0, maxSamples);
  }
  if (samples.length === 0) return null;
  let hasSound = false;
  for (let i = 0; i < samples.length; i++) {
    if (samples[i] !== 0) {
      hasSound = true;
      break;
    }
  }
  if (!hasSound) return null;
  const bytes = encodeWav({ sampleRate: targetRate, samples });
  return { bytes, mime: "audio/wav" };
}

/** Свести `AudioBuffer` (моно или стерео) к одному моно-каналу `AudioClip`. */
export function audioBufferToMonoClip(buffer: AudioBuffer): AudioClip {
  const len = buffer.length;
  const ch = buffer.numberOfChannels;
  if (ch <= 1) {
    const out = new Float32Array(len);
    if (ch === 1) out.set(buffer.getChannelData(0));
    return { sampleRate: buffer.sampleRate || VOICE_SAMPLE_RATE, samples: out };
  }
  const out = new Float32Array(len);
  const scale = 1 / ch;
  for (let c = 0; c < ch; c++) {
    const data = buffer.getChannelData(c);
    for (let i = 0; i < len; i++) out[i] += data[i] * scale;
  }
  return { sampleRate: buffer.sampleRate || VOICE_SAMPLE_RATE, samples: out };
}

function createAudioContext(): AudioContext | null {
  const Ctor =
    typeof window !== "undefined"
      ? window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext
      : undefined;
  return Ctor ? new Ctor() : null;
}

/**
 * Начать запись голоса с микрофона в моно PCM.
 * Поддерживает живое отключение микрофона (`setMuted`) без рассинхронизации с таймингами
 * и отдаёт живой уровень громкости `onLevel(0..1)`.
 * Нет микрофона или доступа — `null` (пишутся только тайминги).
 */
export async function startVoice(opts: StartVoiceOptions = {}): Promise<LiveVoiceRecorder | null> {
  if (typeof navigator === "undefined" || !navigator.mediaDevices?.getUserMedia) {
    return null;
  }
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch (e) {
    opts.onError?.(micErrorMessage(e));
    console.warn("Запись показа без голоса:", e);
    return null;
  }

  const ctx = createAudioContext();
  if (!ctx) {
    stream.getTracks().forEach((t) => t.stop());
    return null;
  }

  let source: MediaStreamAudioSourceNode | null = null;
  let processor: ScriptProcessorNode | null = null;
  let muteNode: GainNode | null = null;
  try {
    if (ctx.state === "suspended") {
      await ctx.resume().catch(() => {});
    }
    const sampleRate = ctx.sampleRate || 44100;
    const maxSamples = Math.round((MAX_SHOW_VOICE_MS / 1000) * sampleRate);
    source = ctx.createMediaStreamSource(stream);
    processor = ctx.createScriptProcessor(4096, 1, 1);
    muteNode = ctx.createGain();
    muteNode.gain.value = 0;

    const chunks: Float32Array[] = [];
    let totalSamples = 0;
    let muted = Boolean(opts.initialMuted);
    let stopped = false;

    processor.onaudioprocess = (ev) => {
      if (stopped || totalSamples >= maxSamples) return;
      const input = ev.inputBuffer.getChannelData(0);
      const take = Math.min(input.length, maxSamples - totalSamples);
      const frame = new Float32Array(take);
      if (!muted) {
        frame.set(take === input.length ? input : input.subarray(0, take));
        opts.onLevel?.(computeRmsLevel(frame));
      } else {
        opts.onLevel?.(0);
      }
      chunks.push(frame);
      totalSamples += take;
    };

    source.connect(processor);
    processor.connect(muteNode);
    muteNode.connect(ctx.destination);

    const stopClip = async (): Promise<AudioClip | null> => {
      if (!stopped) {
        stopped = true;
        if (processor) processor.onaudioprocess = null;
        try {
          source?.disconnect();
          processor?.disconnect();
          muteNode?.disconnect();
        } catch {
          // уже отключено
        }
        stream.getTracks().forEach((t) => t.stop());
        await ctx.close().catch(() => {});
        opts.onLevel?.(0);
      }
      if (chunks.length === 0) return null;
      const samples = concatChunks(chunks);
      chunks.length = 0;
      return samples.length > 0 ? { sampleRate, samples } : null;
    };

    return {
      setMuted(next: boolean) {
        muted = next;
        if (muted) opts.onLevel?.(0);
      },
      isMuted: () => muted,
      stopClip,
      async stop() {
        const clip = await stopClip();
        return clip ? encodeVoiceWav(clip) : null;
      },
    };
  } catch (e) {
    if (processor) processor.onaudioprocess = null;
    try {
      source?.disconnect();
      processor?.disconnect();
      muteNode?.disconnect();
    } catch {
      // откат
    }
    stream.getTracks().forEach((t) => t.stop());
    await ctx.close().catch(() => {});
    opts.onError?.(micErrorMessage(e));
    console.warn("Запись показа без голоса:", e);
    return null;
  }
}

/** Лёгкий индикатор уровня микрофона в режиме ожидания (до старта записи). */
export async function startMicMonitor(
  onLevel: (level: number) => void,
  initialMuted = false,
): Promise<MicMonitor | null> {
  if (typeof navigator === "undefined" || !navigator.mediaDevices?.getUserMedia) return null;
  let stream: MediaStream;
  try {
    stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  } catch {
    return null;
  }
  const ctx = createAudioContext();
  if (!ctx) {
    stream.getTracks().forEach((t) => t.stop());
    return null;
  }
  let source: MediaStreamAudioSourceNode | null = null;
  let processor: ScriptProcessorNode | null = null;
  let muteNode: GainNode | null = null;
  try {
    if (ctx.state === "suspended") await ctx.resume().catch(() => {});
    source = ctx.createMediaStreamSource(stream);
    processor = ctx.createScriptProcessor(2048, 1, 1);
    muteNode = ctx.createGain();
    muteNode.gain.value = 0;
    let muted = initialMuted;
    let stopped = false;
    processor.onaudioprocess = (ev) => {
      if (stopped) return;
      if (muted) {
        onLevel(0);
        return;
      }
      onLevel(computeRmsLevel(ev.inputBuffer.getChannelData(0)));
    };
    source.connect(processor);
    processor.connect(muteNode);
    muteNode.connect(ctx.destination);
    return {
      setMuted(next: boolean) {
        muted = next;
        if (muted) onLevel(0);
      },
      async stop() {
        if (stopped) return;
        stopped = true;
        if (processor) processor.onaudioprocess = null;
        try {
          source?.disconnect();
          processor?.disconnect();
          muteNode?.disconnect();
        } catch {
          // уже отключено
        }
        stream.getTracks().forEach((t) => t.stop());
        await ctx.close().catch(() => {});
        onLevel(0);
      },
    };
  } catch {
    stream.getTracks().forEach((t) => t.stop());
    await ctx.close().catch(() => {});
    return null;
  }
}

/** Звук записи из документа: через blob, чтобы плеер мог перематывать. */
export async function loadVoice(doc: string, media: string): Promise<HTMLAudioElement | null> {
  try {
    const res = await fetch(`mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(media)}`);
    if (!res.ok) return null;
    return new Audio(URL.createObjectURL(await res.blob()));
  } catch (e) {
    console.warn("Голос записи не загрузился:", e);
    return null;
  }
}

/** Декодировать сохранённый голос записи в моно-клип (для перезаписи с выбранного места). */
export async function decodeVoiceClip(doc: string, media: string): Promise<AudioClip | null> {
  const ctx = createAudioContext();
  if (!ctx) return null;
  try {
    const res = await fetch(`mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(media)}`);
    if (!res.ok) return null;
    const raw = await res.arrayBuffer();
    const decoded = await ctx.decodeAudioData(raw);
    return audioBufferToMonoClip(decoded);
  } catch (e) {
    console.warn("Не удалось разобрать прежний голос записи:", e);
    return null;
  } finally {
    await ctx.close().catch(() => {});
  }
}
