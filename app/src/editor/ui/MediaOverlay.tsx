// Слой воспроизведения видео и аудио прямо на холсте редактора, как в Keynote 14:
// - на видео по центру чисто белая круглая кнопка Play (~7,1 % ширины ролика);
//   во время воспроизведения кнопка пропадает и ролик играет чисто без лишних панелей поверх кадра;
//   щелчок по ролику ставит его на паузу и возвращает кнопку Play;
// - у аудио при наведении и выделении на холсте нет лишнего кружка Play (как в Keynote 14):
//   воспроизведение запускается двойным щелчком по значку или из вкладки «Аудио».
import { useEffect, useRef, useState } from "react";

import type { AudioObject } from "../../bindings/AudioObject";
import type { Frame } from "../../bindings/Frame";
import type { LiveVideoObject } from "../../bindings/LiveVideoObject";
import type { SlideObject } from "../../bindings/SlideObject";
import type { VideoObject } from "../../bindings/VideoObject";
import type { WebVideoObject } from "../../bindings/WebVideoObject";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { clampLiveVideoCornerRadius, clampLiveVideoScale } from "../logic/liveVideo";
import { acquireCameraStream, classifyCameraError, useLiveVideoPreview } from "../logic/liveVideoStream";
import { effectiveTrimSeconds, mediaSrcUrl } from "../logic/media";
import {
  buildSafeEmbedUrl,
  useOnlineStatus,
  WEB_VIDEO_IFRAME_ALLOW,
  WEB_VIDEO_IFRAME_SANDBOX,
  webVideoProviderName,
} from "../logic/webVideo";
import { videoStrokeInset } from "../../show/media";
import { stopMediaPlayback, toggleMediaPlay, useMediaPlayback } from "../mediaActions";
import "./media-overlay.css";
import "./web-video.css";
import "./live-video.css";

export function MediaOverlay({
  objects,
  selectedIds,
  scale,
  frameOf,
}: {
  objects: readonly SlideObject[];
  selectedIds: readonly string[];
  scale: number;
  frameOf: (o: SlideObject) => Frame;
}) {
  const doc = useDocument((s) => s.doc);
  const recordAudioOpen = useEditor((e) => e.recordAudioOpen);
  const { playingId, paused, seekRequest } = useMediaPlayback();
  if (!doc) return null;

  const mediaObjs = objects.filter(
    (o) =>
      o.content.type === "video" ||
      o.content.type === "webVideo" ||
      o.content.type === "liveVideo" ||
      o.content.type === "audio",
  );
  if (!mediaObjs.length) return null;

  return (
    <div className="media-overlay" aria-hidden={false}>
      {mediaObjs.map((o) => {
        const f = frameOf(o);
        const isPlaying = playingId === o.id;
        const isSelected = selectedIds.includes(o.id);
        if (o.content.type === "video") {
          return (
            <VideoCanvasItem
              key={o.id}
              doc={doc}
              object={o}
              video={o.content}
              frame={f}
              scale={scale}
              selected={isSelected}
              hidePlay={recordAudioOpen}
              active={isPlaying}
              paused={isPlaying ? paused : true}
              seekRequest={seekRequest?.objectId === o.id ? seekRequest : null}
            />
          );
        }
        if (o.content.type === "webVideo") {
          return (
            <WebVideoCanvasItem
              key={o.id}
              doc={doc}
              object={o}
              webVideo={o.content}
              frame={f}
              scale={scale}
              selected={isSelected}
              hidePlay={recordAudioOpen}
              active={isPlaying}
            />
          );
        }
        if (o.content.type === "liveVideo") {
          return (
            <LiveVideoCanvasItem
              key={o.id}
              object={o}
              liveVideo={o.content}
              frame={f}
              scale={scale}
              selected={isSelected}
              hideToggle={recordAudioOpen}
            />
          );
        }
        if (o.content.type === "audio") {
          return (
            <AudioCanvasItem
              key={o.id}
              doc={doc}
              audio={o.content}
              frame={f}
              scale={scale}
              selected={isSelected}
              active={isPlaying}
              paused={isPlaying ? paused : true}
              seekRequest={seekRequest?.objectId === o.id ? seekRequest : null}
            />
          );
        }
        return null;
      })}
    </div>
  );
}

function VideoCanvasItem({
  doc,
  object,
  video,
  frame,
  scale,
  selected,
  hidePlay,
  active,
  paused,
  seekRequest,
}: {
  doc: string;
  object: SlideObject;
  video: VideoObject;
  frame: Frame;
  scale: number;
  selected: boolean;
  hidePlay: boolean;
  active: boolean;
  paused: boolean;
  seekRequest: { toMs: number; nonce: number } | null;
}) {
  const videoRef = useRef<HTMLVideoElement>(null);
  const [totalMs, setTotalMs] = useState(video.durationMs ?? 0);
  const [err, setErr] = useState<string | null>(null);
  const dirRef = useRef<1 | -1>(1);
  const src = mediaSrcUrl(doc, video.media);

  useEffect(() => {
    setErr(null);
  }, [src]);

  useEffect(() => {
    const el = videoRef.current;
    if (!el || !active) return;
    el.volume = Math.max(0, Math.min(1, video.volume));
  }, [active, video.volume]);

  useEffect(() => {
    const el = videoRef.current;
    if (!el || !active) return;
    const { startS } = effectiveTrimSeconds(video.durationMs, video.trimStartMs, video.trimEndMs);
    if (el.currentTime < startS) el.currentTime = startS;
    if (paused) {
      el.pause();
    } else {
      dirRef.current = 1;
      void el.play().catch((e) => setErr(`Не удалось воспроизвести фильм: ${String(e)}`));
    }
  }, [active, paused, video.durationMs, video.trimStartMs, video.trimEndMs]);

  useEffect(() => {
    const el = videoRef.current;
    if (!el || !active || !seekRequest) return;
    el.currentTime = seekRequest.toMs / 1000;
    useMediaPlayback.setState({ currentMs: seekRequest.toMs });
  }, [active, seekRequest]);

  // «Зациклить вперед-назад» в редакторе: при обратном ходе шагаем кадрами назад.
  useEffect(() => {
    if (!active || paused || video.repeat !== "loopBackAndForth") return;
    let raf = 0;
    let last = performance.now();
    const tick = (t: number) => {
      const el = videoRef.current;
      const dt = (t - last) / 1000;
      last = t;
      if (el && dirRef.current === -1) {
        const { startS } = effectiveTrimSeconds(video.durationMs ?? totalMs, video.trimStartMs, video.trimEndMs);
        const next = el.currentTime - dt;
        if (next <= startS) {
          el.currentTime = startS;
          dirRef.current = 1;
          void el.play().catch(() => {});
        } else {
          el.currentTime = next;
          useMediaPlayback.setState({ currentMs: Math.round(next * 1000) });
        }
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [active, paused, video.repeat, video.durationMs, video.trimStartMs, video.trimEndMs, totalMs]);

  const w = frame.width * scale;
  const h = frame.height * scale;
  const flip = `${object.flipHorizontal ? " scaleX(-1)" : ""}${object.flipVertical ? " scaleY(-1)" : ""}`;
  const style: React.CSSProperties = {
    left: frame.x * scale,
    top: frame.y * scale,
    width: w,
    height: h,
    transform: frame.rotation ? `rotate(${frame.rotation}deg)` : undefined,
    opacity: object.opacity,
  };

  // В Keynote 14 кнопка Play на ролике имеет постоянный экранный диаметр ~66 пт
  // (не зависит от ширины ролика и масштаба; уменьшается только на совсем мелких роликах).
  const btnSize = Math.round(Math.min(66, Math.max(24, Math.min(w, h) * 0.45)));
  if (!active) {
    // Как в Keynote 14: кнопка Play по центру фильма видна только у выбранного фильма
    // (и скрывается, когда открыта панель «Запись звука»).
    if (!selected || hidePlay) return null;
    return (
      <div className="media-box media-box--idle" style={style}>
        <button
          type="button"
          className="media-play-btn"
          style={{ width: btnSize, height: btnSize }}
          title="Воспроизвести фильм"
          aria-label="Воспроизвести фильм"
          onPointerDown={(e) => {
            e.stopPropagation();
            toggleMediaPlay(object.id);
          }}
        >
          <svg viewBox="0 0 24 24" width={btnSize * 0.72} height={btnSize * 0.72} aria-hidden>
            <path d="M7.5 3.5v17L20.5 12z" fill="currentColor" />
          </svg>
        </button>
      </div>
    );
  }

  const { startS, endS } = effectiveTrimSeconds(video.durationMs ?? totalMs, video.trimStartMs, video.trimEndMs);
  const clipStartMs = Math.round(startS * 1000);
  // Обводка видео в SVG рисуется по контуру рамки (половина внутрь, половина наружу):
  // сдвигаем <video> внутрь на половину толщины, чтобы рамка стиля не обрезалась во время воспроизведения.
  const inset = videoStrokeInset(w, h, video.stroke ? video.stroke.width * scale : 0);
  const playBoxStyle: React.CSSProperties = inset
    ? { ...style, padding: inset, boxSizing: "border-box" }
    : style;

  return (
    <div className="media-box media-box--playing" style={playBoxStyle} onPointerDown={(e) => e.stopPropagation()}>
      <video
        ref={videoRef}
        className="media-video"
        style={flip ? { transform: flip.trim() } : undefined}
        src={src}
        playsInline
        onLoadedMetadata={(e) => {
          const el = e.currentTarget;
          const dur = Number.isFinite(el.duration) ? Math.round(el.duration * 1000) : video.durationMs ?? 0;
          setTotalMs(dur);
          useMediaPlayback.setState({ durationMs: dur });
          el.volume = Math.max(0, Math.min(1, video.volume));
          if (startS > 0) el.currentTime = startS;
          if (!paused) void el.play().catch(() => {});
        }}
        onTimeUpdate={(e) => {
          const el = e.currentTarget;
          const ms = Math.round(el.currentTime * 1000);
          useMediaPlayback.setState({ currentMs: ms });
          if (endS !== null && el.currentTime >= endS - 0.03 && dirRef.current === 1) {
            if (video.repeat === "loop") {
              el.currentTime = startS;
              void el.play().catch(() => {});
            } else if (video.repeat === "loopBackAndForth") {
              el.pause();
              dirRef.current = -1;
            } else {
              el.pause();
              el.currentTime = startS;
              useMediaPlayback.setState({ paused: true, currentMs: clipStartMs });
            }
          }
        }}
        onEnded={(e) => {
          const el = e.currentTarget;
          if (video.repeat === "loop") {
            el.currentTime = startS;
            void el.play().catch(() => {});
          } else if (video.repeat === "loopBackAndForth") {
            el.pause();
            dirRef.current = -1;
          } else {
            el.currentTime = startS;
            useMediaPlayback.setState({ paused: true, currentMs: clipStartMs });
          }
        }}
        onError={() => setErr("Этот файл не воспроизводится в macOS")}
        onClick={() => toggleMediaPlay(object.id)}
      />
      {err ? (
        <div className="media-error">
          <span>{err}</span>
          <button type="button" onClick={stopMediaPlayback}>Закрыть</button>
        </div>
      ) : paused ? (
        <div className="media-paused-center">
          <button
            type="button"
            className="media-play-btn"
            style={{ width: btnSize, height: btnSize }}
            title="Воспроизвести фильм"
            aria-label="Воспроизвести фильм"
            onPointerDown={(e) => {
              e.stopPropagation();
              toggleMediaPlay(object.id);
            }}
          >
            <svg viewBox="0 0 24 24" width={btnSize * 0.72} height={btnSize * 0.72} aria-hidden>
              <path d="M7.5 3.5v17L20.5 12z" fill="currentColor" />
            </svg>
          </button>
        </div>
      ) : null}
    </div>
  );
}

function WebVideoCanvasItem({
  doc,
  object,
  webVideo,
  frame,
  scale,
  selected,
  hidePlay,
  active,
}: {
  doc: string;
  object: SlideObject;
  webVideo: WebVideoObject;
  frame: Frame;
  scale: number;
  selected: boolean;
  hidePlay: boolean;
  active: boolean;
}) {
  const online = useOnlineStatus();
  const [retryKey, setRetryKey] = useState(0);
  const [loadFailed, setLoadFailed] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const autoLoad = webVideo.loadOnClick === false;
  const engaged = active || (autoLoad && !dismissed);

  useEffect(() => {
    setLoadFailed(false);
  }, [engaged, online, webVideo.url, retryKey]);

  useEffect(() => {
    setDismissed(false);
  }, [webVideo.loadOnClick, webVideo.url, active]);

  // Как в Keynote 14.5: без крестика поверх плеера — закрытие по Escape или снятию выделения.
  useEffect(() => {
    if (!engaged) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setDismissed(true);
        stopMediaPlayback();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [engaged]);

  useEffect(() => {
    if (active && !selected) {
      stopMediaPlayback();
    }
  }, [active, selected]);

  const w = frame.width * scale;
  const h = frame.height * scale;
  const style: React.CSSProperties = {
    left: frame.x * scale,
    top: frame.y * scale,
    width: w,
    height: h,
    transform: frame.rotation ? `rotate(${frame.rotation}deg)` : undefined,
    opacity: object.opacity,
  };
  const btnSize = Math.round(Math.min(66, Math.max(24, Math.min(w, h) * 0.45)));

  if (!engaged) {
    if (!selected || hidePlay) return null;
    return (
      <div className="media-box media-box--idle" style={style}>
        <button
          type="button"
          className="media-play-btn media-play-btn--web"
          style={{ width: btnSize, height: btnSize }}
          title="Воспроизвести видео из интернета"
          aria-label="Воспроизвести видео из интернета"
          onPointerDown={(e) => {
            e.stopPropagation();
            setDismissed(false);
            toggleMediaPlay(object.id);
          }}
        >
          <svg viewBox="0 0 24 24" width={btnSize * 0.72} height={btnSize * 0.72} aria-hidden>
            <path d="M7.5 3.5v17L20.5 12z" fill="currentColor" />
          </svg>
        </button>
      </div>
    );
  }

  const embedUrl = buildSafeEmbedUrl(webVideo, active);
  const inset = videoStrokeInset(w, h, webVideo.stroke ? webVideo.stroke.width * scale : 0);
  const playBoxStyle: React.CSSProperties = inset ? { ...style, padding: inset, boxSizing: "border-box" } : style;
  const posterUrl = webVideo.poster ? mediaSrcUrl(doc, webVideo.poster) : null;
  const providerName = webVideoProviderName(webVideo.provider);
  const showOffline = !online || loadFailed || !embedUrl;
  const closePlayer = () => {
    setDismissed(true);
    stopMediaPlayback();
  };

  return (
    <div className="media-box media-box--playing" style={playBoxStyle} onPointerDown={(e) => e.stopPropagation()}>
      {showOffline ? (
        <div className="web-video-offline" role="status">
          {posterUrl ? (
            <img
              className="web-video-offline__poster"
              src={posterUrl}
              alt=""
              onError={(e) => {
                e.currentTarget.style.display = "none";
              }}
            />
          ) : null}
          <div className="web-video-offline__card">
            <span className="web-video-offline__title">
              {!embedUrl ? "Недопустимая ссылка видео" : "Нет подключения к интернету"}
            </span>
            <span className="web-video-offline__sub">
              {!embedUrl
                ? "Поддерживаются только видео YouTube и Vimeo."
                : `Видео из интернета (${providerName}) недоступно без сети.`}
            </span>
            <div className="web-video-offline__actions">
              {embedUrl ? (
                <button
                  type="button"
                  className="web-video-offline__btn"
                  onClick={() => {
                    setLoadFailed(false);
                    setRetryKey((k) => k + 1);
                  }}
                >
                  Повторить
                </button>
              ) : null}
              <button type="button" className="web-video-offline__btn" onClick={closePlayer}>
                Закрыть
              </button>
            </div>
          </div>
        </div>
      ) : (
        <iframe
          key={`${embedUrl}:${retryKey}`}
          className="web-video-frame"
          src={embedUrl}
          title={webVideo.title || `Видео ${providerName}`}
          sandbox={WEB_VIDEO_IFRAME_SANDBOX}
          allow={WEB_VIDEO_IFRAME_ALLOW}
          referrerPolicy="strict-origin-when-cross-origin"
          allowFullScreen
          onError={() => setLoadFailed(true)}
        />
      )}
    </div>
  );
}

function AudioCanvasItem({
  doc,
  audio,
  frame,
  scale,
  selected,
  active,
  paused,
  seekRequest,
}: {
  doc: string;
  audio: AudioObject;
  frame: Frame;
  scale: number;
  selected: boolean;
  active: boolean;
  paused: boolean;
  seekRequest: { toMs: number; nonce: number } | null;
}) {
  const audioRef = useRef<HTMLAudioElement>(null);
  const [err, setErr] = useState<string | null>(null);
  const src = mediaSrcUrl(doc, audio.media);

  useEffect(() => {
    const el = audioRef.current;
    if (!el || !active) return;
    el.volume = Math.max(0, Math.min(1, audio.volume));
  }, [active, audio.volume]);

  useEffect(() => {
    const el = audioRef.current;
    if (!el || !active) return;
    const { startS } = effectiveTrimSeconds(audio.durationMs, audio.trimStartMs, audio.trimEndMs);
    if (el.currentTime < startS) el.currentTime = startS;
    if (paused) el.pause();
    else void el.play().catch((e) => setErr(`Не удалось воспроизвести звук: ${String(e)}`));
  }, [active, paused, audio.durationMs, audio.trimStartMs, audio.trimEndMs]);

  useEffect(() => {
    const el = audioRef.current;
    if (!el || !active || !seekRequest) return;
    el.currentTime = seekRequest.toMs / 1000;
  }, [active, seekRequest]);

  const w = frame.width * scale;
  const h = frame.height * scale;
  const side = Math.min(w, h);
  const { startS, endS } = effectiveTrimSeconds(audio.durationMs, audio.trimStartMs, audio.trimEndMs);

  return (
    <div
      className={`media-audio-badge${selected ? " media-audio-badge--selected" : ""}${active && !paused ? " media-audio-badge--playing" : ""}`}
      style={{ left: frame.x * scale + (w - side) / 2, top: frame.y * scale + (h - side) / 2, width: side, height: side }}
    >
      {active ? (
        <audio
          ref={audioRef}
          src={src}
          onLoadedMetadata={(e) => {
            const el = e.currentTarget;
            const dur = Number.isFinite(el.duration) ? Math.round(el.duration * 1000) : audio.durationMs ?? 0;
            useMediaPlayback.setState({ durationMs: dur });
            el.volume = Math.max(0, Math.min(1, audio.volume));
            if (startS > 0) el.currentTime = startS;
            if (!paused) void el.play().catch(() => {});
          }}
          onTimeUpdate={(e) => {
            const el = e.currentTarget;
            useMediaPlayback.setState({ currentMs: Math.round(el.currentTime * 1000) });
            if (endS !== null && el.currentTime >= endS - 0.03) {
              if (audio.repeat === "loop" || audio.repeat === "loopBackAndForth") {
                el.currentTime = startS;
                void el.play().catch(() => {});
              } else {
                el.pause();
                el.currentTime = startS;
                useMediaPlayback.setState({ paused: true, currentMs: Math.round(startS * 1000) });
              }
            }
          }}
          onEnded={(e) => {
            const el = e.currentTarget;
            if (audio.repeat === "loop" || audio.repeat === "loopBackAndForth") {
              el.currentTime = startS;
              void el.play().catch(() => {});
            } else {
              el.currentTime = startS;
              useMediaPlayback.setState({ paused: true, currentMs: Math.round(startS * 1000) });
            }
          }}
          onError={() => {
            setErr("Этот файл не воспроизводится в macOS");
            useDocument.setState({ error: "Этот файл не воспроизводится в macOS." });
            stopMediaPlayback();
          }}
        />
      ) : null}
      {err ? <span className="media-audio-badge__err" title={err}>!</span> : null}
    </div>
  );
}

function LiveVideoCanvasItem({
  object,
  liveVideo,
  frame,
  scale,
  selected,
  hideToggle,
}: {
  object: SlideObject;
  liveVideo: LiveVideoObject;
  frame: Frame;
  scale: number;
  selected: boolean;
  hideToggle: boolean;
}) {
  const previewEnabled = useLiveVideoPreview((s) => s.enabled);
  const togglePreview = useLiveVideoPreview((s) => s.toggle);
  const videoRef = useRef<HTMLVideoElement>(null);
  const [stream, setStream] = useState<MediaStream | null>(null);
  const [errorMsg, setErrorMsg] = useState<string | null>(null);

  useEffect(() => {
    if (!previewEnabled) {
      setStream(null);
      setErrorMsg(null);
      return;
    }
    let cancelled = false;
    let release: (() => void) | null = null;
    setErrorMsg(null);
    acquireCameraStream(liveVideo.deviceId)
      .then((acquired) => {
        if (cancelled) {
          acquired.release();
          return;
        }
        release = acquired.release;
        setStream(acquired.stream);
        if (!liveVideo.deviceId && acquired.deviceLabel) {
          useLiveVideoPreview.getState().setDefaultDeviceLabel(acquired.deviceLabel);
        }
      })
      .catch((err) => {
        if (cancelled) return;
        setStream(null);
        setErrorMsg(classifyCameraError(err).message);
      });
    return () => {
      cancelled = true;
      release?.();
      setStream(null);
    };
  }, [previewEnabled, liveVideo.deviceId]);

  useEffect(() => {
    const el = videoRef.current;
    if (!el) return;
    if (el.srcObject !== stream) {
      el.srcObject = stream;
    }
    if (stream) {
      void el.play().catch(() => {});
    }
  }, [stream]);

  const w = frame.width * scale;
  const h = frame.height * scale;
  const inset = videoStrokeInset(w, h, liveVideo.stroke ? liveVideo.stroke.width * scale : 0);
  const radius =
    liveVideo.mask === "circle"
      ? "50%"
      : `${Math.max(0, clampLiveVideoCornerRadius(liveVideo.cornerRadius ?? 0) * scale - inset)}px`;
  const zoom = clampLiveVideoScale(liveVideo.scale);
  const sx = (object.flipHorizontal ? -1 : 1) * zoom;
  const sy = (object.flipVertical ? -1 : 1) * zoom;
  const boxStyle: React.CSSProperties = {
    left: frame.x * scale,
    top: frame.y * scale,
    width: w,
    height: h,
    opacity: object.opacity,
    padding: inset || undefined,
    boxSizing: "border-box",
    transform: frame.rotation ? `rotate(${frame.rotation}deg)` : undefined,
  };

  const showToggle = selected && !hideToggle && Math.min(w, h) >= 56;

  return (
    <div className="media-box" style={boxStyle} data-live-video={object.id}>
      {stream ? (
        <div className="live-video-canvas" style={{ borderRadius: radius, background: "transparent" }}>
          <video
            ref={videoRef}
            className="live-video-canvas__video"
            style={{ transform: `scale(${sx}, ${sy})` }}
            autoPlay
            playsInline
            muted
          />
        </div>
      ) : null}
      {showToggle ? (
        <button
          type="button"
          className={`live-video-canvas__toggle${!previewEnabled || !stream ? " live-video-canvas__toggle--off" : ""}`}
          title={
            errorMsg
              ? errorMsg
              : previewEnabled
                ? "Выключить предпросмотр видеотрансляции"
                : "Включить предпросмотр видеотрансляции"
          }
          aria-label={previewEnabled ? "Выключить предпросмотр видеотрансляции" : "Включить предпросмотр видеотрансляции"}
          aria-pressed={previewEnabled}
          onPointerDown={(e) => e.stopPropagation()}
          onClick={(e) => {
            e.stopPropagation();
            togglePreview();
          }}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" fill="none" aria-hidden>
            <rect x="1.5" y="4" width="8.8" height="8" rx="1.6" fill="currentColor" />
            <path d="M11 6.7 14.5 4.8v6.4L11 9.3z" fill="currentColor" />
            {!previewEnabled ? <path d="M2.2 13.8 13.8 2.2" stroke="#ffffff" strokeWidth="1.5" strokeLinecap="round" /> : null}
          </svg>
        </button>
      ) : null}
    </div>
  );
}
