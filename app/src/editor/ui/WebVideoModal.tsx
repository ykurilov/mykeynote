// Окно «Добавление видео из интернета» / «Замена видео из интернета» (по замеру Keynote 14.5: 475×345 pt).
// Принимает только проверенные ссылки YouTube и Vimeo; при наличии сети загружает
// живую миниатюру, название и автора через официальный oEmbed (data-URL, без ослабления CSP),
// блокирует несуществующий ролик («Не удалось найти видео.») и не блокирует вставку в офлайне.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import { useDocument } from "../../core/store";
import { mediaSrcUrl } from "../logic/media";
import { useEditor } from "../editorState";
import {
  parseWebVideoUrl,
  WEB_VIDEO_DISCLAIMER,
  WEB_VIDEO_INVALID_MSG,
  webVideoProviderName,
} from "../logic/webVideo";
import {
  closeWebVideoModal,
  insertWebVideoFromUrl,
  previewWebVideoUrl,
  replaceWebVideoUrl,
} from "../mediaActions";
import type { Slide } from "../../bindings/Slide";
import "./web-video.css";

export interface WebVideoDialogPreview {
  title?: string;
  author?: string;
  posterUrl?: string;
  offline?: boolean;
  error?: string;
}

// Постоянный пустой список: новый `[]` в селекторе на каждый вызов зацикливает React.
const NO_SLIDES: readonly Slide[] = [];

export function WebVideoModalHost() {
  const modal = useEditor((e) => e.webVideoModal);
  const doc = useDocument((s) => s.doc);
  const slides = useDocument((s) => s.presentation?.slides ?? NO_SLIDES);
  if (!modal) return null;

  let initialUrl = "";
  let targetObject = null;
  let initialPreview: WebVideoDialogPreview | undefined;
  if (modal.mode === "replace") {
    for (const s of slides) {
      const found = s.objects.find((o) => o.id === modal.objectId);
      if (found && found.content.type === "webVideo") {
        targetObject = found;
        initialUrl = found.content.url;
        initialPreview = {
          title: found.content.title,
          author: found.content.author,
          posterUrl: doc && found.content.poster ? mediaSrcUrl(doc, found.content.poster) : undefined,
        };
        break;
      }
    }
    if (!targetObject) return null;
  }

  const obj = targetObject;
  return createPortal(
    <WebVideoModal
      mode={modal.mode}
      initialUrl={initialUrl}
      preview={initialPreview}
      onPreview={previewWebVideoUrl}
      onClose={closeWebVideoModal}
      onSubmit={async (url) => {
        if (modal.mode === "replace" && obj) {
          return replaceWebVideoUrl(obj, url);
        }
        return insertWebVideoFromUrl(url);
      }}
    />,
    document.body,
  );
}

export interface WebVideoModalProps {
  mode: "insert" | "replace";
  initialUrl?: string;
  /** Предпросмотр постера, названия и автора (для режима замены или сразу готовых данных). */
  preview?: WebVideoDialogPreview;
  /** Асинхронная подгрузка предпросмотра (миниатюра data-URL, название, автор) при вводе ссылки. */
  onPreview?: (url: string) => Promise<WebVideoDialogPreview>;
  onClose: () => void;
  onSubmit: (url: string) => Promise<string | null>;
}

export function WebVideoModal({ mode, initialUrl = "", preview, onPreview, onClose, onSubmit }: WebVideoModalProps) {
  const [rawUrl, setRawUrl] = useState(initialUrl);
  const [touched, setTouched] = useState(false);
  const [busy, setBusy] = useState(false);
  const [submitErr, setSubmitErr] = useState<string | null>(null);
  const [livePreview, setLivePreview] = useState<{ url: string; data: WebVideoDialogPreview } | null>(null);
  const [previewLoading, setPreviewLoading] = useState(false);
  const inputRef = useRef<HTMLInputElement>(null);

  const parsed = parseWebVideoUrl(rawUrl);
  const trimmed = rawUrl.trim();
  const showInvalid = !busy && (touched || trimmed.length > 0) && trimmed.length > 0 && !parsed;
  const previewMatchesInitial = Boolean(preview && trimmed === initialUrl.trim());
  const activeLive = livePreview && livePreview.url === trimmed ? livePreview.data : null;
  const shownPreview: WebVideoDialogPreview | null = activeLive ?? (previewMatchesInitial ? (preview ?? null) : null);
  const previewError = activeLive?.error ?? null;
  const activeError = submitErr || previewError || (showInvalid ? WEB_VIDEO_INVALID_MSG : null);

  // Как в Keynote 14.5: фокус в поле URL без выделения текста — курсор стоит в конце строки.
  useEffect(() => {
    const el = inputRef.current;
    if (!el) return;
    el.focus();
    const end = el.value.length;
    el.setSelectionRange(end, end);
  }, []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && !busy) onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [busy, onClose]);

  // Живая подгрузка настоящей миниатюры, названия и автора при вводе верной ссылки.
  useEffect(() => {
    if (!onPreview || !parsed || previewMatchesInitial) {
      setPreviewLoading(false);
      return;
    }
    if (livePreview && livePreview.url === trimmed) return;
    let cancelled = false;
    setPreviewLoading(true);
    const timer = setTimeout(() => {
      void onPreview(trimmed)
        .then((data) => {
          if (cancelled) return;
          setLivePreview({ url: trimmed, data });
          setPreviewLoading(false);
        })
        .catch(() => {
          if (cancelled) return;
          setPreviewLoading(false);
        });
    }, 220);
    return () => {
      cancelled = true;
      clearTimeout(timer);
    };
  }, [onPreview, parsed, trimmed, previewMatchesInitial, livePreview]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setTouched(true);
    if (!parsed || busy || Boolean(activeError)) return;
    setBusy(true);
    setSubmitErr(null);
    const err = await onSubmit(rawUrl);
    setBusy(false);
    if (err) {
      setSubmitErr(err);
    } else {
      onClose();
    }
  };

  const title = mode === "replace" ? "Замена видео из интернета" : "Добавление видео из интернета";
  const actionLabel = mode === "replace" ? "Заменить" : "Вставить";
  const providerName = parsed ? webVideoProviderName(parsed.provider) : null;

  return (
    <div
      className="layout-dialog__backdrop web-video-dialog__backdrop"
      onPointerDown={(e) => {
        if (e.target === e.currentTarget && !busy) onClose();
      }}
    >
      <form
        className="layout-dialog web-video-dialog"
        role="dialog"
        aria-modal="true"
        aria-label={title}
        onSubmit={(e) => void handleSubmit(e)}
      >
        <h2 className="web-video-dialog__title">{title}</h2>

        <div className="web-video-dialog__stage">
          {busy || (previewLoading && !shownPreview && !activeError) ? (
            <div className="web-video-dialog__loading" role="status">
              <span className="web-video-dialog__spinner" aria-hidden />
              <span>Загрузка видео из интернета…</span>
            </div>
          ) : activeError ? (
            <div className="web-video-dialog__state" role="alert">
              <svg className="web-video-dialog__warn-icon" width="64" height="58" viewBox="0 0 64 58" aria-hidden>
                <path
                  d="M27.7 5.2c1.9-3.3 6.7-3.3 8.6 0l24.4 42.6c1.9 3.3-.5 7.4-4.3 7.4H7.6c-3.8 0-6.2-4.1-4.3-7.4L27.7 5.2z"
                  fill="currentColor"
                />
                <rect x="29.4" y="19" width="5.2" height="19" rx="2.6" fill="#ffffff" />
                <circle cx="32" cy="45.2" r="3" fill="#ffffff" />
              </svg>
              <p className="web-video-dialog__state-heading">{activeError}</p>
            </div>
          ) : parsed ? (
            <div className="web-video-dialog__preview">
              <div className="web-video-dialog__thumb">
                {shownPreview?.posterUrl ? (
                  <img
                    className="web-video-dialog__thumb-img"
                    src={shownPreview.posterUrl}
                    alt=""
                    onError={(e) => {
                      e.currentTarget.style.display = "none";
                    }}
                  />
                ) : (
                  <div className="web-video-dialog__thumb-fallback">
                    <span className="web-video-dialog__thumb-play" aria-hidden>
                      <svg width="20" height="20" viewBox="0 0 24 24">
                        <path d="M8 5.2v13.6L19.5 12z" fill="currentColor" />
                      </svg>
                    </span>
                  </div>
                )}
              </div>
              <div className="web-video-dialog__meta">
                <div className="web-video-dialog__video-title">
                  {shownPreview?.title?.trim() || `Видео ${providerName} (${parsed.videoId})`}
                </div>
                <div className="web-video-dialog__video-author">
                  {shownPreview?.author?.trim() || providerName}
                </div>
              </div>
            </div>
          ) : (
            <div className="web-video-dialog__state">
              <svg className="web-video-dialog__cloud-icon" width="128" height="88" viewBox="0 0 114 78" aria-hidden>
                <path
                  d="M30 74h58c13.3 0 24-10.3 24-23.2 0-11.6-8.7-21.3-20.1-22.9C88.3 12.1 74.4 2 58 2 40.3 2 25.8 14.9 23.4 31.7 11.4 33.4 2 43.4 2 55.6 2 65.8 10.6 74 21 74h9z"
                  fill="currentColor"
                />
                <path d="M49 27v29l24.5-14.5L49 27z" fill="#ffffff" />
              </svg>
              <p className="web-video-dialog__state-heading">Добавьте видео из YouTube и Vimeo.</p>
              <p className="web-video-dialog__disclaimer">{WEB_VIDEO_DISCLAIMER}</p>
            </div>
          )}
        </div>

        <div className="web-video-dialog__input-row">
          <input
            ref={inputRef}
            type="url"
            className="web-video-dialog__input"
            aria-label="URL-адрес видео"
            placeholder="Введите URL"
            value={rawUrl}
            disabled={busy}
            onChange={(e) => {
              setRawUrl(e.target.value);
              setSubmitErr(null);
            }}
            onBlur={() => setTouched(true)}
          />
        </div>

        <div className="web-video-dialog__footer">
          <button type="button" className="web-video-dialog__btn" onClick={onClose} disabled={busy}>
            Отменить
          </button>
          <button
            type="submit"
            className="web-video-dialog__btn web-video-dialog__btn--primary"
            disabled={!parsed || busy || Boolean(activeError)}
          >
            {actionLabel}
          </button>
        </div>
      </form>
    </div>
  );
}
