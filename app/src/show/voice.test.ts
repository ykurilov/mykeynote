import { describe, expect, it } from "vitest";

import type { AudioClip } from "../editor/logic/audioRecorder";
import { encodeVoiceWav, spliceVoiceClips, VOICE_SAMPLE_RATE } from "./voice";

describe("голос записи показа: склейка и кодирование WAV", () => {
  it("при перезаписи с нуля заменяет прежний голос целиком", () => {
    const base: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.1, 0.2, 0.3, 0.4]) };
    const rec: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.8, 0.9]) };
    const out = spliceVoiceClips(base, 0, rec);
    expect(out?.sampleRate).toBe(1000);
    expect(Array.from(out!.samples).map((v) => Math.round(v * 10) / 10)).toEqual([0.8, 0.9]);
  });

  it("при перезаписи с середины сохраняет прежний голос до fromMs и приклеивает новый", () => {
    // 1000 Гц → 1 сэмпл = 1 мс. Прежний голос 5 мс, перезаписываем с 2 мс.
    const base: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.1, 0.2, 0.3, 0.4, 0.5]) };
    const rec: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.7, 0.8, 0.9]) };
    const out = spliceVoiceClips(base, 2, rec)!;
    expect(out.sampleRate).toBe(1000);
    expect(Array.from(out.samples).map((v) => Math.round(v * 10) / 10)).toEqual([0.1, 0.2, 0.7, 0.8, 0.9]);
  });

  it("если прежний голос короче fromMs, дополняет тишиной до fromMs и затем приклеивает новый", () => {
    const base: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.5, 0.5]) };
    const rec: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.9]) };
    const out = spliceVoiceClips(base, 4, rec)!;
    expect(Array.from(out.samples).map((v) => Math.round(v * 10) / 10)).toEqual([0.5, 0.5, 0, 0, 0.9]);
  });

  it("если прежнего голоса не было, а перезапись с fromMs > 0, вставляет тишину до fromMs", () => {
    const rec: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.6, 0.7]) };
    const out = spliceVoiceClips(null, 3, rec)!;
    expect(Array.from(out.samples).map((v) => Math.round(v * 10) / 10)).toEqual([0, 0, 0, 0.6, 0.7]);
  });

  it("при разной частоте дискретизации ресэмплирует новый голос к частоте базы", () => {
    const base: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.2, 0.2, 0.2, 0.2]) };
    // 2000 Гц, 4 сэмпла = 2 мс → после ресэмплинга к 1000 Гц станет 2 сэмпла.
    const rec: AudioClip = { sampleRate: 2000, samples: new Float32Array([0.8, 0.8, 0.8, 0.8]) };
    const out = spliceVoiceClips(base, 2, rec)!;
    expect(out.sampleRate).toBe(1000);
    expect(out.samples.length).toBe(4);
    expect(out.samples[0]).toBeCloseTo(0.2, 4);
    expect(out.samples[2]).toBeCloseTo(0.8, 4);
  });

  it("encodeVoiceWav понижает частоту 44,1 кГц до VOICE_SAMPLE_RATE и выдаёт валидный WAV", () => {
    const samples = new Float32Array(4410); // 100 мс при 44,1 кГц
    samples.fill(0.25);
    const wav = encodeVoiceWav({ sampleRate: 44100, samples })!;
    expect(wav.mime).toBe("audio/wav");
    // RIFF header
    expect(String.fromCharCode(...wav.bytes.slice(0, 4))).toBe("RIFF");
    expect(String.fromCharCode(...wav.bytes.slice(8, 12))).toBe("WAVE");
    const view = new DataView(wav.bytes.buffer, wav.bytes.byteOffset, wav.bytes.byteLength);
    expect(view.getUint32(24, true)).toBe(VOICE_SAMPLE_RATE);
    // Полная тишина (например, вся запись с выключенным микрофоном) не создаёт лишний WAV.
    expect(encodeVoiceWav({ sampleRate: 44100, samples: new Float32Array(1000) })).toBeNull();
  });

  it("обрезает склеенный голос и итоговый WAV по пределу maxDurationMs (MAX_SHOW_VOICE_MS)", () => {
    // 1000 Гц: база 4 мс + новый хвост 5 мс с 3 мс = 8 мс, но предел 5 мс → ровно 5 сэмплов.
    const base: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.1, 0.2, 0.3, 0.4]) };
    const rec: AudioClip = { sampleRate: 1000, samples: new Float32Array([0.5, 0.6, 0.7, 0.8, 0.9]) };
    const spliced = spliceVoiceClips(base, 3, rec, 5)!;
    expect(spliced.samples.length).toBe(5);
    expect(Array.from(spliced.samples).map((v) => Math.round(v * 10) / 10)).toEqual([0.1, 0.2, 0.3, 0.5, 0.6]);

    // encodeVoiceWav также обрезает до maxDurationMs: 1000 Гц, 100 сэмплов (100 мс), предел 25 мс → 25 сэмплов.
    const wav = encodeVoiceWav({ sampleRate: 1000, samples: new Float32Array(100).fill(0.4) }, 25)!;
    expect(wav.bytes.length).toBe(44 + 25 * 2);
  });
});
