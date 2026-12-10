import { afterEach, describe, expect, it, vi } from "vitest";
import {
  clipDurationMs,
  computeRmsLevel,
  computeWaveformPeaks,
  deleteClipRange,
  emptyClip,
  encodeWav,
  formatRecordClock,
  micErrorMessage,
  resampleLinear,
  spliceOverwrite,
  spliceOverwriteChunks,
  startMicSession,
  trimClip,
} from "./audioRecorder";

describe("audioRecorder", () => {
  it("кодирует корректный 16-bit моно WAV с точной длительностью", () => {
    const sampleRate = 16000;
    const samples = new Float32Array(sampleRate * 2); // ровно 2 секунды
    samples[0] = 0.5;
    samples[1] = -1.0;
    samples[2] = 1.0;
    const wav = encodeWav({ sampleRate, samples });
    expect(wav.byteLength).toBe(44 + samples.length * 2);

    const view = new DataView(wav.buffer, wav.byteOffset, wav.byteLength);
    const tag = (off: number) => String.fromCharCode(wav[off], wav[off + 1], wav[off + 2], wav[off + 3]);
    expect(tag(0)).toBe("RIFF");
    expect(view.getUint32(4, true)).toBe(36 + samples.length * 2);
    expect(tag(8)).toBe("WAVE");
    expect(tag(12)).toBe("fmt ");
    expect(view.getUint16(20, true)).toBe(1); // PCM
    expect(view.getUint16(22, true)).toBe(1); // моно
    expect(view.getUint32(24, true)).toBe(16000);
    expect(view.getUint32(28, true)).toBe(32000); // byteRate = 16000 * 2
    expect(view.getUint16(32, true)).toBe(2);
    expect(view.getUint16(34, true)).toBe(16);
    expect(tag(36)).toBe("data");
    expect(view.getUint32(40, true)).toBe(samples.length * 2);
    // Сэмплы PCM
    expect(view.getInt16(44, true)).toBe(Math.round(0.5 * 0x7fff));
    expect(view.getInt16(46, true)).toBe(-0x8000);
    expect(view.getInt16(48, true)).toBe(0x7fff);
  });

  it("дозаписывает в конец и перезаписывает с середины (punch-in)", () => {
    const sr = 1000; // 1 сэмпл = 1 мс
    const a = spliceOverwrite(emptyClip(sr), 0, new Float32Array([0.1, 0.1, 0.1, 0.1]));
    expect(clipDurationMs(a)).toBe(4);
    // Перезапись 2 мс с позиции 1 мс сохраняет хвост
    const b = spliceOverwrite(a, 1, new Float32Array([0.9, 0.8]));
    expect(Array.from(b.samples).map((v) => Number(v.toFixed(1)))).toEqual([0.1, 0.9, 0.8, 0.1]);
    // Запись с позиции 3 мс длиной 3 мс удлиняет клип до 6 мс
    const c = spliceOverwrite(b, 3, new Float32Array([0.5, 0.6, 0.7]));
    expect(Array.from(c.samples).map((v) => Number(v.toFixed(1)))).toEqual([0.1, 0.9, 0.8, 0.5, 0.6, 0.7]);
  });

  it("обрезает клип и удаляет выбранный диапазон", () => {
    const clip = { sampleRate: 1000, samples: new Float32Array([0.1, 0.2, 0.3, 0.4, 0.5]) };
    const trimmed = trimClip(clip, 1, 4);
    expect(Array.from(trimmed.samples).map((v) => Number(v.toFixed(1)))).toEqual([0.2, 0.3, 0.4]);

    const cut = deleteClipRange(clip, 1, 3);
    expect(Array.from(cut.samples).map((v) => Number(v.toFixed(1)))).toEqual([0.1, 0.4, 0.5]);
  });

  it("считает уровень громкости, пики волны и часы", () => {
    expect(computeRmsLevel(new Float32Array(128))).toBe(0);
    expect(computeRmsLevel(new Float32Array(128).fill(0.5))).toBeGreaterThan(0.7);
    const peaks = computeWaveformPeaks(new Float32Array([0.1, -0.4, 0.2, 0.8]), 2);
    expect(peaks.map((v) => Number(v.toFixed(1)))).toEqual([0.4, 0.8]);
    expect(formatRecordClock(0)).toBe("00:00");
    expect(formatRecordClock(65_400)).toBe("01:05");
    expect(formatRecordClock(3_661_000)).toBe("1:01:01");
  });

  it("переводит ошибки микрофона на понятный русский", () => {
    expect(micErrorMessage({ name: "NotAllowedError" })).toContain("Нет доступа к микрофону");
    expect(micErrorMessage({ name: "NotFoundError" })).toContain("Микрофон не найден");
    expect(micErrorMessage({ name: "NotReadableError" })).toContain("занят");
  });

  it("пересэмплирует моно PCM на другую частоту с сохранением длительности", () => {
    // 1 секунда на 8 кГц → 1 секунда на 16 кГц (линейный подъём 0..1)
    const src = new Float32Array(8000);
    for (let i = 0; i < src.length; i++) src[i] = i / (src.length - 1);
    const up = resampleLinear(src, 8000, 16000);
    expect(up.length).toBe(16000);
    expect(up[0]).toBeCloseTo(0, 4);
    expect(up[up.length - 1]).toBeCloseTo(1, 4);
    expect(up[Math.floor(up.length / 2)]).toBeCloseTo(0.5, 2);

    const down = resampleLinear(up, 16000, 4000);
    expect(down.length).toBe(4000);
    expect(down[down.length - 1]).toBeCloseTo(1, 2);

    // Понижение частоты со сглаживанием подавляет частоту Найквиста (+1, -1, +1, -1...) вместо наложения в константу
    const nyquist = new Float32Array(1000);
    for (let i = 0; i < nyquist.length; i++) nyquist[i] = i % 2 === 0 ? 1 : -1;
    const antiAliased = resampleLinear(nyquist, 16000, 8000);
    expect(antiAliased.length).toBe(500);
    expect(Math.abs(antiAliased[250])).toBeLessThan(0.05);
  });

  it("spliceOverwriteChunks склеивает чанки без промежуточного concat, освобождает их и соблюдает предел", () => {
    const chunks = [new Float32Array([0.1, 0.2]), new Float32Array([0.3, 0.4])];
    const clip = spliceOverwriteChunks(emptyClip(1000), 0, chunks, 1000, 3);
    expect(Array.from(clip.samples).map((v) => Number(v.toFixed(1)))).toEqual([0.1, 0.2, 0.3]);
    // Входные чанки обнулены по мере копирования
    expect(chunks[0].length).toBe(0);
    expect(chunks[1].length).toBe(0);
  });

  it("startMicSession при сбое создания AudioContext/узлов останавливает дорожки потока и закрывает контекст", async () => {
    const origNav = globalThis.navigator;
    const origWin = (globalThis as { window?: unknown }).window;
    const trackStop = vi.fn();
    const ctxClose = vi.fn(async () => {});
    const fakeStream = { getTracks: () => [{ stop: trackStop }] };
    const getUserMedia = vi.fn(async () => fakeStream);

    class BrokenAudioContext {
      state = "running";
      sampleRate = 48000;
      createMediaStreamSource() {
        throw new Error("node init failed");
      }
      close = ctxClose;
    }

    Object.defineProperty(globalThis, "navigator", { value: { mediaDevices: { getUserMedia } }, configurable: true });
    Object.defineProperty(globalThis, "window", { value: { AudioContext: BrokenAudioContext }, configurable: true });
    try {
      await expect(startMicSession()).rejects.toThrow("node init failed");
      expect(trackStop).toHaveBeenCalledTimes(1);
      expect(ctxClose).toHaveBeenCalledTimes(1);
    } finally {
      Object.defineProperty(globalThis, "navigator", { value: origNav, configurable: true });
      if (origWin === undefined) {
        delete (globalThis as { window?: unknown }).window;
      } else {
        Object.defineProperty(globalThis, "window", { value: origWin, configurable: true });
      }
    }
  });
});

afterEach(() => {
  vi.restoreAllMocks();
});
