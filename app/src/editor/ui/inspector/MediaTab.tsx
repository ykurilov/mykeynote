// Вкладки «Фильм» и «Аудио» инспектора «Формат» по замеру Keynote 14:
// - «Свойства файла» (значок, имя, «Заменить»)
// - «Управление» (назад / пуск-пауза / вперёд) и «Громкость»
// - Сворачиваемый раздел «Редактирование фильма» / «Редактировать звук»:
//   «Обрезка» (двуручный ползунок + 00:00:00,000) и для видео «Заставка»
// - «Повторять» («Нет» / «Зациклить» / «Зациклить вперед-назад»)
// - «Начинать воспроизведение фильма/звука по нажатию» и «Воспроизвести на нескольких слайдах»
// - «Описание»
import { useEffect, useRef, useState } from "react";

import type { AudioObject } from "../../../bindings/AudioObject";
import type { MediaRepeat } from "../../../bindings/MediaRepeat";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { VideoObject } from "../../../bindings/VideoObject";
import { execute } from "../../actions";
import { mediaStartsOnClick, withMediaStartOnClick } from "../../logic/buildOrder";
import { formatMediaTime, mediaFileLabel, parseMediaTime } from "../../logic/media";
import {
  editMediaObjects,
  replaceMediaFile,
  seekMediaPlayback,
  toggleMediaPlay,
  updateVideoPosterTime,
  useMediaPlayback,
} from "../../mediaActions";
import { Checkbox, Section, Select, Slider } from "../controls";
import { useSelection } from "./common";
import { useMediaInfo } from "./ImageTab";
import "./image-tab.css";
import "./media-tab.css";

type MediaContent = VideoObject | AudioObject;

const REPEAT_OPTIONS: { value: MediaRepeat; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "loop", label: "Зациклить" },
  { value: "loopBackAndForth", label: "Зациклить вперед-назад" },
];

const SEEK_STEP_MS = 2000;
const MIN_TRIM_GAP_MS = 100;

function mediaItems(objects: SlideObject[], kind: "video" | "audio"): SlideObject[] {
  return objects.filter((o) => o.content.type === kind);
}

function contentOf(o: SlideObject | undefined): MediaContent | null {
  if (!o) return null;
  if (o.content.type === "video" || o.content.type === "audio") return o.content;
  return null;
}

function boolState(items: readonly SlideObject[], pick: (c: MediaContent) => boolean): boolean | "mixed" {
  let on = 0;
  for (const o of items) {
    const c = contentOf(o);
    if (c && pick(c)) on++;
  }
  return on === 0 ? false : on === items.length ? true : "mixed";
}

export function MediaTab({ objects, kind }: { objects: SlideObject[]; kind: "video" | "audio" }) {
  const { slide } = useSelection();
  const items = mediaItems(objects, kind);
  const first = items[0];
  const firstContent = contentOf(first);
  const single = items.length === 1 ? first : null;
  const singleContent = contentOf(single ?? undefined);
  const info = useMediaInfo(singleContent?.media);
  const { playingId, paused, currentMs, durationMs: liveDurationMs } = useMediaPlayback();

  if (!first || !firstContent) return null;

  const isVideo = kind === "video";
  const ids = items.map((o) => o.id);
  const allLocked = items.every((o) => o.locked);
  const isPlayingHere = single !== null && playingId === single.id;
  const isPlayingNow = isPlayingHere && !paused;

  const durationMs =
    (singleContent?.durationMs ?? info?.durationMs ?? (isPlayingHere && liveDurationMs > 0 ? liveDurationMs : undefined)) ?? 0;

  const label = single && singleContent
    ? mediaFileLabel(singleContent.fileName, info?.mime, kind)
    : isVideo
      ? `Фильмов: ${items.length}`
      : `Аудиофайлов: ${items.length}`;

  const volPct = Math.round(firstContent.volume * 100);
  const setVolume = (pct: number, final: boolean) => {
    const v = Math.max(0, Math.min(1, Math.round(pct) / 100));
    void editMediaObjects(
      ids,
      "volume",
      (o) =>
        o.content.type === "video" || o.content.type === "audio"
          ? { ...o, content: { ...o.content, volume: v } }
          : o,
      final,
      "Громкость",
    );
  };

  const repeatVal: MediaRepeat | "mixed" = items.every((o) => contentOf(o)?.repeat === firstContent.repeat)
    ? firstContent.repeat
    : "mixed";
  const setRepeat = (repeat: MediaRepeat) =>
    void editMediaObjects(
      ids,
      "repeat",
      (o) =>
        o.content.type === "video" || o.content.type === "audio"
          ? { ...o, content: { ...o.content, repeat } }
          : o,
      true,
      "Повтор",
    );

  const setPlayAcrossSlides = (val: boolean) =>
    void editMediaObjects(
      ids,
      "playAcrossSlides",
      (o) =>
        o.content.type === "video" || o.content.type === "audio"
          ? { ...o, content: { ...o.content, playAcrossSlides: val } }
          : o,
      true,
      "Воспроизвести на нескольких слайдах",
    );

  const startOnClickState: boolean | "mixed" = !slide
    ? true
    : (() => {
        let on = 0;
        for (const o of items) {
          if (mediaStartsOnClick(slide, o.id)) on++;
        }
        return on === 0 ? false : on === items.length ? true : "mixed";
      })();

  const setStartOnClick = (val: boolean) => {
    if (!slide) return;
    void execute({
      type: "setBuilds",
      slide: slide.id,
      builds: withMediaStartOnClick(slide.builds, ids, isVideo, val),
    });
  };

  const trimStartMs = singleContent ? Math.max(0, singleContent.trimStartMs) : 0;
  const trimEndMs = singleContent
    ? singleContent.trimEndMs !== undefined
      ? Math.max(trimStartMs, singleContent.trimEndMs)
      : durationMs
    : 0;

  const setTrim = (nextStart: number | null, nextEnd: number | null | undefined, final: boolean) => {
    if (!single) return;
    void editMediaObjects(
      [single.id],
      "trim",
      (o) => {
        if (o.content.type !== "video" && o.content.type !== "audio") return o;
        const maxMs = o.content.durationMs ?? durationMs;
        const gap = maxMs > MIN_TRIM_GAP_MS ? MIN_TRIM_GAP_MS : 0;
        let s = nextStart !== null ? Math.max(0, Math.round(nextStart)) : o.content.trimStartMs;
        let e =
          nextEnd === null
            ? o.content.trimEndMs
            : nextEnd !== undefined
              ? Math.max(0, Math.round(nextEnd))
              : undefined;
        if (maxMs > 0) {
          if (e !== undefined) {
            e = Math.min(maxMs, e);
            if (s > e - gap) {
              if (nextStart !== null) s = Math.max(0, e - gap);
              else e = Math.min(maxMs, s + gap);
            }
            if (e >= maxMs) e = undefined;
          } else if (s > maxMs - gap) {
            s = Math.max(0, maxMs - gap);
          }
        } else if (e !== undefined && s > e) {
          if (nextStart !== null) s = e;
          else e = s;
        }
        return { ...o, content: { ...o.content, trimStartMs: s, trimEndMs: e } };
      },
      final,
      "Обрезка",
    );
  };

  const stepSeek = (deltaMs: number) => {
    if (!single || !singleContent) return;
    const base = isPlayingHere ? currentMs : trimStartMs;
    const hi = trimEndMs > 0 ? trimEndMs : durationMs || base + Math.max(0, deltaMs);
    const target = Math.max(trimStartMs, Math.min(hi, base + deltaMs));
    seekMediaPlayback(single.id, target);
  };

  const videoContent = single && single.content.type === "video" ? single.content : null;

  return (
    <>
      <Section title="Свойства файла" className="insp-section--image-file">
        <div className="image-file">
          <span className="image-file__name" title={single ? label : undefined}>
            {single ? (
              isVideo ? (
                <svg className="image-file__icon" width="14" height="17" viewBox="0 0 14 17" aria-hidden>
                  <path d="M1.5.5h7l4 4v11a1 1 0 0 1-1 1h-10a1 1 0 0 1-1-1v-14a1 1 0 0 1 1-1z" fill="#a92dbd" stroke="rgba(116,24,132,.35)" />
                  <path d="M8.5.5v4h4" fill="rgba(255,255,255,.32)" />
                  <path d="M5 8v5l4.4-2.5z" fill="#ffffff" />
                </svg>
              ) : (
                <svg className="image-file__icon" width="14" height="17" viewBox="0 0 14 17" aria-hidden>
                  <path d="M1.5.5h7l4 4v11a1 1 0 0 1-1 1h-10a1 1 0 0 1-1-1v-14a1 1 0 0 1 1-1z" fill="#fff" stroke="rgba(0,0,0,.25)" />
                  <path d="M8.5.5v4h4" fill="none" stroke="rgba(0,0,0,.25)" />
                  <path d="M4.5 10h1.6L8 8.4v4.7L6.1 11.5H4.5z" fill="#8e8e93" />
                </svg>
              )
            ) : null}
            {label}
          </span>
          <button
            className="push-btn image-file__replace"
            disabled={!single || single.locked}
            onClick={() => single && void replaceMediaFile(single)}
          >
            Заменить
          </button>
        </div>
      </Section>

      <Section>
        <div className="media-tab__subhead">Управление</div>
        <div className="media-transport">
          <button
            type="button"
            className="media-transport__btn media-transport__btn--side"
            disabled={!single}
            title="Перемотать назад"
            aria-label="Перемотать назад"
            onClick={() => stepSeek(-SEEK_STEP_MS)}
          >
            <svg width="11" height="10" viewBox="0 0 11 10" aria-hidden>
              <path d="M5.5 1.2 1 5l4.5 3.8V1.2zm5 0L6 5l4.5 3.8V1.2z" fill="currentColor" />
            </svg>
          </button>
          <button
            type="button"
            className="media-transport__btn media-transport__btn--play"
            disabled={!single}
            title={isPlayingNow ? "Пауза" : "Воспроизвести"}
            aria-label={isPlayingNow ? "Пауза" : "Воспроизвести"}
            onClick={() => single && toggleMediaPlay(single.id)}
          >
            {isPlayingNow ? (
              <svg width="13" height="13" viewBox="0 0 13 13" aria-hidden>
                <rect x="2.5" y="2" width="3" height="9" rx="0.8" fill="currentColor" />
                <rect x="7.5" y="2" width="3" height="9" rx="0.8" fill="currentColor" />
              </svg>
            ) : (
              <svg width="13" height="13" viewBox="0 0 13 13" aria-hidden>
                <path d="M3.2 1.6v9.8L11.2 6.5z" fill="currentColor" />
              </svg>
            )}
          </button>
          <button
            type="button"
            className="media-transport__btn media-transport__btn--side"
            disabled={!single}
            title="Перемотать вперёд"
            aria-label="Перемотать вперёд"
            onClick={() => stepSeek(SEEK_STEP_MS)}
          >
            <svg width="11" height="10" viewBox="0 0 11 10" aria-hidden>
              <path d="M.5 1.2 5 5 .5 8.8V1.2zm5 0L10 5 5.5 8.8V1.2z" fill="currentColor" />
            </svg>
          </button>
        </div>

        <div className="media-tab__subhead media-tab__subhead--spaced">Громкость</div>
        <div className="media-volume">
          <button
            type="button"
            className="media-volume__icon"
            disabled={allLocked}
            title="Без звука"
            aria-label="Без звука"
            onClick={() => setVolume(0, true)}
          >
            <svg width="12" height="12" viewBox="0 0 12 12" aria-hidden>
              <path d="M1.5 4.4h2.2L6.5 2v8L3.7 7.6H1.5z" fill="currentColor" />
            </svg>
          </button>
          <Slider
            label="Громкость"
            min={0}
            max={100}
            value={volPct}
            disabled={allLocked}
            onChange={(v, final) => setVolume(v, final)}
          />
          <button
            type="button"
            className="media-volume__icon"
            disabled={allLocked}
            title="Максимальная громкость"
            aria-label="Максимальная громкость"
            onClick={() => setVolume(100, true)}
          >
            <svg width="15" height="12" viewBox="0 0 15 12" aria-hidden>
              <path d="M1 4.4h2.2L6 2v8L3.2 7.6H1z" fill="currentColor" />
              <path
                d="M8.3 4a2.8 2.8 0 0 1 0 4M10.2 2.4a5.2 5.2 0 0 1 0 7.2M12.1 1a7.4 7.4 0 0 1 0 10"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.15"
                strokeLinecap="round"
              />
            </svg>
          </button>
        </div>
      </Section>

      {single && singleContent ? (
        <Section title={isVideo ? "Редактирование фильма" : "Редактировать звук"} collapsible startCollapsed={!isVideo}>
          <div className="media-tab__subhead">Обрезка</div>
          <TrimSlider
            durationMs={durationMs}
            startMs={trimStartMs}
            endMs={trimEndMs}
            disabled={single.locked || durationMs <= 0}
            onChange={(s, e, final) => setTrim(s, e, final)}
          />
          <div className="media-trim__times">
            <TimecodeInput
              label="Начало обрезки"
              ms={trimStartMs}
              disabled={single.locked}
              onCommit={(ms) => setTrim(ms, null, true)}
            />
            <TimecodeInput
              label="Конец обрезки"
              ms={trimEndMs}
              align="right"
              disabled={single.locked}
              onCommit={(ms) => setTrim(null, ms, true)}
            />
          </div>

          {videoContent ? (
            <div className="media-poster">
              <div className="media-tab__subhead">Заставка</div>
              <div className="media-poster__row">
                <Slider
                  centered
                  label="Заставка"
                  min={0}
                  max={Math.max(1, durationMs)}
                  value={Math.min(videoContent.posterTimeMs, Math.max(1, durationMs))}
                  disabled={single.locked || durationMs <= 0}
                  onChange={(ms, final) => void updateVideoPosterTime(single, ms, final)}
                />
                <TimecodeInput
                  label="Время заставки"
                  ms={videoContent.posterTimeMs}
                  align="right"
                  disabled={single.locked}
                  onCommit={(ms) =>
                    void updateVideoPosterTime(single, durationMs > 0 ? Math.min(ms, durationMs) : ms, true)
                  }
                />
              </div>
            </div>
          ) : null}
        </Section>
      ) : null}

      <Section>
        <div className="media-tab__subhead">Повторять</div>
        <div className="insp-line">
          <Select<MediaRepeat>
            label="Повторять"
            width="100%"
            value={repeatVal}
            options={REPEAT_OPTIONS}
            disabled={allLocked}
            onChange={setRepeat}
          />
        </div>
        <div className="media-checks">
          <Checkbox
            checked={startOnClickState}
            disabled={allLocked}
            onChange={setStartOnClick}
          >
            {isVideo ? "Начинать воспроизведение фильма по нажатию" : "Начинать воспроизведение звука по нажатию"}
          </Checkbox>
          <Checkbox
            checked={boolState(items, (c) => c.playAcrossSlides)}
            disabled={allLocked}
            onChange={setPlayAcrossSlides}
          >
            {isVideo ? "Воспроизвести фильм на нескольких слайдах" : "Воспроизвести аудио на нескольких слайдах"}
          </Checkbox>
        </div>
      </Section>

      {single && singleContent ? (
        <Section title="Описание" className="insp-section--image-alt">
          <textarea
            className="text-input image-alt"
            aria-label={isVideo ? "Описание фильма" : "Описание аудио"}
            defaultValue={singleContent.description}
            key={single.id}
            rows={3}
            disabled={single.locked}
            onKeyDown={(e) => e.stopPropagation()}
            onBlur={(e) => {
              const val = e.target.value;
              if (val !== singleContent.description) {
                void editMediaObjects(
                  [single.id],
                  "description",
                  (o) =>
                    o.content.type === "video" || o.content.type === "audio"
                      ? { ...o, content: { ...o.content, description: val } }
                      : o,
                  true,
                  isVideo ? "Описание фильма" : "Описание аудио",
                );
              }
            }}
          />
        </Section>
      ) : null}
    </>
  );
}

/** Двуручный ползунок «Обрезка», как в Keynote: две вертикальные ручки-риски на дорожке. */
function TrimSlider({
  durationMs,
  startMs,
  endMs,
  disabled,
  onChange,
}: {
  durationMs: number;
  startMs: number;
  endMs: number;
  disabled: boolean;
  onChange: (startMs: number, endMs: number | undefined, final: boolean) => void;
}) {
  const trackRef = useRef<HTMLDivElement>(null);
  const [drag, setDrag] = useState<{ which: "start" | "end"; s: number; e: number } | null>(null);

  const curStart = drag ? drag.s : startMs;
  const curEnd = drag ? drag.e : endMs;
  const total = Math.max(1, durationMs);
  const leftPct = Math.max(0, Math.min(100, (curStart / total) * 100));
  const rightPct = Math.max(leftPct, Math.min(100, (curEnd / total) * 100));

  const msFromClientX = (clientX: number) => {
    const r = trackRef.current?.getBoundingClientRect();
    if (!r || r.width <= 0) return 0;
    const ratio = Math.max(0, Math.min(1, (clientX - r.left) / r.width));
    return Math.round(ratio * durationMs);
  };

  const begin = (which: "start" | "end") => (e: React.PointerEvent<HTMLButtonElement>) => {
    if (disabled) return;
    e.preventDefault();
    e.currentTarget.setPointerCapture(e.pointerId);
    setDrag({ which, s: startMs, e: endMs });
  };

  const move = (e: React.PointerEvent<HTMLButtonElement>) => {
    if (!drag || disabled) return;
    const v = msFromClientX(e.clientX);
    const gap = durationMs > MIN_TRIM_GAP_MS ? MIN_TRIM_GAP_MS : 0;
    const next =
      drag.which === "start"
        ? { ...drag, s: Math.max(0, Math.min(v, drag.e - gap)) }
        : { ...drag, e: Math.min(durationMs, Math.max(v, drag.s + gap)) };
    setDrag(next);
    onChange(next.s, next.e >= durationMs ? undefined : next.e, false);
  };

  const finish = () => {
    if (!drag) return;
    const done = drag;
    setDrag(null);
    onChange(done.s, done.e >= durationMs ? undefined : done.e, true);
  };

  return (
    <div className="media-trim" ref={trackRef}>
      <div className="media-trim__track" />
      <div className="media-trim__active" style={{ left: `${leftPct}%`, width: `${Math.max(0, rightPct - leftPct)}%` }} />
      <button
        type="button"
        className="media-trim__handle"
        style={{ left: `${leftPct}%` }}
        disabled={disabled}
        aria-label="Ползунок начала обрезки"
        onPointerDown={begin("start")}
        onPointerMove={move}
        onPointerUp={finish}
        onPointerCancel={finish}
      />
      <button
        type="button"
        className="media-trim__handle"
        style={{ left: `${rightPct}%` }}
        disabled={disabled}
        aria-label="Ползунок конца обрезки"
        onPointerDown={begin("end")}
        onPointerMove={move}
        onPointerUp={finish}
        onPointerCancel={finish}
      />
    </div>
  );
}

/** Поле таймкода `00:00:00,000` (поддерживает редактирование по Enter или blur). */
function TimecodeInput({
  label,
  ms,
  align = "left",
  disabled,
  onCommit,
}: {
  label: string;
  ms: number;
  align?: "left" | "right";
  disabled: boolean;
  onCommit: (ms: number) => void;
}) {
  const formatted = formatMediaTime(ms);
  const [text, setText] = useState(formatted);
  const focused = useRef(false);

  useEffect(() => {
    if (!focused.current) setText(formatted);
  }, [formatted]);

  const commit = () => {
    const parsed = parseMediaTime(text);
    if (parsed !== null && parsed !== ms) {
      onCommit(parsed);
      setText(formatMediaTime(parsed));
    } else {
      setText(formatted);
    }
  };

  return (
    <input
      type="text"
      className={`media-time-input ${align === "right" ? "media-time-input--right" : ""}`}
      aria-label={label}
      value={text}
      disabled={disabled}
      onFocus={() => {
        focused.current = true;
      }}
      onChange={(e) => setText(e.target.value)}
      onKeyDown={(e) => {
        e.stopPropagation();
        if (e.key === "Enter") {
          e.currentTarget.blur();
        } else if (e.key === "Escape") {
          setText(formatted);
          e.currentTarget.blur();
        }
      }}
      onBlur={() => {
        focused.current = false;
        commit();
      }}
    />
  );
}
