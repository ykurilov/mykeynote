// Строгий разбор и проверка URL для «Видео из интернета» (YouTube и Vimeo).
// Зеркалирует `crates/model/src/web_video.rs`: допускает только официальные
// хосты YouTube и Vimeo, собирает `embedUrl` с нуля из проверенного ID и
// никогда не подставляет сырую строку пользователя в `iframe.src`.
import { useEffect, useState } from "react";

import type { PreparedWebVideo } from "../../bindings/PreparedWebVideo";
import type { Size } from "../../bindings/Size";
import type { SlideObject } from "../../bindings/SlideObject";
import type { WebVideoObject } from "../../bindings/WebVideoObject";
import type { WebVideoProvider } from "../../bindings/WebVideoProvider";
import { fitVideoFrame } from "./media";

export const WEB_VIDEO_INVALID_MSG = "Вы не ввели действительный URL-адрес видео на YouTube или Vimeo.";
export const WEB_VIDEO_DISCLAIMER = "Для стороннего содержимого и служб могут действовать дополнительные положения и условия.";

/**
 * Ограниченная песочница встроенного плеера: без `allow-top-navigation`,
 * `allow-forms` и `allow-modals`. Изоляция встроенной страницы от Tauri IPC
 * обеспечивается атрибутом `sandbox` и чужим origin (`youtube-nocookie.com` /
 * `player.vimeo.com`), а не директивой `connect-src` CSP (которая разрешает `ipc:`).
 */
export const WEB_VIDEO_IFRAME_SANDBOX = "allow-scripts allow-same-origin allow-presentation allow-popups";
export const WEB_VIDEO_IFRAME_ALLOW = "autoplay; fullscreen; picture-in-picture; encrypted-media";

const YOUTUBE_ID_RE = /^[A-Za-z0-9_-]{11}$/;
const VIMEO_ID_RE = /^[0-9]{1,15}$/;
const VIMEO_HASH_RE = /^[A-Fa-f0-9]{6,20}$/;
const MAX_START_SEC = 86_400;

const ALLOWED_EMBED_RE =
  /^https:\/\/(?:www\.youtube-nocookie\.com\/embed\/[A-Za-z0-9_-]{11}\?|player\.vimeo\.com\/video\/[0-9]{1,15}\?)/;

export interface ParsedWebVideo {
  provider: WebVideoProvider;
  videoId: string;
  hash?: string;
  startSec?: number;
  canonicalUrl: string;
  embedUrl: string;
}

export function webVideoProviderName(p: WebVideoProvider): string {
  return p === "youTube" ? "YouTube" : "Vimeo";
}

function parseStartSeconds(raw: string | null): number | undefined {
  if (!raw || raw.length > 16) return undefined;
  if (/^\d+$/.test(raw)) {
    const n = Number(raw);
    return Number.isSafeInteger(n) && n > 0 && n <= MAX_START_SEC ? n : undefined;
  }
  const m = /^(?:(\d+)h)?(?:(\d+)m)?(?:(\d+)s)?$/i.exec(raw);
  if (!m || (!m[1] && !m[2] && !m[3])) return undefined;
  const total = (Number(m[1] ?? 0) * 3600) + (Number(m[2] ?? 0) * 60) + Number(m[3] ?? 0);
  return total > 0 && total <= MAX_START_SEC ? total : undefined;
}

export function buildSafeEmbedUrl(
  wv: Pick<WebVideoObject, "provider" | "videoId" | "hash" | "startSec">,
  autoplay: boolean,
): string | null {
  if (wv.provider === "youTube") {
    if (!YOUTUBE_ID_RE.test(wv.videoId)) return null;
    let url = `https://www.youtube-nocookie.com/embed/${wv.videoId}?rel=0&modestbranding=1&playsinline=1`;
    if (autoplay) url += "&autoplay=1";
    if (typeof wv.startSec === "number" && Number.isInteger(wv.startSec) && wv.startSec > 0 && wv.startSec <= MAX_START_SEC) {
      url += `&start=${wv.startSec}`;
    }
    return isAllowedEmbedUrl(url) ? url : null;
  }
  if (wv.provider === "vimeo") {
    if (!VIMEO_ID_RE.test(wv.videoId)) return null;
    if (wv.hash !== undefined && !VIMEO_HASH_RE.test(wv.hash)) return null;
    let url = `https://player.vimeo.com/video/${wv.videoId}?dnt=1`;
    if (wv.hash) url += `&h=${wv.hash}`;
    if (autoplay) url += "&autoplay=1";
    return isAllowedEmbedUrl(url) ? url : null;
  }
  return null;
}

export function isAllowedEmbedUrl(url: string): boolean {
  return ALLOWED_EMBED_RE.test(url);
}

export function parseWebVideoUrl(raw: string): ParsedWebVideo | null {
  const trimmed = raw.trim();
  if (!trimmed || trimmed.length > 2048 || /[\s\x00-\x1f\x7f]/.test(trimmed)) return null;

  let u: URL;
  try {
    u = new URL(trimmed);
  } catch {
    return null;
  }
  if (u.protocol !== "https:" && u.protocol !== "http:") return null;
  // Запрещаем userinfo, порты, обратные слэши и обход каталогов.
  if (u.username || u.password || u.port) return null;
  if (trimmed.includes("\\") || u.pathname.includes("..")) return null;

  const host = u.hostname.toLowerCase();
  const segments = u.pathname.split("/").filter(Boolean);

  if (
    host === "youtube.com" ||
    host === "www.youtube.com" ||
    host === "m.youtube.com" ||
    host === "youtube-nocookie.com" ||
    host === "www.youtube-nocookie.com"
  ) {
    let id: string | null = null;
    if (segments.length === 1 && segments[0] === "watch") {
      id = u.searchParams.get("v");
    } else if (segments.length === 2 && (segments[0] === "embed" || segments[0] === "shorts" || segments[0] === "live")) {
      id = segments[1];
    }
    if (!id || !YOUTUBE_ID_RE.test(id)) return null;
    const startSec = parseStartSeconds(u.searchParams.get("t") ?? u.searchParams.get("start"));
    const canonicalUrl = startSec ? `https://www.youtube.com/watch?v=${id}&t=${startSec}s` : `https://www.youtube.com/watch?v=${id}`;
    const embedUrl = buildSafeEmbedUrl({ provider: "youTube", videoId: id, startSec }, false);
    if (!embedUrl) return null;
    return { provider: "youTube", videoId: id, startSec, canonicalUrl, embedUrl };
  }

  if (host === "youtu.be") {
    if (segments.length !== 1 || !YOUTUBE_ID_RE.test(segments[0])) return null;
    const id = segments[0];
    const startSec = parseStartSeconds(u.searchParams.get("t") ?? u.searchParams.get("start"));
    const canonicalUrl = startSec ? `https://www.youtube.com/watch?v=${id}&t=${startSec}s` : `https://www.youtube.com/watch?v=${id}`;
    const embedUrl = buildSafeEmbedUrl({ provider: "youTube", videoId: id, startSec }, false);
    if (!embedUrl) return null;
    return { provider: "youTube", videoId: id, startSec, canonicalUrl, embedUrl };
  }

  if (host === "vimeo.com" || host === "www.vimeo.com") {
    let id: string | undefined;
    let pathHash: string | undefined;
    if (segments.length === 1) {
      id = segments[0];
    } else if (segments.length === 2 && segments[0] === "video") {
      id = segments[1];
    } else if (segments.length === 2) {
      [id, pathHash] = segments;
    } else if (segments.length === 3 && segments[0] === "channels") {
      id = segments[2];
    } else if (segments.length === 4 && segments[0] === "groups" && segments[2] === "videos") {
      id = segments[3];
    } else if (segments.length === 3 && segments[0] === "manage" && segments[1] === "videos") {
      id = segments[2];
    } else if (segments.length === 4 && segments[0] === "manage" && segments[1] === "videos") {
      id = segments[2];
      pathHash = segments[3];
    } else {
      return null;
    }
    if (!id || !VIMEO_ID_RE.test(id)) return null;
    const rawHash = pathHash ?? u.searchParams.get("h") ?? undefined;
    if (rawHash !== undefined && !VIMEO_HASH_RE.test(rawHash)) return null;
    const canonicalUrl = rawHash ? `https://vimeo.com/${id}/${rawHash}` : `https://vimeo.com/${id}`;
    const embedUrl = buildSafeEmbedUrl({ provider: "vimeo", videoId: id, hash: rawHash }, false);
    if (!embedUrl) return null;
    return { provider: "vimeo", videoId: id, hash: rawHash, canonicalUrl, embedUrl };
  }

  if (host === "player.vimeo.com") {
    if (segments.length !== 2 || segments[0] !== "video" || !VIMEO_ID_RE.test(segments[1])) return null;
    const id = segments[1];
    const rawHash = u.searchParams.get("h") ?? undefined;
    if (rawHash !== undefined && !VIMEO_HASH_RE.test(rawHash)) return null;
    const canonicalUrl = rawHash ? `https://vimeo.com/${id}/${rawHash}` : `https://vimeo.com/${id}`;
    const embedUrl = buildSafeEmbedUrl({ provider: "vimeo", videoId: id, hash: rawHash }, false);
    if (!embedUrl) return null;
    return { provider: "vimeo", videoId: id, hash: rawHash, canonicalUrl, embedUrl };
  }

  return null;
}

export function createWebVideoObject(prepared: PreparedWebVideo, slideSize: Size): SlideObject {
  const frame = fitVideoFrame(slideSize, prepared.pixelSize);
  const id = `wv_${crypto.randomUUID().slice(0, 10)}`;
  const content: WebVideoObject = {
    url: prepared.url,
    provider: prepared.provider,
    videoId: prepared.videoId,
    ...(prepared.hash ? { hash: prepared.hash } : {}),
    ...(prepared.startSec ? { startSec: prepared.startSec } : {}),
    ...(prepared.title ? { title: prepared.title } : {}),
    ...(prepared.author ? { author: prepared.author } : {}),
    ...(prepared.poster ? { poster: prepared.poster.id } : {}),
    loadOnClick: true,
    description: "",
  };
  return {
    id,
    frame,
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: { type: "webVideo", ...content },
  };
}

/** Реактивный признак наличия сети (`navigator.onLine` + события `online`/`offline`). */
export function useOnlineStatus(): boolean {
  const [online, setOnline] = useState(() => (typeof navigator === "undefined" ? true : navigator.onLine !== false));
  useEffect(() => {
    const on = () => setOnline(true);
    const off = () => setOnline(false);
    window.addEventListener("online", on);
    window.addEventListener("offline", off);
    return () => {
      window.removeEventListener("online", on);
      window.removeEventListener("offline", off);
    };
  }, []);
  return online;
}
