// Режимы картинки на холсте, как в Keynote. «Редактировать маску»: картинка
// видна целиком, часть за маской — бледной; картинку двигают и тянут за углы,
// рамку маски тянут её ручками, ползунок под объектом меняет масштаб.
// «Мгновенная альфа»: щелчок или протяжка по картинке убирает цвет
// (с Option — по всей картинке). Готово, Return и Esc заканчивают режим.
import { useEffect, useRef, useState } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import {
  alphaPointerDown,
  alphaPointerMove,
  alphaPointerUp,
  editImages,
  finishImageMode,
  removeBackground,
  resetInstantAlpha,
  undoBackgroundRemoval,
  setMaskImageRect,
  useImageMode,
  setMaskScale,
} from "../imageActions";
import { center, frameBounds, handlePoints, HANDLES, type Handle, type Point } from "../logic/geometry";
import { imageScaleInMask, MAX_MASK_SCALE, maskImageRect, type Rect } from "../logic/imageEdit";
import { handleBox } from "../logic/selectionMarks";
import { shapeSvgPath } from "../logic/shapePath";
import { controlDiameter, dragShapeControl, shapeControls, type ShapeControlId } from "../logic/shapeControls";
import { maskResized, movedImageRect, pointInObject, resizedImageRect, unflipPoint, type ImageCorner } from "../logic/imageModeCanvas";

/** Ручки режима картинки у Keynote мельче обычных: тёмный квадрат в 5 точек со светлой каймой (замер k41). */
const IMAGE_MODE_HANDLE_PX = 5;
const HANDLE_HIT_PX = 12;
/** Высота полосы режима с подсказкой в три строки (около 79 точек) и запасом. */
const BAR_ROOM = 90;
const CORNERS: ImageCorner[] = ["nw", "ne", "sw", "se"];
/** Картинка без поворота и отражения рамки: в слое режима они уже сняты (`transform`, `unflipPoint`). */
const flatFrame = (o: SlideObject): SlideObject => ({ ...o, frame: { ...o.frame, rotation: 0 }, flipHorizontal: false, flipVertical: false });
/** Подсказки полосы Мгновенной альфы — тексты и переносы строк Keynote 14.5 (сверка k57; «удален» — как у Keynote). */
const ALPHA_HINT_LINES = ["Нажмите цвета или выберите их перетягиванием,", "чтобы сделать их прозрачными."];
const BACKGROUND_REMOVED_HINT_LINES = ["Фон удален. Нажмите цвета или выберите их", "перетягиванием, чтобы также сделать их", "прозрачными."];
export const ALPHA_HINT = ALPHA_HINT_LINES.join(" ");
export const BACKGROUND_REMOVED_HINT = BACKGROUND_REMOVED_HINT_LINES.join(" ");

type Drag =
  | { kind: "move" | "corner" | "mask" | "maskShape"; start: Point; object: SlideObject; corner?: ImageCorner; handle?: Handle; control?: ShapeControlId; last: Point }
  | { kind: "alpha"; screen: { x: number; y: number } };

/** Адрес картинки документа для окна (протокол `mkmedia`). */
const mediaUrl = (doc: string, media: string) => `mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(media)}`;

export function ImageModeLayer({
  object,
  kind,
  scale,
  width,
  height,
  toSlide,
}: {
  object: SlideObject;
  kind: "mask" | "instantAlpha";
  scale: number;
  width: number;
  height: number;
  toSlide: (e: { clientX: number; clientY: number }) => Point;
}) {
  const doc = useDocument((s) => s.doc);
  const canRemoveBackground = useImageMode((s) => s.backgroundRemoval !== false);
  const drag = useRef<Drag | null>(null);
  // Как у Keynote: на плашке выбирают, что правится — картинка (её углы) или маска (её ручки).
  const [part, setPart] = useState<"image" | "mask">("mask");

  // Return и Esc — «Готово», как в Keynote; до остальных сочетаний редактора не доходят.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape" && e.key !== "Enter") return;
      if ((e.target as HTMLElement | null)?.closest?.("input, textarea, [contenteditable='true']") && !(e.target as HTMLElement).closest(".image-mode")) return;
      e.preventDefault();
      e.stopPropagation();
      finishImageMode();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, []);

  if (object.content.type !== "image") return null;
  const img = object.content;
  const f = object.frame;
  const flipH = !!object.flipHorizontal;
  const flipV = !!object.flipVertical;
  const c = center(f);
  const s = (v: number) => v * scale;
  const transform = [
    f.rotation ? `rotate(${f.rotation} ${s(c.x)} ${s(c.y)})` : "",
    flipH || flipV ? `translate(${s(c.x)} ${s(c.y)}) scale(${flipH ? -1 : 1} ${flipV ? -1 : 1}) translate(${-s(c.x)} ${-s(c.y)})` : "",
  ].join(" ");
  const imageRect = maskImageRect(f, img.crop);
  const point = (e: React.PointerEvent) => unflipPoint(f, flipH, flipV, toSlide(e));

  const begin = (e: React.PointerEvent, d: Drag) => {
    e.stopPropagation();
    e.preventDefault();
    try {
      (e.target as Element).setPointerCapture(e.pointerId);
    } catch {
      // Указатель уже отпущен — протяжка всё равно дойдёт до слоя.
    }
    drag.current = d;
  };

  const apply = (d: Extract<Drag, { start: Point }>, p: Point, final: boolean) => {
    const o = d.object;
    if (o.content.type !== "image") return;
    const crop = o.content.crop;
    if (d.kind === "move") void setMaskImageRect(o.id, movedImageRect(o.frame, crop, d.start, p), final);
    else if (d.kind === "corner") void setMaskImageRect(o.id, resizedImageRect(o.frame, crop, d.corner!, p), final);
    else if (d.kind === "maskShape") {
      // Зелёная ручка фигуры маски: точки слоя уже без поворота и отражения рамки.
      const maskShape = dragShapeControl(flatFrame(o), d.control!, p);
      void editImages([o.id], "mask", (x) => (x.content.type === "image" ? { ...x, content: { ...x.content, maskShape } } : x), final, "Маска");
    } else {
      const next = maskResized(o.frame, crop, d.handle!, p);
      void editImages([o.id], "mask", (x) => (x.content.type === "image" ? { ...x, frame: next.frame, content: { ...x.content, crop: next.crop } } : x), final, "Маска");
    }
  };

  const onMove = (e: React.PointerEvent) => {
    const d = drag.current;
    if (!d) return;
    if (d.kind === "alpha") {
      alphaPointerMove(Math.hypot(e.clientX - d.screen.x, e.clientY - d.screen.y));
      return;
    }
    d.last = point(e);
    apply(d, d.last, false);
  };

  const onUp = () => {
    const d = drag.current;
    drag.current = null;
    if (!d) return;
    if (d.kind === "alpha") alphaPointerUp();
    else apply(d, d.last, true);
  };

  // Щелчок мимо картинки заканчивает режим и снимает выбор, как в Keynote.
  const leave = (e: React.PointerEvent) => {
    if (e.target !== e.currentTarget) return;
    finishImageMode();
    useEditor.setState({ selectedObjects: [] });
  };

  const rect = (r: Rect, props: React.SVGProps<SVGRectElement>) => <rect x={s(r.x)} y={s(r.y)} width={s(r.width)} height={s(r.height)} {...props} />;
  const handle = (p: Point, key: string, cursor: string, onDown: (e: React.PointerEvent) => void) => (
    <g key={key}>
      <rect className="handle handle--image-mode" {...handleBox({ x: s(p.x), y: s(p.y) }, IMAGE_MODE_HANDLE_PX)} />
      <rect className="handle-hit" x={s(p.x) - HANDLE_HIT_PX / 2} y={s(p.y) - HANDLE_HIT_PX / 2} width={HANDLE_HIT_PX} height={HANDLE_HIT_PX} style={{ cursor }} onPointerDown={onDown} />
    </g>
  );

  const bounds = frameBounds(f);
  // Под картинкой; если места под ней нет — у нижнего края холста, как у Keynote (сверка k57).
  const barTop = s(bounds.y + bounds.height) + 14;
  const barStyle = barTop + BAR_ROOM > height ? { left: s(bounds.x + bounds.width / 2), bottom: 8 } : { left: s(bounds.x + bounds.width / 2), top: barTop };
  const maskScale = imageScaleInMask(f, img.crop);
  const corners: Record<ImageCorner, Point> = {
    nw: { x: imageRect.x, y: imageRect.y },
    ne: { x: imageRect.x + imageRect.width, y: imageRect.y },
    sw: { x: imageRect.x, y: imageRect.y + imageRect.height },
    se: { x: imageRect.x + imageRect.width, y: imageRect.y + imageRect.height },
  };
  const maskHandles = handlePoints({ ...f, rotation: 0 });
  // Путь «картинка минус маска»: бледная часть за пределами маски (рамки или фигуры-маски).
  const box = (r: Rect) => `M${s(r.x)},${s(r.y)}h${s(r.width)}v${s(r.height)}h${-s(r.width)}z`;
  const maskOutline = img.maskShape ? shapeSvgPath(img.maskShape, s(f.width), s(f.height)) : null;
  const maskShift = `translate(${s(f.x)} ${s(f.y)})`;
  const outside = box(imageRect) + (maskOutline ? "" : box(f));
  const clipId = `image-mode-outside-${object.id}`;

  return (
    <div className="image-mode" onPointerDown={leave} data-mode={kind}>
      <svg className="image-mode__svg" width={width} height={height} onPointerMove={onMove} onPointerUp={onUp} onPointerCancel={onUp} onPointerDown={leave}>
        <g transform={transform || undefined}>
          {kind === "mask" ? (
            <>
              <defs>
                {maskOutline ? (
                  <mask id={clipId} maskUnits="userSpaceOnUse">
                    <path d={outside} fill="white" />
                    <path d={maskOutline} transform={maskShift} fill="black" />
                  </mask>
                ) : (
                  <clipPath id={clipId}>
                    <path d={outside} clipRule="evenodd" />
                  </clipPath>
                )}
              </defs>
              {doc ? (
                <image
                  className="image-mode__outside"
                  href={mediaUrl(doc, img.media)}
                  x={s(imageRect.x)}
                  y={s(imageRect.y)}
                  width={s(imageRect.width)}
                  height={s(imageRect.height)}
                  preserveAspectRatio="none"
                  clipPath={maskOutline ? undefined : `url(#${clipId})`}
                  mask={maskOutline ? `url(#${clipId})` : undefined}
                />
              ) : null}
              {rect(imageRect, {
                className: "image-mode__image",
                onPointerDown: (e) => begin(e, { kind: "move", start: point(e), last: point(e), object }),
              })}
              {maskOutline ? <path d={maskOutline} transform={maskShift} className="image-mode__mask" /> : rect(f, { className: "image-mode__mask" })}
              {part === "image"
                ? CORNERS.map((k) => handle(corners[k], `img-${k}`, `${k}-resize`, (e) => begin(e, { kind: "corner", corner: k, start: point(e), last: point(e), object })))
                : HANDLES.map((h) => handle(maskHandles[h], `mask-${h}`, `${h}-resize`, (e) => begin(e, { kind: "mask", handle: h, start: point(e), last: point(e), object })))}
              {part === "mask"
                ? shapeControls(flatFrame(object)).map((c) => (
                    <g key={`shape-${c.id}`}>
                      <circle className="shape-control" cx={s(c.at.x)} cy={s(c.at.y)} r={controlDiameter(object) / 2} />
                      <circle
                        className="shape-control__hit"
                        data-control={c.id}
                        cx={s(c.at.x)}
                        cy={s(c.at.y)}
                        r={HANDLE_HIT_PX / 2}
                        onPointerDown={(e) => begin(e, { kind: "maskShape", control: c.id, start: point(e), last: point(e), object })}
                      />
                    </g>
                  ))
                : null}
            </>
          ) : (
            <>
              {/* Удалённый фон проступает бледно, как у Keynote (k57: четверть исходного цвета). */}
              {doc && img.originalMedia ? (
                <>
                  <defs>
                    <clipPath id={clipId}>{rect(f, {})}</clipPath>
                  </defs>
                  <image
                    className="image-mode__removed"
                    href={mediaUrl(doc, img.originalMedia)}
                    x={s(imageRect.x)}
                    y={s(imageRect.y)}
                    width={s(imageRect.width)}
                    height={s(imageRect.height)}
                    preserveAspectRatio="none"
                    clipPath={`url(#${clipId})`}
                  />
                </>
              ) : null}
              {rect(f, {
              className: "image-mode__alpha",
              onPointerDown: (e) => {
                begin(e, { kind: "alpha", screen: { x: e.clientX, y: e.clientY } });
                alphaPointerDown(object.id, pointInObject(f, toSlide(e)), e.altKey);
              },
            })}
            </>
          )}
        </g>
      </svg>
      <div className={kind === "mask" ? "image-mode__bar" : "image-mode__bar image-mode__bar--alpha"} style={barStyle} onPointerDown={(e) => e.stopPropagation()}>
        {kind === "mask" ? (
          <>
          <div className="image-mode__parts" role="radiogroup" aria-label="Что править">
            <button type="button" role="radio" aria-checked={part === "image"} aria-label="Править картинку" title="Править картинку" className="image-mode__part" onClick={() => setPart("image")}>
              <svg width="16" height="13" viewBox="0 0 16 13" aria-hidden>
                <rect x="0.75" y="0.75" width="14.5" height="11.5" rx="2" fill="none" stroke="currentColor" strokeWidth="1.5" />
                <circle cx="5" cy="4.6" r="1.4" fill="currentColor" />
                <path d="M1.5 11.5 6 7l2.6 2.4L11 7l3.5 4.5Z" fill="currentColor" />
              </svg>
            </button>
            <button type="button" role="radio" aria-checked={part === "mask"} aria-label="Править маску" title="Править маску" className="image-mode__part" onClick={() => setPart("mask")}>
              <svg width="15" height="15" viewBox="0 0 15 15" aria-hidden>
                <path d="M3.5 0.5v11h11M0.5 3.5h11v11" fill="none" stroke="currentColor" strokeWidth="1.5" />
              </svg>
            </button>
          </div>
          <input
            className="image-mode__scale"
            type="range"
            aria-label="Масштаб картинки в маске"
            min={1}
            max={MAX_MASK_SCALE}
            step={0.01}
            value={Math.min(MAX_MASK_SCALE, maskScale)}
            onChange={(e) => void setMaskScale(object.id, Number(e.currentTarget.value), false)}
            onPointerUp={(e) => void setMaskScale(object.id, Number(e.currentTarget.value), true)}
            onKeyUp={(e) => void setMaskScale(object.id, Number(e.currentTarget.value), true)}
          />
          </>
        ) : (
          <>
            {/* Как в Keynote: после «Удалить фон» — «Сбросить» (вернуть картинку как была),
                без удалённого фона — «Авто» (удалить фон сейчас); выбранные вручную цвета сбрасываются «Сбросить». */}
            <span className="image-mode__hint">
              {(img.originalMedia ? BACKGROUND_REMOVED_HINT_LINES : ALPHA_HINT_LINES).map((line, i) => (
                <span key={i} className="image-mode__hint-line">
                  {i ? " " : ""}
                  {line}
                </span>
              ))}
            </span>
            {img.originalMedia ? (
              <button type="button" className="image-mode__button" onClick={() => void undoBackgroundRemoval(object.id)}>
                Сбросить
              </button>
            ) : (
              <>
                <button type="button" className="image-mode__button" disabled={!canRemoveBackground} onClick={() => void removeBackground(object)}>
                  <svg className="image-mode__wand" width="15" height="14" viewBox="0 0 15 14" aria-hidden>
                    <path d="M1.2 12.8 8.4 5.6" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" />
                    <path d="M10.5 0.8v3M9 2.3h3M13 5.2v2.2M11.9 6.3h2.2M6.6 0.9v1.8M5.7 1.8h1.8" stroke="currentColor" strokeWidth="1.1" strokeLinecap="round" />
                  </svg>
                  Авто
                </button>
                {img.alphaCuts?.length ? (
                  <button type="button" className="image-mode__button" onClick={() => void resetInstantAlpha(object.id)}>
                    Сбросить
                  </button>
                ) : null}
              </>
            )}
          </>
        )}
        <button type="button" className="image-mode__button image-mode__button--done" onClick={() => finishImageMode()}>
          Готово
        </button>
      </div>
    </div>
  );
}
