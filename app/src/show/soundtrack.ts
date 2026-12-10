// Саундтрек показа: песни документа играют по порядку, один раз или по кругу.
import type { Soundtrack } from "../bindings/Soundtrack";
import type { SoundtrackMode } from "../bindings/SoundtrackMode";

export type SoundtrackPlan = { media: string[]; mode: Exclude<SoundtrackMode, "off">; volume: number };

/** Что играть: null — саундтрек выключен или песен нет. */
export function soundtrackToPlay(st: Soundtrack | undefined): SoundtrackPlan | null {
  if (!st || st.mode === "off" || st.tracks.length === 0) return null;
  return { media: st.tracks.map((t) => t.media), mode: st.mode, volume: Math.min(1, Math.max(0, st.volume)) };
}

/** Номер следующей песни; null — саундтрек закончился. */
export function nextTrack(index: number, count: number, mode: SoundtrackMode): number | null {
  if (mode === "off" || count === 0) return null;
  if (index + 1 < count) return index + 1;
  return mode === "loop" ? 0 : null;
}

const mediaUrl = (doc: string, media: string) => `mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(media)}`;

/** Играет саундтрек до остановки. Файлы берутся из документа и отдаются плееру
 *  через blob-адреса: так звук не зависит от поддержки частичных запросов протоколом. */
export function playSoundtrack(doc: string, plan: SoundtrackPlan): () => void {
  const audio = new Audio();
  audio.volume = plan.volume;
  const urls = new Map<number, string>();
  let index = 0;
  let stopped = false;

  const source = async (i: number) => {
    const cached = urls.get(i);
    if (cached) return cached;
    const blob = await (await fetch(mediaUrl(doc, plan.media[i]))).blob();
    const url = URL.createObjectURL(blob);
    urls.set(i, url);
    return url;
  };
  // Окно показа могло открыться без жеста пользователя: если плеер отказал,
  // пробуем снова при первом нажатии клавиши или щелчке.
  const retry = () => void audio.play().catch(() => {});
  const play = async (i: number) => {
    index = i;
    try {
      audio.src = await source(i);
      if (stopped) return;
      await audio.play();
    } catch (e) {
      if (stopped) return;
      console.warn("саундтрек не запустился", e);
      window.addEventListener("keydown", retry, { once: true });
      window.addEventListener("pointerdown", retry, { once: true });
    }
  };
  audio.addEventListener("ended", () => {
    const n = nextTrack(index, plan.media.length, plan.mode);
    if (n !== null && !stopped) void play(n);
  });
  void play(0);

  return () => {
    stopped = true;
    audio.pause();
    audio.removeAttribute("src");
    window.removeEventListener("keydown", retry);
    window.removeEventListener("pointerdown", retry);
    urls.forEach((u) => URL.revokeObjectURL(u));
  };
}
