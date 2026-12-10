// Комментарии на холсте, как у Keynote 14.5 (замеры s22, s27, s6):
// 1) Объектный комментарий: жёлтый квадратик 14 пт у левого верхнего угла объекта и жёлтая линия
//    вдоль его левого края видны всегда; щелчок открывает белую заметку (слева или справа, если
//    слева нет места — со стрелкой к середине края объекта), автор золотистый #b79a3d, время серое;
//    при просмотре внизу «Удалить» и стрелки ‹ ›, при создании или правке — «Удалить» и «Готово».
// 2) Комментарий к самому слайду: жёлтый стикер 450×262.5 в координатах слайда виден всегда
//    по центру своей точки; при щелчке (режим правки) внизу появляются золотистые «Удалить» и ‹ ›.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";

import type { Slide } from "../../bindings/Slide";
import type { SlideComment } from "../../bindings/SlideComment";
import { useDocument } from "../../core/store";
import { closeComment, deleteComment, openNeighbourComment, setCommentText } from "../commentActions";
import { useEditor } from "../editorState";
import { findObject } from "../logic/arrange";
import { authorColor, commentAnchor, commentTime, commentTint } from "../logic/comments";
import "./comments.css";

/** Сторона квадратика и размер белой объектной заметки — в точках экрана, от масштаба не зависят. */
const MARKER = 14;
const NOTE_W = 266;
const NOTE_H = 156;
/** Размер свободного стикера Keynote в координатах слайда 1920×1080 (замер Keynote 14.5). */
const SLIDE_NOTE_W = 450;
const SLIDE_NOTE_H = 262.5;

export function CommentLayer({ slide, scale }: { slide: Slide; scale: number }) {
  const hidden = useDocument((s) => s.documentPresentation?.view.commentsHidden ?? false);
  const open = useEditor((s) => s.openComment);
  const colors = useDocument((s) => s.documentPresentation?.commentColors);
  if (hidden || !slide.comments?.length) return null;
  return (
    <>
      {slide.comments.map((c) => {
        const at = commentAnchor(c, slide.objects);
        const x = at.x * scale;
        const y = at.y * scale;
        const h = at.height * scale;
        const tint = commentTint(authorColor(colors, c.author)) as React.CSSProperties;
        // Свободный жёлтый стикер слайда виден всегда (как в Keynote 14.5); щелчок включает правку.
        if (!c.object) {
          const editing = open === c.id;
          // Края — на целых пикселях: тогда серая линия края в 1 px резкая, как у Keynote, а не делится на два.
          const left = Math.round(x - (SLIDE_NOTE_W * scale) / 2);
          const top = Math.round(y - (SLIDE_NOTE_H * scale) / 2);
          return (
            <SlideSticky
              key={c.id}
              slide={slide.id}
              comment={c}
              editing={editing}
              style={
                {
                  left,
                  top,
                  width: Math.round(x + (SLIDE_NOTE_W * scale) / 2) - left,
                  height: Math.round(y + (SLIDE_NOTE_H * scale) / 2) - top,
                  "--s": String(scale),
                  ...tint,
                } as React.CSSProperties
              }
            />
          );
        }
        const objW = (findObject(slide.objects, c.object)?.frame.width ?? 0) * scale;
        const flipRight = objW > 0 && x < NOTE_W + 24;
        const noteStyle: React.CSSProperties = flipRight
          ? { ...tint, left: x + objW + 12, top: y + h / 2 - NOTE_H / 2 }
          : { ...tint, left: x - MARKER, top: y + h / 2 - NOTE_H / 2 };
        return (
          <div key={c.id}>
            {h > 0 ? <div className="comment-edge" style={{ ...tint, left: x - 1, top: y, height: h }} /> : null}
            <button
              type="button"
              className="comment-marker"
              style={{ ...tint, left: x - MARKER, top: y }}
              title={c.text}
              aria-label={`Комментарий: ${c.text}`}
              onPointerDown={(e) => e.stopPropagation()}
              onClick={() => useEditor.setState({ openComment: open === c.id ? null : c.id })}
            />
            {open === c.id ? (
              <ObjectCommentNote slide={slide.id} comment={c} style={noteStyle} flipRight={flipRight} />
            ) : null}
          </div>
        );
      })}
    </>
  );
}

/** Свободный жёлтый стикер слайда: всегда виден; в режиме правки показывает «Удалить» и стрелки ‹ ›. */
function SlideSticky({
  slide,
  comment,
  editing,
  style,
}: {
  slide: string;
  comment: SlideComment;
  editing: boolean;
  style: React.CSSProperties;
}) {
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  useEffect(() => {
    if (!editing) return;
    const el = field.current;
    if (el) {
      el.focus();
      el.setSelectionRange(el.value.length, el.value.length);
    }
    const away = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) void closeComment(slide, comment.id);
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  }, [editing, slide, comment.id]);

  return (
    <div
      ref={box}
      className={editing ? "comment-note comment-note--slide comment-note--editing" : "comment-note comment-note--slide"}
      style={style}
      onPointerDown={(e) => {
        e.stopPropagation();
        if (!editing) useEditor.setState({ openComment: comment.id });
      }}
      role="dialog"
      aria-label={`Комментарий: ${comment.text}`}
    >
      <div className="comment-note__head">
        <span className="comment-note__author">{comment.author}</span>
        <CommentTime created={comment.created} />
      </div>
      {editing ? (
        <textarea
          ref={field}
          className="comment-note__text"
          autoFocus
          defaultValue={comment.text}
          onChange={(e) => void setCommentText(slide, comment.id, e.target.value)}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.key === "Escape") void closeComment(slide, comment.id);
          }}
        />
      ) : (
        <div className="comment-note__text comment-note__text--view">{comment.text}</div>
      )}
      {editing ? (
        <div className="comment-note__footer">
          <button type="button" className="comment-note__delete" onClick={() => void deleteComment(slide, comment.id)}>
            Удалить
          </button>
          <span className="comment-note__pager">
            <button type="button" aria-label="Предыдущий комментарий" onClick={() => void openNeighbourComment(slide, comment.id, -1)}>
              ‹
            </button>
            <button type="button" aria-label="Следующий комментарий" onClick={() => void openNeighbourComment(slide, comment.id, 1)}>
              ›
            </button>
          </span>
        </div>
      ) : null}
    </div>
  );
}

/** Белая заметка объектного комментария: при чтении «Удалить» и ‹ ›, при создании/правке — «Удалить» и «Готово». */
function ObjectCommentNote({
  slide,
  comment,
  style,
  flipRight,
}: {
  slide: string;
  comment: SlideComment;
  style: React.CSSProperties;
  flipRight: boolean;
}) {
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const [dirty, setDirty] = useState(() => !comment.text);

  useEffect(() => {
    setDirty(!comment.text);
  }, [comment.id]);

  useEffect(() => {
    const el = field.current;
    if (el && !comment.text) {
      el.focus();
      el.setSelectionRange(el.value.length, el.value.length);
    }
    const away = (e: PointerEvent) => {
      if (!box.current?.contains(e.target as Node)) void closeComment(slide, comment.id);
    };
    document.addEventListener("pointerdown", away, true);
    return () => document.removeEventListener("pointerdown", away, true);
  }, [slide, comment.id]);

  const showDone = dirty || !comment.text;

  return (
    <div
      ref={box}
      className={flipRight ? "comment-note comment-note--right" : "comment-note"}
      style={style}
      onPointerDown={(e) => e.stopPropagation()}
      role="dialog"
      aria-label="Комментарий"
    >
      <div className="comment-note__head">
        <span className="comment-note__author">{comment.author}</span>
        <CommentTime created={comment.created} />
      </div>
      <textarea
        ref={field}
        className="comment-note__text"
        defaultValue={comment.text}
        onChange={(e) => {
          setDirty(true);
          void setCommentText(slide, comment.id, e.target.value);
        }}
        onKeyDown={(e) => {
          e.stopPropagation();
          if (e.key === "Escape") void closeComment(slide, comment.id);
        }}
      />
      <div className="comment-note__footer">
        <button type="button" className="comment-note__delete" onClick={() => void deleteComment(slide, comment.id)}>
          Удалить
        </button>
        {showDone ? (
          <button type="button" className="comment-note__done" disabled={!comment.text} onClick={() => void closeComment(slide, comment.id)}>
            Готово
          </button>
        ) : (
          <span className="comment-note__pager">
            <button type="button" aria-label="Предыдущий комментарий" onClick={() => void openNeighbourComment(slide, comment.id, -1)}>
              ‹
            </button>
            <button type="button" aria-label="Следующий комментарий" onClick={() => void openNeighbourComment(slide, comment.id, 1)}>
              ›
            </button>
          </span>
        )}
      </div>
    </div>
  );
}

/** Часы подписей времени: одни на все стикеры, тикают раз в 15 с, пока есть хоть одна подпись. */
const clock = { now: Date.now(), listeners: new Set<() => void>(), timer: 0 as ReturnType<typeof setInterval> | 0 };
function subscribeClock(listener: () => void): () => void {
  clock.listeners.add(listener);
  if (!clock.timer) {
    clock.now = Date.now();
    clock.timer = setInterval(() => {
      clock.now = Date.now();
      clock.listeners.forEach((l) => l());
    }, 15_000);
  }
  return () => {
    clock.listeners.delete(listener);
    if (!clock.listeners.size && clock.timer) {
      clearInterval(clock.timer);
      clock.timer = 0;
    }
  };
}

/** Подпись времени комментария; как у Keynote 14, сама сменяется на месте («Только что» → «1 мин назад»). */
function CommentTime({ created }: { created: string }) {
  const now = useSyncExternalStore(subscribeClock, () => clock.now);
  return <span className="comment-note__time">{commentTime(created, Math.max(now, Date.now()))}</span>;
}
