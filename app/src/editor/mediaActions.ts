// Действия вставки, замены, снятия постера и воспроизведения видео и аудио в редакторе.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { message, open } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";

import type { MediaInfo } from "../bindings/MediaInfo";
import type { SlideObject } from "../bindings/SlideObject";
import { core } from "../core/api";
import { useDocument } from "../core/store";
import { currentMediaInsertOptions } from "../prefs/appSettings";
import { dropImages, insertObjects, seal, selectedObjects, slideSize, updateObjects } from "./actions";
import { notifyConversionNotes, type ConversionNoticeItem } from "./conversionNotice";
import { editorApi } from "./editorApi";
import { useEditor } from "./editorState";
import {
  finishMediaTranscode,
  isCancelledError,
  nextMediaTranscodeJobId,
  startMediaTranscode,
  updateMediaTranscode,
} from "./mediaTranscodeState";
import type { Point } from "./logic/geometry";
import { latestOnly } from "./logic/latestOnly";
import {
  ALL_MEDIA_EXTENSIONS,
  AUDIO_EXTENSIONS,
  IMAGE_EXTENSIONS,
  VIDEO_EXTENSIONS,
  classifyMediaPath,
  fileBaseName,
  mediaSrcUrl,
  newAudioObject,
  newVideoObject,
} from "./logic/media";

export interface MediaPlaybackState {
  /** Id объекта (видео или аудио), который сейчас открыт в плеере редактора. */
  playingId: string | null;
  paused: boolean;
  currentMs: number;
  durationMs: number;
  /** Запрос перемотки из инспектора (nonce меняется при каждом запросе). */
  seekRequest: { objectId: string; toMs: number; nonce: number } | null;
}

export const useMediaPlayback = create<MediaPlaybackState>(() => ({
  playingId: null,
  paused: true,
  currentMs: 0,
  durationMs: 0,
  seekRequest: null,
}));

export function toggleMediaPlay(objectId: string) {
  useMediaPlayback.setState((s) => {
    if (s.playingId === objectId) {
      return { paused: !s.paused };
    }
    return { playingId: objectId, paused: false, currentMs: 0 };
  });
}

export function stopMediaPlayback() {
  if (useMediaPlayback.getState().playingId !== null) {
    useMediaPlayback.setState({ playingId: null, paused: true, currentMs: 0, seekRequest: null });
  }
}

export function seekMediaPlayback(objectId: string, toMs: number) {
  useMediaPlayback.setState((s) => ({
    playingId: objectId,
    currentMs: Math.max(0, toMs),
    seekRequest: { objectId, toMs: Math.max(0, toMs), nonce: (s.seekRequest?.nonce ?? 0) + 1 },
  }));
}

// Смена слайда останавливает воспроизведение в редакторе, как в Keynote.
let lastSlide: string | null = null;
if (typeof useDocument.subscribe === "function") {
  useDocument.subscribe((s) => {
    if (s.currentSlide !== lastSlide) {
      lastSlide = s.currentSlide;
      stopMediaPlayback();
    }
  });
}

// ---------- Снятие кадра-заставки через WebView (<video> + <canvas>), если ядро не вернуло кадр

export function captureVideoFrameInBrowser(url: string, timeMs: number): Promise<{ bytes: Uint8Array; width: number; height: number; durationMs?: number } | null> {
  return new Promise((resolve) => {
    if (typeof document === "undefined") return resolve(null);
    const video = document.createElement("video");
    video.muted = true;
    video.playsInline = true;
    video.preload = "auto";
    video.crossOrigin = "anonymous";
    let done = false;
    const finish = (val: { bytes: Uint8Array; width: number; height: number; durationMs?: number } | null) => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      video.pause();
      video.removeAttribute("src");
      video.load();
      resolve(val);
    };
    const timer = setTimeout(() => finish(null), 6000);
    video.onerror = () => finish(null);
    video.onloadeddata = () => {
      const target = Math.max(0, Math.min(timeMs / 1000, Number.isFinite(video.duration) ? Math.max(0, video.duration - 0.02) : timeMs / 1000));
      if (target > 0.01 && Math.abs(video.currentTime - target) > 0.02) {
        video.currentTime = target;
      } else {
        grab();
      }
    };
    video.onseeked = () => grab();
    const grab = () => {
      const w = video.videoWidth;
      const h = video.videoHeight;
      if (!w || !h) return finish(null);
      const canvas = document.createElement("canvas");
      canvas.width = w;
      canvas.height = h;
      const ctx = canvas.getContext("2d");
      if (!ctx) return finish(null);
      ctx.drawImage(video, 0, 0, w, h);
      canvas.toBlob(
        async (blob) => {
          if (!blob) return finish(null);
          const buf = await blob.arrayBuffer();
          const durationMs = Number.isFinite(video.duration) && video.duration > 0 ? Math.round(video.duration * 1000) : undefined;
          finish({ bytes: new Uint8Array(buf), width: w, height: h, durationMs });
        },
        "image/jpeg",
        0.88,
      );
    };
    video.src = url;
  });
}

// ---------- Вставка

export async function insertMovieFromDialog() {
  const path = await open({
    multiple: true,
    directory: false,
    filters: [{ name: "Фильмы (MP4, MOV, M4V)", extensions: [...VIDEO_EXTENSIONS] }],
  });
  const paths = Array.isArray(path) ? path : typeof path === "string" ? [path] : [];
  await insertVideosFromPaths(paths);
}

export async function insertAudioFromDialog() {
  const path = await open({
    multiple: true,
    directory: false,
    filters: [{ name: "Аудио (MP3, M4A, AAC, WAV, AIFF, CAF, FLAC)", extensions: [...AUDIO_EXTENSIONS] }],
  });
  const paths = Array.isArray(path) ? path : typeof path === "string" ? [path] : [];
  await insertAudiosFromPaths(paths);
}

export async function insertAnyMediaFromDialog() {
  const path = await open({
    multiple: true,
    directory: false,
    filters: [
      { name: "Медиафайлы", extensions: ALL_MEDIA_EXTENSIONS },
      { name: "Картинки", extensions: IMAGE_EXTENSIONS },
      { name: "Фильмы", extensions: [...VIDEO_EXTENSIONS] },
      { name: "Аудио", extensions: [...AUDIO_EXTENSIONS] },
    ],
  });
  const paths = Array.isArray(path) ? path : typeof path === "string" ? [path] : [];
  await dropMediaFiles(paths);
}

export interface MediaButtonRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Открыть системный выбор «Фото или видео…» (`PHPickerViewController`, 471×476 pt как у Keynote 14.5). */
export async function openPhotosPicker(rect?: MediaButtonRect): Promise<void> {
  if (!("__TAURI_INTERNALS__" in window)) {
    await insertAnyMediaFromDialog();
    return;
  }
  try {
    await invoke("window_open_photos_picker", { rect: rect ?? null });
  } catch {
    await insertAnyMediaFromDialog();
  }
}

/** Выполнить выбранный пункт меню кнопки «Медиа». */
export async function runMediaMenuAction(action: string, rect?: MediaButtonRect): Promise<void> {
  switch (action) {
    case "photos":
      await openPhotosPicker(rect);
      break;
    case "gallery":
      await insertImageGallery();
      break;
    case "webVideo":
      openWebVideoModal();
      break;
    case "recordAudio":
      openRecordAudio();
      break;
    case "liveVideo":
      await insertLiveVideo();
      break;
    case "choose":
      await insertAnyMediaFromDialog();
      break;
  }
}

function hasVideoInside(o: SlideObject): boolean {
  if (o.content.type === "video") return true;
  if (o.content.type === "group") return o.content.objects.some(hasVideoInside);
  return false;
}

function collectVideos(objects: SlideObject[]): SlideObject[] {
  const out: SlideObject[] = [];
  for (const o of objects) {
    if (o.content.type === "video") out.push(o);
    else if (o.content.type === "group") out.push(...collectVideos(o.content.objects));
  }
  return out;
}

function transcodeTitle(fileName: string, format: "H.264" | "AAC", batch?: { index: number; total: number }): string {
  const suffix = batch && batch.total > 1 ? ` (${batch.index + 1} из ${batch.total})` : "";
  return `Преобразование «${fileName}»${suffix} в ${format}…`;
}

async function runWithMediaTranscode<T>(
  initialTitle: string,
  work: (ctx: {
    jobId: string;
    isCancelled: () => boolean;
    setStep: (index: number, total: number, title: string) => void;
  }) => Promise<T>,
): Promise<{ cancelled: true } | { cancelled: false; value: T }> {
  const jobId = nextMediaTranscodeJobId();
  let cancelled = false;
  let stepIndex = 0;
  let stepTotal = 1;

  startMediaTranscode(jobId, initialTitle, () => {
    cancelled = true;
    void core.cancelMediaTranscode(jobId).catch(() => {});
  });

  const unlisten = await listen<{ jobId: string; progress: number }>("media-transcode-progress", (ev) => {
    if (ev.payload?.jobId !== jobId) return;
    const p = Math.max(0, Math.min(1, ev.payload.progress));
    const overall = (stepIndex + p) / Math.max(1, stepTotal);
    updateMediaTranscode(jobId, { progress: overall });
  }).catch(() => () => {});

  try {
    // Отмена до запуска ядра (пока подписывались на события) — ещё ничего не меняли.
    if (cancelled) return { cancelled: true };
    const value = await work({
      jobId,
      isCancelled: () => cancelled,
      setStep: (index, total, title) => {
        stepIndex = index;
        stepTotal = Math.max(1, total);
        updateMediaTranscode(jobId, { title });
      },
    });
    // Если ядро уже закончило успешно, поздний флаг отмены не учитываем:
    // применяем результат и закрываем лист как успех.
    return { cancelled: false, value };
  } catch (e) {
    if (isCancelledError(e)) {
      return { cancelled: true };
    }
    throw e;
  } finally {
    unlisten();
    finishMediaTranscode(jobId);
  }
}

export async function insertVideosFromPaths(paths: string[], at?: Point) {
  const d = useDocument.getState().doc;
  if (!d || !paths.length) return;
  const opts = currentMediaInsertOptions();
  try {
    const firstBase = fileBaseName(paths[0]) ?? paths[0];
    const res = await runWithMediaTranscode(
      transcodeTitle(firstBase, "H.264", { index: 0, total: paths.length }),
      async ({ jobId, isCancelled, setStep }) => {
        const objects: SlideObject[] = [];
        const notices: ConversionNoticeItem[] = [];
        for (let i = 0; i < paths.length; i++) {
          if (isCancelled()) throw { code: "cancelled", message: "операция отменена" };
          const p = paths[i];
          const base = fileBaseName(p) ?? p;
          setStep(i, paths.length, transcodeTitle(base, "H.264", { index: i, total: paths.length }));
          const added = await core.addVideo(d, p, opts, jobId);
          notices.push(added);
          let mediaInfo: MediaInfo = added.media;
          let posterInfo: MediaInfo | undefined = added.poster;
          // Если ядро не вернуло кадр — снимаем постер-кадр (и размер/длительность) через нативный WebView.
          if (!posterInfo || !mediaInfo.pixelSize || !mediaInfo.durationMs) {
            const cap = await captureVideoFrameInBrowser(mediaSrcUrl(d, mediaInfo.id), 0);
            if (cap) {
              if (!posterInfo) {
                posterInfo = (await editorApi.addMediaBytes(d, cap.bytes).catch(() => undefined))?.media;
              }
              if (!mediaInfo.pixelSize) mediaInfo = { ...mediaInfo, pixelSize: [cap.width, cap.height] };
              if (!mediaInfo.durationMs && cap.durationMs) mediaInfo = { ...mediaInfo, durationMs: cap.durationMs };
            }
          }
          const shift = at ? { x: at.x + i * 30, y: at.y + i * 30 } : undefined;
          objects.push(newVideoObject(mediaInfo, slideSize(), posterInfo, p, shift));
        }
        return { objects, notices };
      },
    );
    if (res.cancelled || !res.value.objects.length) return;
    await insertObjects(res.value.objects);
    notifyConversionNotes(res.value.notices);
  } catch (e) {
    if (isCancelledError(e)) return;
    useDocument.setState({ error: `Не удалось вставить фильм: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** «Формат › Фильм › Оптимизировать для iPhone и iPad»: перекодировать выбранные фильмы (в том числе в группах) в H.264 ≤ 1080p. */
export async function optimizeSelectedMovies() {
  const d = useDocument.getState().doc;
  if (!d) return;
  const videos = selectedObjects().filter(hasVideoInside);
  if (!videos.length) return;
  stopMediaPlayback();
  const flatVideos = collectVideos(videos);
  const singleFile =
    flatVideos.length === 1 && flatVideos[0].content.type === "video" ? flatVideos[0].content.fileName : undefined;
  const title = singleFile ? transcodeTitle(singleFile, "H.264") : "Преобразование фильмов в H.264…";
  try {
    const run = await runWithMediaTranscode(title, async ({ jobId }) =>
      core.optimizeMovies(
        d,
        videos.map((v) => v.id),
        jobId,
      ),
    );
    if (run.cancelled) return;
    const res = run.value;
    if (res.optimized === 0 && res.failed === 0) {
      const text =
        videos.length === 1
          ? "Этот фильм уже оптимизирован для iPhone и iPad."
          : "Выбранные фильмы уже оптимизированы для iPhone и iPad.";
      await message(text, { title: "MyKeynote", kind: "info" }).catch(() => {});
      return;
    }
    if (res.failed > 0 && res.optimized === 0) {
      await message("Не удалось оптимизировать фильмы и изображения для iPhone и iPad.", {
        title: "MyKeynote",
        kind: "warning",
      }).catch(() => {});
      return;
    }
    const parts: string[] = [];
    if (res.optimized > 0) {
      parts.push(
        res.optimized === 1
          ? "Фильм оптимизирован для iPhone и iPad (H.264)."
          : `Оптимизировано фильмов: ${res.optimized} (H.264).`,
      );
    }
    if (res.notes.length) {
      parts.push(...res.notes);
    }
    if (res.failed > 0) {
      parts.push(`Не удалось оптимизировать: ${res.failed}.`);
    }
    await message(parts.join("\n"), { title: "MyKeynote", kind: res.failed > 0 ? "warning" : "info" }).catch(() => {});
  } catch (e) {
    if (isCancelledError(e)) return;
    useDocument.setState({ error: `Не удалось оптимизировать фильм: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

export async function insertAudiosFromPaths(paths: string[], at?: Point) {
  const d = useDocument.getState().doc;
  if (!d || !paths.length) return;
  const opts = currentMediaInsertOptions();
  try {
    const firstBase = fileBaseName(paths[0]) ?? paths[0];
    const res = await runWithMediaTranscode(
      transcodeTitle(firstBase, "AAC", { index: 0, total: paths.length }),
      async ({ jobId, isCancelled, setStep }) => {
        const objects: SlideObject[] = [];
        const notices: ConversionNoticeItem[] = [];
        for (let i = 0; i < paths.length; i++) {
          if (isCancelled()) throw { code: "cancelled", message: "операция отменена" };
          const p = paths[i];
          const base = fileBaseName(p) ?? p;
          setStep(i, paths.length, transcodeTitle(base, "AAC", { index: i, total: paths.length }));
          const added = await core.addSlideAudio(d, p, opts, jobId);
          notices.push(added);
          const shift = at ? { x: at.x + i * 30, y: at.y + i * 30 } : undefined;
          objects.push(newAudioObject(added.media, slideSize(), p, shift));
        }
        return { objects, notices };
      },
    );
    if (res.cancelled || !res.value.objects.length) return;
    await insertObjects(res.value.objects);
    notifyConversionNotes(res.value.notices);
  } catch (e) {
    if (isCancelledError(e)) return;
    useDocument.setState({ error: `Не удалось вставить аудио: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

export function openRecordAudio() {
  stopMediaPlayback();
  useEditor.setState({ recordAudioOpen: true });
}

export function closeRecordAudio() {
  useEditor.setState({ recordAudioOpen: false });
}

export function openWebVideoModal() {
  stopMediaPlayback();
  useEditor.setState({ webVideoModal: { mode: "insert" } });
}

export function openReplaceWebVideoModal(objectId: string) {
  stopMediaPlayback();
  useEditor.setState({ webVideoModal: { mode: "replace", objectId } });
}

export function closeWebVideoModal() {
  useEditor.setState({ webVideoModal: null });
}

/** Загрузить предпросмотр ссылки YouTube/Vimeo (миниатюра data-URL, название, автор) для окна ввода. */
export async function previewWebVideoUrl(
  rawUrl: string,
): Promise<{ title?: string; author?: string; posterUrl?: string; offline?: boolean; error?: string }> {
  try {
    const p = await core.previewWebVideo(rawUrl);
    return {
      title: p.title,
      author: p.author,
      posterUrl: p.posterDataUrl,
      offline: p.offline,
    };
  } catch (e) {
    return { error: String((e as { message?: string })?.message ?? e) };
  }
}

/** Вставить «Видео из интернета» по проверенной ссылке YouTube/Vimeo. Возвращает текст ошибки или `null`. */
export async function insertWebVideoFromUrl(rawUrl: string): Promise<string | null> {
  const d = useDocument.getState().doc;
  if (!d) return "Нет открытого документа.";
  try {
    const prepared = await core.prepareWebVideo(d, rawUrl);
    const { createWebVideoObject } = await import("./logic/webVideo");
    const obj = createWebVideoObject(prepared, slideSize());
    await insertObjects([obj]);
    return null;
  } catch (e) {
    return String((e as { message?: string })?.message ?? e);
  }
}

/** Вставить объект «Видеотрансляция» (живое видео с камеры) по центру слайда. */
/** «Вставить › Галерея изображений»: пустая галерея, как у Keynote 14.5. */
export async function insertImageGallery(): Promise<void> {
  if (!useDocument.getState().doc || useDocument.getState().layoutMode) return;
  const { createGalleryObject } = await import("./logic/gallery");
  await insertObjects([createGalleryObject(slideSize())]);
}

export async function insertLiveVideo(): Promise<void> {
  if (!useDocument.getState().doc || useDocument.getState().layoutMode) return;
  const { createLiveVideoObject } = await import("./logic/liveVideo");
  const { useLiveVideoPreview } = await import("./logic/liveVideoStream");
  const obj = createLiveVideoObject(slideSize());
  await insertObjects([obj]);
  void useLiveVideoPreview.getState().refreshDevices();
}

/** Заменить URL существующего объекта «Видео из интернета», сохраняя рамку, стиль и описание. */
export async function replaceWebVideoUrl(object: SlideObject, rawUrl: string): Promise<string | null> {
  const d = useDocument.getState().doc;
  if (!d || object.content.type !== "webVideo") return "Нет объекта для замены.";
  try {
    stopMediaPlayback();
    const prepared = await core.prepareWebVideo(d, rawUrl);
    await updateObjects(
      (o) => {
        if (o.content.type !== "webVideo") return o;
        return {
          ...o,
          content: {
            ...o.content,
            url: prepared.url,
            provider: prepared.provider,
            videoId: prepared.videoId,
            hash: prepared.hash,
            startSec: prepared.startSec,
            title: prepared.title,
            author: prepared.author,
            poster: prepared.poster?.id,
          },
        };
      },
      { ids: [object.id], label: "замену видео из интернета" },
    );
    return null;
  } catch (e) {
    return String((e as { message?: string })?.message ?? e);
  }
}

/** Вставить записанное в редакторе аудио (WAV/M4A байты) на текущий слайд. */
export async function insertRecordedAudioBytes(bytes: Uint8Array, fileName = "Аудиозапись.wav"): Promise<boolean> {
  const d = useDocument.getState().doc;
  if (!d || bytes.byteLength === 0) return false;
  try {
    const added = await editorApi.addSlideAudioBytes(d, bytes);
    const obj = newAudioObject(added.media, slideSize(), fileName);
    await insertObjects([obj]);
    notifyConversionNotes([added]);
    return true;
  } catch (e) {
    useDocument.setState({ error: `Не удалось вставить запись аудио: ${String((e as { message?: string })?.message ?? e)}` });
    return false;
  }
}

/** Перетаскивание или «Выбрать…»: распределяет картинки, видео и аудио; неподдерживаемые файлы — понятная ошибка. */
export async function dropMediaFiles(paths: string[], at?: Point) {
  if (!paths.length) return;
  const images: string[] = [];
  const videos: string[] = [];
  const audios: string[] = [];
  const unsupported: string[] = [];
  for (const p of paths) {
    const kind = classifyMediaPath(p);
    if (kind === "image") images.push(p);
    else if (kind === "video") videos.push(p);
    else if (kind === "audio") audios.push(p);
    else unsupported.push(fileBaseName(p) ?? p);
  }
  if (images.length) await dropImages(images, at);
  if (videos.length) await insertVideosFromPaths(videos, at);
  if (audios.length) await insertAudiosFromPaths(audios, at);
  if (unsupported.length && !images.length && !videos.length && !audios.length) {
    useDocument.setState({
      error: `Формат файла не поддерживается (${unsupported.join(", ")}). Видео: MP4, MOV, M4V; аудио: MP3, M4A, AAC, WAV; картинки: PNG, JPEG, GIF, WebP, SVG, TIFF, HEIC, PDF.`,
    });
  }
}

// ---------- Правка свойств видео и аудио (для инспектора)

const sendLiveMedia = latestOnly((p: { ids: string[]; f: (o: SlideObject) => SlideObject; key: string; label: string }) =>
  updateObjects(p.f, { ids: p.ids, coalesceKey: p.key, label: p.label }),
);

export async function editMediaObjects(ids: string[], field: string, f: (o: SlideObject) => SlideObject, final: boolean, label: string) {
  const key = `media-${field}:${ids.join(",")}`;
  if (final) {
    await sendLiveMedia.flush();
    await updateObjects(f, { ids, coalesceKey: key, label });
    await seal();
  } else {
    await sendLiveMedia({ ids, f, key, label });
  }
}

export async function replaceMediaFile(object: SlideObject) {
  const d = useDocument.getState().doc;
  if (!d) return;
  if (object.content.type === "video") {
    const path = await open({ multiple: false, directory: false, filters: [{ name: "Фильмы", extensions: [...VIDEO_EXTENSIONS] }] });
    if (typeof path !== "string") return;
    const opts = currentMediaInsertOptions();
    try {
      stopMediaPlayback();
      const run = await runWithMediaTranscode(transcodeTitle(fileBaseName(path) ?? path, "H.264"), ({ jobId }) =>
        core.addVideo(d, path, opts, jobId),
      );
      if (run.cancelled) return;
      const added = run.value;
      let poster = added.poster?.id;
      let durationMs = added.media.durationMs;
      if (!poster || !durationMs) {
        const cap = await captureVideoFrameInBrowser(mediaSrcUrl(d, added.media.id), 0);
        if (cap) {
          if (!poster) poster = (await editorApi.addMediaBytes(d, cap.bytes).catch(() => undefined))?.media?.id;
          if (!durationMs && cap.durationMs) durationMs = cap.durationMs;
        }
      }
      await editMediaObjects(
        [object.id],
        "replace-video",
        (o) =>
          o.content.type === "video"
            ? {
                ...o,
                content: {
                  ...o.content,
                  media: added.media.id,
                  poster,
                  posterTimeMs: 0,
                  durationMs,
                  trimStartMs: 0,
                  trimEndMs: undefined,
                  fileName: fileBaseName(path),
                },
              }
            : o,
        true,
        "замену фильма",
      );
      notifyConversionNotes([added]);
    } catch (e) {
      if (isCancelledError(e)) return;
      useDocument.setState({ error: `Не удалось заменить фильм: ${String((e as { message?: string })?.message ?? e)}` });
    }
  } else if (object.content.type === "audio") {
    const path = await open({ multiple: false, directory: false, filters: [{ name: "Аудио", extensions: [...AUDIO_EXTENSIONS] }] });
    if (typeof path !== "string") return;
    const opts = currentMediaInsertOptions();
    try {
      stopMediaPlayback();
      const run = await runWithMediaTranscode(transcodeTitle(fileBaseName(path) ?? path, "AAC"), ({ jobId }) =>
        core.addSlideAudio(d, path, opts, jobId),
      );
      if (run.cancelled) return;
      const added = run.value;
      await editMediaObjects(
        [object.id],
        "replace-audio",
        (o) =>
          o.content.type === "audio"
            ? {
                ...o,
                content: {
                  ...o.content,
                  media: added.media.id,
                  durationMs: added.media.durationMs,
                  trimStartMs: 0,
                  trimEndMs: undefined,
                  fileName: fileBaseName(path),
                },
              }
            : o,
        true,
        "замену аудио",
      );
      notifyConversionNotes([added]);
    } catch (e) {
      if (isCancelledError(e)) return;
      useDocument.setState({ error: `Не удалось заменить аудио: ${String((e as { message?: string })?.message ?? e)}` });
    }
  }
}

export async function updateVideoPosterTime(object: SlideObject, timeMs: number, final: boolean) {
  const d = useDocument.getState().doc;
  if (!d || object.content.type !== "video") return;
  const clamped = Math.max(0, Math.round(timeMs));
  let posterId = object.content.poster;
  if (final) {
    const fromCore = await core.extractVideoPoster(d, object.content.media, clamped).catch(() => null);
    if (fromCore) {
      posterId = fromCore.id;
    } else {
      const cap = await captureVideoFrameInBrowser(mediaSrcUrl(d, object.content.media), clamped);
      if (cap) {
        const saved = await editorApi.addMediaBytes(d, cap.bytes).catch(() => null);
        if (saved?.media) posterId = saved.media.id;
      }
    }
  }
  await editMediaObjects(
    [object.id],
    "poster",
    (o) => (o.content.type === "video" ? { ...o, content: { ...o.content, posterTimeMs: clamped, poster: posterId } } : o),
    final,
    "Заставка фильма",
  );
}

// Чтобы кнопка Escape останавливала плеер редактора.
export function handleMediaEscape(): boolean {
  if (useMediaPlayback.getState().playingId) {
    stopMediaPlayback();
    return true;
  }
  return false;
}

// Снятие выделения при клике вне воспроизводимого объекта — не мешаем, остановка только при явном стопе или смене слайда.
void useEditor;
