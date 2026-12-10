// Плавающее окно «Порядок»: все сборки слайда списком, перетаскиванием меняется порядок,
// у выбранной — «Начало» (по щелчку / после сборки N / с N) и задержка.
import { useEffect, useRef, useState, type KeyboardEvent as ReactKeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { createPortal } from "react-dom";
import { create } from "zustand";

import type { Build } from "../../../bindings/Build";
import type { Slide } from "../../../bindings/Slide";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { TextContent } from "../../../bindings/TextContent";
import { useDocument } from "../../../core/store";
import { execute, previewBuilds } from "../../actions";
import { useEditor } from "../../editorState";
import { effectName, moveBuild, startChoices, startOf, withStart, type StartChoice } from "../../logic/buildOrder";
import { editGallery } from "../../galleryActions";
import { deleteBuildRow, galleryRowOfShownFrame, galleryStepIndexOf, isGalleryStepBuild, setGalleryCurrent } from "../../logic/gallery";
import { mediaUrl } from "../../logic/mediaUrl";
import { buildOrderName, objectKind } from "../../logic/objectList";
import { docColorCss } from "../../logic/docColor";
import { shapeSvgPath } from "../../logic/shapePath";
import { toggleMediaPlay } from "../../mediaActions";
import { NumberField, Select } from "../controls";
import { useAnimatePhase } from "./animatePhase";
import { useSelection } from "./common";
import "./slide-animate-document.css";
import { isMediaPlaybackEffect, paragraphSteps } from "../../../show/schedule";

export const useBuildOrderWindow = create<{
  open: boolean;
  setOpen: (open: boolean) => void;
  pickedBuildId: string | null;
  setPickedBuildId: (id: string | null) => void;
}>((set) => ({
  open: false,
  setOpen: (open) => set({ open }),
  pickedBuildId: null,
  setPickedBuildId: (pickedBuildId) => set({ pickedBuildId }),
}));

/** Кнопка внизу инспектора Анимации. */
export function BuildOrderButton() {
  const open = useBuildOrderWindow((s) => s.open);
  const setOpen = useBuildOrderWindow((s) => s.setOpen);
  return (
    <div className="inspector__footer">
      <button className="push-btn push-btn--footer build-order-button" aria-pressed={open} onClick={() => setOpen(!open)}>
        Порядок
      </button>
    </div>
  );
}

function objectTitle(slide: Slide, build: Build): string {
  const o = slide.objects.find((x) => x.id === build.object);
  if (!o) return "Объект";
  if (o.name) return o.name;
  const c = o.content;
  if (c.type === "video") {
    const label = c.description.trim() || c.fileName;
    return label ? clip(label) : "Фильм";
  }
  if (c.type === "webVideo") {
    const label = c.description.trim() || c.title || c.url;
    return label ? clip(label) : "Видео из интернета";
  }
  if (c.type === "liveVideo") {
    const label = (c.description ?? "").trim() || c.sourceName;
    return label ? clip(label) : "Видеотрансляция";
  }
  if (c.type === "audio") {
    const label = c.description.trim() || c.fileName;
    return label ? clip(label) : "Аудио";
  }
  if (c.type === "gallery" && build.phase === "action") {
    const k = galleryStepIndexOf(slide.builds, build);
    return clip(c.images[k]?.fileName?.trim() || `Изображение ${k + 1}`);
  }
  return clip(buildOrderName(o).replace(/\s+/g, " ").trim());
}

const clip = (t: string) => (t.length > 28 ? `${t.slice(0, 28)}…` : t);

/** Строки окна для одной сборки. Текст «По пункту» Keynote показывает пунктами:
 *  у каждого шага (пункта с подпунктами в режиме групп) своя строка и свой номер. */
function rowTitles(slide: Slide, build: Build): string[] {
  const o = slide.objects.find((x) => x.id === build.object);
  if (o && !o.name && o.content.type === "text") {
    const paragraphs = o.content.text.body.paragraphs;
    const steps = paragraphSteps(build, o);
    if (steps.length > 1) return steps.map((step) => clip(paragraphs[step[0]].runs.map((r) => r.text).join("").trim()));
  }
  return [objectTitle(slide, build)];
}


const THUMB_W = 20;
const THUMB_H = 20;

/** Миниатюра объекта в строке окна, как у Keynote 14: фигура — своей формой и заливкой, картинка и заставка
 *  фильма — сами собой, надпись — значок текста, аудио — динамик. */
function BuildObjectIcon({ doc, object }: { doc: string | null; object: SlideObject | undefined }) {
  const c = object?.content;
  if (c?.type === "audio") {
    return (
      <span className="build-order__icon build-order__icon--media" aria-hidden>
        <svg width="14" height="12" viewBox="0 0 14 12" fill="none">
          <path d="M1.5 4.2h2.3L7 1.6v8.8L3.8 7.8H1.5V4.2Z" stroke="currentColor" strokeWidth="1.15" strokeLinejoin="round" />
          <path d="M9.1 4a2.6 2.6 0 0 1 0 4M11 2.4a4.8 4.8 0 0 1 0 7.2" stroke="currentColor" strokeWidth="1.15" strokeLinecap="round" />
        </svg>
      </span>
    );
  }
  const picture =
    c?.type === "video"
      ? c.poster
      : c?.type === "image"
        ? c.media
        : c?.type === "gallery"
          ? // У галереи в строках всегда первый кадр, какой бы ни был виден (замер Keynote 14.5).
            (c.images[0]?.media ?? null)
          : null;
  if (doc && picture) {
    return (
      <span className="build-order__icon build-order__icon--thumb" aria-hidden>
        <img src={mediaUrl(doc, picture)} alt="" />
      </span>
    );
  }
  if (c?.type === "video") {
    return (
      <span className="build-order__icon build-order__icon--media" aria-hidden>
        <svg width="16" height="11" viewBox="0 0 16 11" fill="none">
          <rect x="0.75" y="1" width="14.5" height="9" rx="1.5" stroke="currentColor" strokeWidth="1.2" />
          <path d="M6.5 3.5 10.3 5.5l-3.8 2V3.5Z" fill="currentColor" />
        </svg>
      </span>
    );
  }
  if (c?.type === "text") {
    return (
      <span className="build-order__icon build-order__icon--text" aria-hidden>
        <svg width="16" height="12" viewBox="0 0 16 12" fill="none">
          <rect x="0.6" y="0.6" width="14.8" height="10.8" rx="1" stroke="currentColor" strokeWidth="0.9" strokeDasharray="1.6 1.2" />
          <path d="M5.2 9 8 2.6 10.8 9M6.3 6.8h3.4" stroke="currentColor" strokeWidth="1.1" strokeLinejoin="round" />
        </svg>
      </span>
    );
  }
  if (object && c?.type === "shape") {
    const { width, height } = object.frame;
    if (objectKind(object) === "line") {
      return (
        <span className="build-order__icon build-order__icon--shape" aria-hidden>
          <svg width={THUMB_W} height={THUMB_H} viewBox={`0 0 ${THUMB_W} ${THUMB_H}`}>
            <path d={`M2 ${THUMB_H - 2}L${THUMB_W - 2} 2`} stroke="currentColor" strokeWidth="1.2" />
          </svg>
        </span>
      );
    }
    const scale = Math.min(THUMB_W / Math.max(width, 1), THUMB_H / Math.max(height, 1));
    const [w, h] = [width * scale, height * scale];
    const label = shapeThumbText(c.text);
    const fill = c.fill.type === "solid" ? docColorCss(c.fill.color) : c.fill.type === "linearGradient" || c.fill.type === "radialGradient" ? docColorCss(c.fill.stops[0]?.color ?? "#ffffff") : "none";
    return (
      <span className="build-order__icon build-order__icon--shape" aria-hidden>
        <svg width={THUMB_W} height={THUMB_H} viewBox={`0 0 ${THUMB_W} ${THUMB_H}`}>
          <path
            transform={`translate(${(THUMB_W - w) / 2} ${(THUMB_H - h) / 2})`}
            d={shapeSvgPath(c.geometry, w, h)}
            fill={fill}
            stroke={fill === "none" || c.stroke ? "currentColor" : "none"}
            strokeWidth="0.8"
          />
          {label && (
            <text x={THUMB_W / 2} y={THUMB_H / 2} fontSize="5.5" fontWeight="600" textAnchor="middle" dominantBaseline="central" fill={label.color ?? (fill === "none" ? "currentColor" : "#fff")}>
              {label.text}
            </text>
          )}
        </svg>
      </span>
    );
  }
  return <span className="build-order__icon" aria-hidden />;
}

/** Текст фигуры в миниатюре, как у Keynote: первая строка и цвет первого фрагмента. */
function shapeThumbText(t: TextContent | undefined): { text: string; color?: string } | null {
  for (const p of t?.body.paragraphs ?? []) {
    const text = p.runs.map((r) => r.text).join("").trim();
    if (!text) continue;
    const color = p.runs.find((r) => r.style?.color)?.style?.color;
    return { text: text.length > 8 ? `${text.slice(0, 8)}…` : text, color: color ? docColorCss(color) : undefined };
  }
  return null;
}

export function BuildOrderWindow() {
  const open = useBuildOrderWindow((s) => s.open);
  const setOpen = useBuildOrderWindow((s) => s.setOpen);
  const picked = useBuildOrderWindow((s) => s.pickedBuildId);
  const setPicked = useBuildOrderWindow((s) => s.setPickedBuildId);
  const doc = useDocument((s) => s.doc);
  const { slide, objects } = useSelection();
  const [at, setAt] = useState(() => ({ x: Math.max(40, window.innerWidth - 271 - 330), y: 120 }));
  const [dragFrom, setDragFrom] = useState<number | null>(null);
  const [dropOn, setDropOn] = useState<number | null>(null);
  const pickingObject = useRef<string | null>(null);
  const selectionKey = objects.map((o) => o.id).join(",");
  useEffect(() => {
    if (pickingObject.current && selectionKey === pickingObject.current) {
      pickingObject.current = null;
      return;
    }
    pickingObject.current = null;
    setPicked(null);
  }, [slide?.id, selectionKey, setPicked]);
  if (!open || !slide) return null;

  const builds = slide.builds;
  const save = (next: Build[]) => void execute({ type: "setBuilds", slide: slide.id, builds: next });
  const objectOf = (b: Build) => slide.objects.find((o) => o.id === b.object);
  // Строка кадра галереи выделена, пока виден её кадр (Keynote 14.5): щелчок по строке листает
  // галерею к этому кадру, стрелки на холсте переводят выделение; на последнем кадре строки нет.
  const galleryRow = (b: Build) => {
    const o = objectOf(b);
    return o && isGalleryStepBuild(b, o) ? galleryRowOfShownFrame(builds, o) : b;
  };
  // Пока строку не выбрали руками, активна первая сборка выделенного объекта (так делает Keynote).
  const pickedBuild = picked ? builds.find((b) => b.id === picked) : undefined;
  const firstOfSelection = builds.find((b) => objects.some((o) => o.id === b.object));
  const base = pickedBuild ?? firstOfSelection;
  const selected = base ? galleryRow(base) : null;
  const selectedIndex = selected ? builds.indexOf(selected) : -1;
  // Как в Keynote 14.5: при выборе строки подсвечиваются все строки сборок того же объекта (Начать + Остановить);
  // из строк кадров галереи — только строка видимого кадра.
  const activeObjectIds = new Set<string>(selected ? [selected.object] : objects.map((o) => o.id));
  const isRowHighlighted = (b: Build) =>
    isGalleryStepBuild(b, objectOf(b)) ? b.id === selected?.id : activeObjectIds.has(b.object);
  const change = (patch: (b: Build) => Build) => {
    if (selected) save(builds.map((b) => (b.id === selected.id ? patch(b) : b)));
  };
  const rows = builds.flatMap((b, i) => rowTitles(slide, b).map((title, k) => ({ b, i, k, title })));

  const previewCurrent = () => {
    if (builds.length === 0) return;
    if (selected) {
      if (isMediaPlaybackEffect(selected.effect)) {
        toggleMediaPlay(selected.object);
        return;
      }
      previewBuilds(slide.id, [selected.id]);
      return;
    }
    const visualIds = builds.filter((b) => !isMediaPlaybackEffect(b.effect)).map((b) => b.id);
    if (visualIds.length > 0) {
      previewBuilds(slide.id, visualIds);
    } else {
      toggleMediaPlay(builds[0].object);
    }
  };

  const selectRow = (b: Build) => {
    setPicked(b.id);
    if (objects.length !== 1 || objects[0].id !== b.object) {
      pickingObject.current = b.object;
      useEditor.getState().selectObjects([b.object]);
    }
    const o = objectOf(b);
    if (o && isGalleryStepBuild(b, o) && galleryRowOfShownFrame(builds, o)?.id !== b.id) {
      const k = galleryStepIndexOf(builds, b);
      void editGallery(o.id, (x) => setGalleryCurrent(x, k), "Показать изображение");
    }
  };

  // Delete в окне «Порядок» убирает выделенную строку; строка кадра галереи — всё её действие (Keynote 14.5).
  const deleteSelectedRow = (e: ReactKeyboardEvent<HTMLDivElement>) => {
    if ((e.key !== "Backspace" && e.key !== "Delete") || e.metaKey || e.ctrlKey) return;
    if ((e.target as HTMLElement).closest("input, textarea, select, [contenteditable]")) return;
    e.preventDefault();
    e.stopPropagation();
    if (!selected) return;
    const next = deleteBuildRow(slide, selected.id);
    if (!next) return;
    setPicked(null);
    // После удаления действия галереи Keynote 14.5 открывает вкладку «Сборка».
    if (next.object) useAnimatePhase.getState().setPhase("in");
    void execute({
      type: "batch",
      label: "Удалить анимацию",
      commands: [
        ...(next.object ? [{ type: "updateObjects" as const, slide: slide.id, objects: [next.object] }] : []),
        { type: "setBuilds" as const, slide: slide.id, builds: next.builds },
      ],
    });
  };

  const dragWindow = (e: ReactPointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    const start = { x: e.clientX - at.x, y: e.clientY - at.y };
    const move = (m: PointerEvent) => setAt({ x: m.clientX - start.x, y: Math.max(0, m.clientY - start.y) });
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };

  return createPortal(
    <div className="build-order" role="dialog" aria-label="Порядок" tabIndex={-1} onKeyDown={deleteSelectedRow} style={{ left: at.x, top: at.y }}>
      <div className="build-order__head" onPointerDown={dragWindow}>
        <span className="build-order__lights">
          <button className="build-order__light build-order__light--close" aria-label="Закрыть" onClick={() => setOpen(false)} />
          <span className="build-order__light" aria-hidden />
          <span className="build-order__light" aria-hidden />
        </span>
        <span className="build-order__title">Порядок</span>
      </div>
      {builds.length === 0 ? (
        <div className="build-order__empty">
          <svg className="build-order__empty-icon" width="112" height="96" viewBox="0 0 112 96" aria-hidden>
            <path d="M8 48 44 12a8 8 0 0 1 11.3 0L91 48 55.3 84a8 8 0 0 1-11.3 0Z" fill="currentColor" />
            <path d="M68 12 104 48 68 84" fill="none" stroke="currentColor" strokeWidth="12" strokeLinejoin="round" />
          </svg>
          <p>Нет эффектов анимации</p>
        </div>
      ) : (
        <ol className="build-order__list">
          {rows.map(({ b, i, k, title }, step) => {
            const chained = step > 0 && k === 0 && b.trigger.type !== "onClick";
            const nextChained = step + 1 < rows.length && rows[step + 1].k === 0 && rows[step + 1].b.trigger.type !== "onClick";
            return (
            <li
              key={`${b.id}:${k}`}
              draggable
              aria-label={`Сборка ${step + 1}: ${title}`}
              className={`build-order__row ${isRowHighlighted(b) ? "build-order__row--on" : ""} ${chained ? "build-order__row--chained" : ""} ${nextChained ? "build-order__row--has-next" : ""} ${dropOn === i && dragFrom !== i ? "build-order__row--drop" : ""}`}
              onClick={(e) => {
                (e.currentTarget.closest(".build-order") as HTMLElement | null)?.focus();
                selectRow(b);
              }}
              onDragStart={(e) => {
                setDragFrom(i);
                e.dataTransfer.effectAllowed = "move";
              }}
              onDragOver={(e) => {
                e.preventDefault();
                setDropOn(i);
              }}
              onDrop={(e) => {
                e.preventDefault();
                if (dragFrom !== null) save(moveBuild(builds, dragFrom, i));
                setDragFrom(null);
                setDropOn(null);
              }}
              onDragEnd={() => {
                setDragFrom(null);
                setDropOn(null);
              }}
            >
              <span className="build-order__num">{step + 1}</span>
              <span className="build-order__item">
                <BuildObjectIcon doc={doc} object={slide.objects.find((x) => x.id === b.object)} />
                <span className="build-order__name">{title}</span>
                <span className="build-order__effect">
                  {effectName(b)}
                  {b.phase === "out" && !isMediaPlaybackEffect(b.effect) ? " (разборка)" : ""}
                </span>
              </span>
            </li>
            );
          })}
        </ol>
      )}
      <div className="build-order__details">
        <div className="build-order__field">
          <span className="build-order__label">Начало</span>
          <Select<StartChoice>
            label="Начало сборки"
            width={150}
            value={selected ? startOf(selected) : "mixed"}
            mixedLabel=""
            disabled={!selected}
            options={startChoices(Math.max(selectedIndex, 0))}
            onChange={(v) => change((b) => withStart(b, v))}
          />
        </div>
        <div className="build-order__field">
          <span className="build-order__label">Задержка</span>
          <NumberField
            label="Задержка сборки"
            value={!selected ? "mixed" : selected.trigger.type === "afterPrevious" ? selected.trigger.delayMs / 1000 : 0}
            min={0}
            max={60}
            step={0.1}
            suffix="с"
            width={78}
            disabled={selected?.trigger.type !== "afterPrevious"}
            onCommit={(s) => change((b) => ({ ...b, trigger: { type: "afterPrevious", delayMs: Math.round(s * 1000) } }))}
          />
        </div>
      </div>
      <div className="build-order__preview">
        <button
          type="button"
          className="push-btn build-order__preview-btn"
          disabled={builds.length === 0}
          onClick={previewCurrent}
        >
          <span>Просмотреть</span>
          <svg width="7" height="9" viewBox="0 0 7 9" aria-hidden>
            <path d="M1 1.2 6.2 4.5 1 7.8Z" fill="currentColor" />
          </svg>
        </button>
      </div>
    </div>,
    document.body,
  );
}
