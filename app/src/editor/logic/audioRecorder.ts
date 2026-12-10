// Логика записи, правки (обрезка, дозапись/перезапись с позиции) и кодирования WAV
// для функции «Вставить › Запись звука» (как в Keynote 14).

/** Предел длительности одной записи звука (30 минут ≈ 158 МБ WAV 44,1 кГц моно). */
export const MAX_RECORD_MS = 30 * 60 * 1000;

export interface AudioClip {
  sampleRate: number;
  samples: Float32Array;
}

export function emptyClip(sampleRate = 44100): AudioClip {
  return { sampleRate, samples: new Float32Array(0) };
}

export function clipDurationMs(clip: AudioClip): number {
  if (clip.sampleRate <= 0 || clip.samples.length === 0) return 0;
  return Math.round((clip.samples.length / clip.sampleRate) * 1000);
}

export function concatChunks(chunks: readonly Float32Array[]): Float32Array {
  let total = 0;
  for (const c of chunks) total += c.length;
  const out = new Float32Array(total);
  let pos = 0;
  for (const c of chunks) {
    out.set(c, pos);
    pos += c.length;
  }
  return out;
}

/**
 * Ресэмплинг моно PCM с `fromRate` на `toRate`:
 * - при повышении частоты — линейная интерполяция;
 * - при понижении частоты (`toRate < fromRate`) — простое сглаживание окном
 *   шириной `fromRate / toRate` от наложения спектра (aliasing) с дробными краями.
 */
export function resampleLinear(samples: Float32Array, fromRate: number, toRate: number): Float32Array {
  if (samples.length === 0 || fromRate <= 0 || toRate <= 0 || fromRate === toRate) {
    return samples;
  }
  const outLen = Math.max(1, Math.round((samples.length * toRate) / fromRate));
  const out = new Float32Array(outLen);
  if (samples.length === 1 || outLen === 1) {
    let sum = 0;
    for (let i = 0; i < samples.length; i++) sum += samples[i];
    out.fill(sum / samples.length);
    return out;
  }
  if (toRate < fromRate) {
    // Понижение частоты: усредняем окно [start, end) в исходных сэмплах (box anti-aliasing filter).
    const step = samples.length / outLen;
    for (let i = 0; i < outLen; i++) {
      const start = i * step;
      const end = Math.min(samples.length, (i + 1) * step);
      const first = Math.floor(start);
      const last = Math.min(samples.length - 1, Math.floor(end));
      let acc = 0;
      let weight = 0;
      for (let j = first; j <= last; j++) {
        const lo = Math.max(start, j);
        const hi = Math.min(end, j + 1);
        const w = Math.max(0, hi - lo);
        if (w > 0) {
          acc += samples[j] * w;
          weight += w;
        }
      }
      out[i] = weight > 0 ? acc / weight : samples[Math.min(samples.length - 1, first)];
    }
    return out;
  }
  // Повышение частоты: линейная интерполяция.
  const ratio = (samples.length - 1) / (outLen - 1);
  for (let i = 0; i < outLen; i++) {
    const pos = i * ratio;
    const lo = Math.floor(pos);
    const hi = Math.min(samples.length - 1, lo + 1);
    const frac = pos - lo;
    out[i] = samples[lo] * (1 - frac) + samples[hi] * frac;
  }
  return out;
}

/**
 * Потоковая склейка записанных чанков прямо в итоговый буфер (без промежуточного
 * `concatChunks` и лишних копий на весь клип). При смене частоты ресэмплирует по чанкам.
 */
export function spliceOverwriteChunks(
  base: AudioClip,
  offsetMs: number,
  chunks: Float32Array[],
  sourceRate: number,
  maxDurationMs?: number,
): AudioClip {
  const sr = base.samples.length > 0 && base.sampleRate > 0 ? base.sampleRate : sourceRate > 0 ? sourceRate : 44100;
  const needResample = base.samples.length > 0 && sourceRate > 0 && sourceRate !== sr;
  let totalTarget = 0;
  for (let i = 0; i < chunks.length; i++) {
    const len = chunks[i].length;
    if (len === 0) continue;
    totalTarget += needResample ? Math.max(1, Math.round((len * sr) / sourceRate)) : len;
  }
  if (totalTarget === 0) return base;

  const startSample = Math.max(0, Math.min(base.samples.length, Math.round((offsetMs / 1000) * sr)));
  const maxSamples = maxDurationMs !== undefined ? Math.max(0, Math.round((maxDurationMs / 1000) * sr)) : Infinity;
  const rawOutLen = Math.max(base.samples.length, startSample + totalTarget);
  const outLen = Math.min(rawOutLen, maxSamples);

  // Если база уже достаточной длины и нет обрезки — перезаписываем прямо поверх копии базы
  // (один буфер без промежуточного concat).
  const out = new Float32Array(outLen);
  if (base.samples.length > 0) {
    out.set(base.samples.subarray(0, Math.min(base.samples.length, outLen)), 0);
  }
  let writePos = startSample;
  const empty = new Float32Array(0);
  for (let i = 0; i < chunks.length && writePos < outLen; i++) {
    const raw = chunks[i];
    chunks[i] = empty; // освобождаем чанк сразу по мере копирования
    if (raw.length === 0) continue;
    const data = needResample ? resampleLinear(raw, sourceRate, sr) : raw;
    const take = Math.min(data.length, outLen - writePos);
    out.set(take === data.length ? data : data.subarray(0, take), writePos);
    writePos += take;
  }
  return { sampleRate: sr, samples: out };
}

/**
 * Запись с позиции `offsetMs`: перезаписывает участок начиная с `offsetMs`
 * и удлиняет клип, если новая запись вышла за прежний конец (как в Keynote).
 */
export function spliceOverwrite(base: AudioClip, offsetMs: number, recorded: Float32Array): AudioClip {
  if (recorded.length === 0) return base;
  const sr = base.sampleRate > 0 ? base.sampleRate : 44100;
  const startSample = Math.max(0, Math.min(base.samples.length, Math.round((offsetMs / 1000) * sr)));
  const endSample = startSample + recorded.length;
  const outLen = Math.max(base.samples.length, endSample);
  const out = new Float32Array(outLen);
  if (base.samples.length > 0) out.set(base.samples, 0);
  out.set(recorded, startSample);
  return { sampleRate: sr, samples: out };
}

/** Оставить только отрезок `[startMs, endMs]`. */
export function trimClip(clip: AudioClip, startMs: number, endMs: number): AudioClip {
  const len = clip.samples.length;
  if (len === 0 || clip.sampleRate <= 0) return emptyClip(clip.sampleRate);
  const a = Math.max(0, Math.min(len, Math.round((startMs / 1000) * clip.sampleRate)));
  const b = Math.max(a, Math.min(len, Math.round((endMs / 1000) * clip.sampleRate)));
  return { sampleRate: clip.sampleRate, samples: clip.samples.slice(a, b) };
}

/** Вырезать отрезок `[startMs, endMs]` и склеить оставшиеся части. */
export function deleteClipRange(clip: AudioClip, startMs: number, endMs: number): AudioClip {
  const len = clip.samples.length;
  if (len === 0 || clip.sampleRate <= 0) return emptyClip(clip.sampleRate);
  const a = Math.max(0, Math.min(len, Math.round((startMs / 1000) * clip.sampleRate)));
  const b = Math.max(a, Math.min(len, Math.round((endMs / 1000) * clip.sampleRate)));
  const out = new Float32Array(a + (len - b));
  out.set(clip.samples.subarray(0, a), 0);
  out.set(clip.samples.subarray(b), a);
  return { sampleRate: clip.sampleRate, samples: out };
}

/** Нормализованный уровень громкости 0..1 для индикатора микрофона. */
export function computeRmsLevel(samples: Float32Array): number {
  if (samples.length === 0) return 0;
  let sum = 0;
  for (let i = 0; i < samples.length; i++) {
    const v = samples[i];
    sum += v * v;
  }
  const rms = Math.sqrt(sum / samples.length);
  if (rms <= 1e-4) return 0;
  // Логарифмическая шкала (-50 dB .. -3 dB) похожа на живой индикатор macOS.
  const db = 20 * Math.log10(rms);
  return Math.max(0, Math.min(1, (db + 50) / 47));
}

/** Пики амплитуды (0..1) для отображения формы волны на полосе прокрутки. */
export function computeWaveformPeaks(samples: Float32Array, bars: number): number[] {
  const count = Math.max(1, Math.floor(bars));
  const out = new Array<number>(count).fill(0);
  if (samples.length === 0) return out;
  const step = samples.length / count;
  for (let i = 0; i < count; i++) {
    const from = Math.floor(i * step);
    const to = Math.max(from + 1, Math.min(samples.length, Math.floor((i + 1) * step)));
    let peak = 0;
    for (let j = from; j < to; j++) {
      const a = Math.abs(samples[j]);
      if (a > peak) peak = a;
    }
    out[i] = Math.min(1, peak);
  }
  return out;
}

/** Закодировать моно PCM 16-bit WAV (стандартный 44-байтный RIFF/WAVE заголовок). */
export function encodeWav(clip: AudioClip): Uint8Array {
  const sampleRate = Math.max(8000, Math.round(clip.sampleRate || 44100));
  const numChannels = 1;
  const bitsPerSample = 16;
  const bytesPerSample = bitsPerSample / 8;
  const blockAlign = numChannels * bytesPerSample;
  const byteRate = sampleRate * blockAlign;
  const dataSize = clip.samples.length * bytesPerSample;
  const buffer = new ArrayBuffer(44 + dataSize);
  const view = new DataView(buffer);

  const writeStr = (off: number, s: string) => {
    for (let i = 0; i < s.length; i++) view.setUint8(off + i, s.charCodeAt(i));
  };

  writeStr(0, "RIFF");
  view.setUint32(4, 36 + dataSize, true);
  writeStr(8, "WAVE");
  writeStr(12, "fmt ");
  view.setUint32(16, 16, true); // размер PCM fmt-чанка
  view.setUint16(20, 1, true); // PCM
  view.setUint16(22, numChannels, true);
  view.setUint32(24, sampleRate, true);
  view.setUint32(28, byteRate, true);
  view.setUint16(32, blockAlign, true);
  view.setUint16(34, bitsPerSample, true);
  writeStr(36, "data");
  view.setUint32(40, dataSize, true);

  let off = 44;
  for (let i = 0; i < clip.samples.length; i++) {
    const s = Math.max(-1, Math.min(1, clip.samples[i]));
    view.setInt16(off, s < 0 ? Math.round(s * 0x8000) : Math.round(s * 0x7fff), true);
    off += 2;
  }
  return new Uint8Array(buffer);
}

/** Формат времени для панели записи: `00:00` (или `1:02:03` свыше часа). */
export function formatRecordClock(ms: number): string {
  const totalSec = Math.max(0, Math.floor(ms / 1000));
  const h = Math.floor(totalSec / 3600);
  const m = Math.floor((totalSec % 3600) / 60);
  const s = totalSec % 60;
  const pad = (n: number) => String(n).padStart(2, "0");
  return h > 0 ? `${h}:${pad(m)}:${pad(s)}` : `${pad(m)}:${pad(s)}`;
}

/** Понятное сообщение пользователю при ошибке доступа к микрофону. */
export function micErrorMessage(err: unknown): string {
  const name = (err as { name?: string })?.name ?? "";
  if (name === "NotAllowedError" || name === "PermissionDeniedError") {
    return "Нет доступа к микрофону. Разрешите доступ в «Системных настройках › Конфиденциальность › Микрофон».";
  }
  if (name === "NotFoundError" || name === "DevicesNotFoundError") {
    return "Микрофон не найден. Подключите микрофон и попробуйте снова.";
  }
  if (name === "NotReadableError" || name === "TrackStartError") {
    return "Микрофон занят другим приложением.";
  }
  const msg = (err as { message?: string })?.message;
  return msg ? `Не удалось начать запись: ${msg}` : "Не удалось подключиться к микрофону.";
}

export interface MicSession {
  readonly sampleRate: number;
  stop(): Promise<Float32Array>;
  /** Остановить запись и отдать чанки напрямую без промежуточного concatChunks. */
  stopChunks?(): Promise<Float32Array[]>;
}

export interface StartMicOptions {
  onLevel?: (level: number) => void;
  onProgress?: (recordedMs: number, chunk: Float32Array) => void;
}

/**
 * Запустить живой захват моно PCM с микрофона через Web Audio API.
 * Использует нулевой GainNode перед destination, чтобы WKWebView стабильно
 * отдавал аудио-буферы без эха в динамики.
 */
export async function startMicSession(opts: StartMicOptions = {}): Promise<MicSession> {
  if (typeof navigator === "undefined" || !navigator.mediaDevices?.getUserMedia) {
    throw new Error("Запись звука недоступна в этом окне.");
  }
  const stream = await navigator.mediaDevices.getUserMedia({ audio: true });
  const AudioCtx = window.AudioContext ?? (window as unknown as { webkitAudioContext?: typeof AudioContext }).webkitAudioContext;
  if (!AudioCtx) {
    stream.getTracks().forEach((t) => t.stop());
    throw new Error("Аудиосистема недоступна.");
  }
  let ctx: AudioContext | null = null;
  let source: MediaStreamAudioSourceNode | null = null;
  let processor: ScriptProcessorNode | null = null;
  let mute: GainNode | null = null;
  try {
    ctx = new AudioCtx();
    if (ctx.state === "suspended") {
      await ctx.resume().catch(() => {});
    }
    const sampleRate = ctx.sampleRate || 44100;
    source = ctx.createMediaStreamSource(stream);
    processor = ctx.createScriptProcessor(4096, 1, 1);
    mute = ctx.createGain();
    mute.gain.value = 0;

    const chunks: Float32Array[] = [];
    let totalSamples = 0;
    let stopped = false;

    processor.onaudioprocess = (ev) => {
      if (stopped) return;
      const input = ev.inputBuffer.getChannelData(0);
      const copy = new Float32Array(input.length);
      copy.set(input);
      chunks.push(copy);
      totalSamples += copy.length;
      opts.onLevel?.(computeRmsLevel(copy));
      opts.onProgress?.(Math.round((totalSamples / sampleRate) * 1000), copy);
    };

    source.connect(processor);
    processor.connect(mute);
    mute.connect(ctx.destination);

    const activeCtx = ctx;
    const activeSource = source;
    const activeProcessor = processor;
    const activeMute = mute;

    const stopRaw = async (): Promise<Float32Array[]> => {
      if (!stopped) {
        stopped = true;
        activeProcessor.onaudioprocess = null;
        try {
          activeSource.disconnect();
          activeProcessor.disconnect();
          activeMute.disconnect();
        } catch {
          // узлы уже отключены
        }
        stream.getTracks().forEach((t) => t.stop());
        await activeCtx.close().catch(() => {});
      }
      const out = chunks.slice();
      chunks.length = 0;
      return out;
    };

    return {
      sampleRate,
      async stop() {
        return concatChunks(await stopRaw());
      },
      stopChunks: stopRaw,
    };
  } catch (err) {
    if (processor) processor.onaudioprocess = null;
    try {
      source?.disconnect();
      processor?.disconnect();
      mute?.disconnect();
    } catch {
      // игнорируем при откате
    }
    stream.getTracks().forEach((t) => t.stop());
    if (ctx) await ctx.close().catch(() => {});
    throw err;
  }
}
