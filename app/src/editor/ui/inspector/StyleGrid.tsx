// Сетка готовых стилей темы вверху вкладки «Стиль» (фигуры, текстовые блоки, изображения), страницами по шесть.
import { useState, type CSSProperties, type MouseEvent } from "react";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { execute, updateObjects } from "../../actions";
import { maskedPicture, pictureThumbBox } from "../../logic/imageThumb";
import { docColorCss } from "../../logic/docColor";
import { mediaUrl } from "../../logic/mediaUrl";
import { applyObjectStyle, builtinLiveVideoStyles, fillCss, gridStyleOf, ownStyles, styleKind, stylesOf, themeStyles } from "../../logic/styles";
import { popupMenu } from "../Popover";
import { hasTileDashPicture, LineEndHead, TileDashPicture } from "./linePictures";
import { useSelection } from "./common";

const SHADOW_SCALE = 0.25;
/** У плитки картинки/фильма Keynote ужимает тень: размытие 20 пт и сдвиг −10 пт → ~3,4 px размытия и −1,7 px вверх. */
const PICTURE_SHADOW_SCALE = 0.17;
/** Линия в плитке «Стилей линии»: у Keynote ровно 2 пт — 4 пикселя экрана Retina (снимок экрана k45). */
const LINE_TILE_WIDTH = 2;
/** Цвет линии в плитке: Keynote рисует числа цвета как sRGB, а не как Display P3 холста (k45: бирюзовая
 *  #00A5D1 на экране (78,171,209), у нас в sRGB (73,162,205); красная (218,59,38) и (217,53,33)). */
const lineTileColor = (color: string | undefined): string => color ?? "transparent";

/** Размер миниатюры фильма в плитке «Стили фильма» (замер Keynote 14): 16:9 → 57×32,1 пт, вписано в 57×48. */
function videoThumbBox(ratio: number, thickBorder: boolean): { width: number; height: number } {
  const r = ratio > 0 && Number.isFinite(ratio) ? ratio : 16 / 9;
  const maxW = thickBorder ? 56 : 57;
  const maxH = thickBorder ? 42 : 48;
  return r >= maxW / maxH
    ? { width: maxW, height: +(maxW / r).toFixed(1) }
    : { width: +(maxH * r).toFixed(1), height: maxH };
}

/** Толщина рамки стиля в плитке. Фильм (замер Keynote 14: 1 пт → 0,75 px, 2 пт → 1,5 px, 12 пт → 5 px).
 *  Картинка (замер Keynote 14.5, кадры kis4): треть пункта, от 0,75 до 2,5 px — 2 пт → 0,75, 6 пт → 2, 12 пт → 2,5. */
/** Глубина выгнутой тени у углов плитки картинки (кадр kis4: 11 точек экрана при 2×). */
const CURVED_TILE_SHADOW_DEPTH = 5.5;
// Кадр kis4 (Keynote 14.5): образец в плитке = картинка слайда с гаммой 0,81 (≈ 1,8/2,2, старая гамма Mac).
const TILE_GAMMA = "0.81";
const TILE_GAMMA_FILTER = "url(#style-grid-tile-gamma)";

function pictureBorderWidth(width: number, video = true): number {
  if (!video) return Math.max(0.75, Math.min(2.5, +(width / 3).toFixed(2)));
  if (width <= 1.2) return 0.75;
  if (width <= 2.5) return 1.5;
  return Math.max(1.5, Math.min(5, +(width * 0.42).toFixed(2)));
}

/** Есть ли у стиля «Современная рамка» или искривлённая тень (под белой рамкой Keynote рисует выгнутую тень у углов). */
function hasCurvedTileShadow(style: ReturnType<typeof stylesOf>[number]): boolean {
  if (style.shadow?.kind?.type === "curved") return true;
  return Boolean(style.stroke && style.stroke.width >= 8 && style.shadow && style.shadow.offsetY > 0);
}

/** Тень в плитке картинки (кадр kis4, Keynote 14.5): «Тень» 20/10 пт → смещение 1,35 px, размытие 2,4 px;
 *  белая линия с тенью 4/2 пт → 1 px и 1,7 px. Направление — как у стиля. */
function pictureTileShadow(sh: { offsetX: number; offsetY: number; blur: number; color: string }): string {
  const len = Math.hypot(sh.offsetX, sh.offsetY);
  const shift = len ? (0.91 + 0.044 * len) / len : 0;
  const px = (v: number) => +(v * shift).toFixed(2) + 0;
  return `${px(sh.offsetX)}px ${px(sh.offsetY)}px ${+(1.53 + 0.044 * sh.blur).toFixed(2)}px ${docColorCss(sh.color)}`;
}

function thumbStyle(style: ReturnType<typeof stylesOf>[number], shadowScale = SHADOW_SCALE, picture = false, video = true): CSSProperties {
  const s = style.stroke;
  const sh = style.shadow;
  const curved = picture && hasCurvedTileShadow(style);
  const width = s ? (picture ? pictureBorderWidth(s.width, video) : Math.max(1, Math.min(3, s.width * 0.6))) : 0;
  const lift = (v: number) => +(picture && v !== 0 ? Math.sign(v) * Math.max(1.5, Math.abs(v * shadowScale)) : v * shadowScale).toFixed(2);
  const blur = (v: number) => +(picture ? Math.max(2.5, v * shadowScale) : v * shadowScale).toFixed(2);
  const shadow = curved
    ? "0 0 0 0.5px rgba(0, 0, 0, 0.05)"
    : sh
      ? picture && !video
        ? pictureTileShadow(sh)
        : `${lift(sh.offsetX)}px ${lift(sh.offsetY)}px ${blur(sh.blur)}px ${docColorCss(sh.color)}`
      : undefined;
  const borderProps: CSSProperties = s
    ? {
        borderWidth: `${width}px`,
        borderStyle: s.dash === "solid" ? "solid" : s.dash === "dash" ? "dashed" : "dotted",
        borderColor: docColorCss(s.color),
      }
    : picture
      ? { border: "none" }
      : { border: "1px solid transparent" };
  return {
    background: fillCss(style),
    ...borderProps,
    boxShadow: shadow,
    color: style.textColor && docColorCss(style.textColor),
  };
}

/** Пункты «Применить» в меню плитки (замер Keynote 30.11): у фигур — к тексту и фигурам
 *  или только к фигурам, без цвета текста. */
const applyItems = (kind: string, isVideo: boolean, apply: (style: ObjectStyleCell["style"]) => void, style: ObjectStyleCell["style"]) =>
  kind === "line"
    ? [{ label: "Применить стиль к линии", onSelect: () => apply(style) }]
    : kind === "image"
      ? [{ label: isVideo ? "Применить стиль к фильму" : "Применить стиль к изображению", onSelect: () => apply(style) }]
      : [
          { label: "Применить стиль к тексту и фигурам", onSelect: () => apply(style) },
          { label: "Применить стиль только к фигурам", onSelect: () => apply({ ...style, textColor: undefined }) },
        ];

/** Тень стиля под линией плитки: у Keynote заметная полоска под штрихом (замер: ~2 пт вниз, размыто). */
const lineTileShadow = (sh: ReturnType<typeof stylesOf>[number]["shadow"]): string | undefined =>
  sh ? `drop-shadow(${sh.offsetX * 0.6}px ${sh.offsetY * 0.6}px ${Math.max(1.5, sh.blur * 0.6)}px ${docColorCss(sh.color)})` : undefined;

/** Штрих линии в плитке: пунктиры — штрихом или точками, кисти — сплошной. */
const tileDash = (dash: string | undefined): CSSProperties["borderTopStyle"] =>
  dash === "dash" || dash === "longDash" ? "dashed" : dash === "dot" || dash === "roundDot" ? "dotted" : "solid";

type ObjectStyleCell = { style: ReturnType<typeof stylesOf>[number]; n: number };

const PAGE = 6;

/** Стрелка листания страниц стилей, как у Keynote: тонкая галочка 6×12. */
const pageArrow = (back: boolean) => (
  <svg width="7" height="12" viewBox="0 0 7 12" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={back ? "M6 1 1 6l5 5" : "M1 1l5 5-5 5"} />
  </svg>
);

export function StyleGrid({ objects, apply }: { objects: SlideObject[]; apply?: (f: (o: SlideObject) => SlideObject) => void }) {
  const { presentation } = useSelection();
  const doc = useDocument((s) => s.doc);
  const [page, setPage] = useState(0);
  const kind = styleKind(objects);
  if (!presentation || !kind) return null;
  const isLiveVideo = kind === "image" && objects.length > 0 && objects.every((o) => o.content.type === "liveVideo");
  const isVideo =
    kind === "image" &&
    objects.length > 0 &&
    objects.every((o) => o.content.type === "video" || o.content.type === "webVideo" || o.content.type === "liveVideo");
  // Как у Keynote: стили темы, затем свои стили документа и кнопка «Новый набор параметров стиля».
  const theme = presentation.theme;
  const ours = isLiveVideo && !theme.keynoteImageStyles ? builtinLiveVideoStyles() : themeStyles(theme, kind);
  const own = ownStyles(theme, kind);
  const all = [...ours, ...own];
  const source = objects.length ? gridStyleOf(objects[0], kind) : null;
  if (!all.length && !source) return null;
  const setStyles = (isOwn: boolean, styles: typeof own) => void execute({ type: "setObjectStyles", grid: kind, own: isOwn, styles });
  const cells: (ObjectStyleCell | "new")[] = [...all.map((style, i) => ({ style, n: i + 1 })), ...(source ? (["new"] as const) : [])];
  // Стили идут страницами по шесть; листаются стрелками по кругу, точки показывают страницу.
  const pages = Math.ceil(cells.length / PAGE);
  const current = Math.min(page, pages - 1);
  const shown = cells.slice(current * PAGE, current * PAGE + PAGE);
  // Как у Keynote: на странице с «+» остаток до шести — пустые серые плитки.
  const blanks = shown.includes("new") ? PAGE - shown.length : 0;
  const applyStyle = (style: ObjectStyleCell["style"]) =>
    apply ? apply((o) => applyObjectStyle(o, style)) : void updateObjects((o) => applyObjectStyle(o, style), { ids: objects.map((o) => o.id), label: "Стиль объекта" });
  const saveNew = () => source && setStyles(true, [...own, source]);
  // Меню плитки, как у Keynote, — и у стилей темы, и у своих: «Применить стиль к …»,
  // «Вновь определить стиль из выбранного», «Удалить стиль».
  const tileMenu = (n: number) => (e: MouseEvent) => {
    e.preventDefault();
    const isOwn = n > ours.length;
    const part = isOwn ? own : ours;
    const at = isOwn ? n - ours.length - 1 : n - 1;
    void popupMenu(
      [
        ...applyItems(kind, isVideo, applyStyle, part[at]),
        { label: "Вновь определить стиль из выбранного", disabled: !source, onSelect: () => source && setStyles(isOwn, part.map((s, i) => (i === at ? source : s))) },
        { label: "Удалить стиль", onSelect: () => setStyles(isOwn, part.filter((_, i) => i !== at)) },
      ],
      e.clientX,
      e.clientY,
    );
  };
  const turn = (step: number) => setPage((current + step + pages) % pages);
  const f = objects[0]?.frame;
  const ratio = f && f.width > 0 && f.height > 0 ? f.width / f.height : isVideo ? 16 / 9 : 1;
  const picked = objects[0]?.content.type === "image" ? objects[0].content : null;
  const pickedVideoPoster =
    objects[0]?.content.type === "video" || objects[0]?.content.type === "webVideo" ? objects[0].content.poster : undefined;
  // У Keynote плитка картинки и фильма — в пропорциях рамки (картинка: 3:2 → 57×38 пт, фильм 16:9 → 57×32 пт).
  // У видеотрансляции плитка тёмная (#1c1c1e) с белым силуэтом человека по центру (замер Keynote 14.5).
  const liveVideoPersonSvg =
    'data:image/svg+xml,' +
    encodeURIComponent(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><circle cx="16" cy="11.2" r="4.3" fill="#ffffff"/><path d="M7.2 25.8c.5-4.7 4-7.4 8.8-7.4s8.3 2.7 8.8 7.4c.1.7-.4 1.2-1.1 1.2H8.3c-.7 0-1.2-.5-1.1-1.2z" fill="#ffffff"/></svg>',
    );
  const imageBox = pictureThumbBox(ratio);
  const picture =
    kind === "image" && doc && picked
      ? maskedPicture(picked, mediaUrl(doc, picked.media), imageBox, ratio)
      : isLiveVideo
        ? { background: `center / auto 76% no-repeat url("${liveVideoPersonSvg}"), #1c1c1e` }
        : isVideo && doc && pickedVideoPoster
          ? { background: `center / 100% 100% no-repeat url("${mediaUrl(doc, pickedVideoPoster)}")` }
          : isVideo
            ? { background: "#222" }
            : null;
  // Картинку Keynote рисует в плитке светлее, чем на слайде; рамку и тень не трогаем.
  const pictureLayer = kind === "image" && Boolean(doc && picked);
  const pictureBox = (style: ObjectStyleCell["style"]): { width: number; height: number; css: CSSProperties } => {
    if (isVideo) {
      const thick = Boolean(style.stroke && style.stroke.width >= 8);
      const box = videoThumbBox(ratio, thick);
      return {
        ...box,
        css: {
          width: box.width,
          height: box.height,
          borderRadius: 0,
          boxSizing: style.stroke ? "content-box" : "border-box",
          flex: "none",
        },
      };
    }
    return { ...imageBox, css: { width: imageBox.width, height: imageBox.height, borderRadius: 0, boxSizing: style.stroke ? "content-box" : "border-box", flex: "none" } };
  };
  // Как в Keynote: у текстового блока те же «Стили фигуры» с образцом «Текст».
  const sample = kind === "textBox" || objects.some((o) => o.content.type === "text") ? "Текст" : null;
  return (
    <div className="style-grid-block">
      {pictureLayer ? (
        <svg className="style-grid__defs" width="0" height="0" aria-hidden>
          <filter id="style-grid-tile-gamma" colorInterpolationFilters="sRGB">
            <feComponentTransfer>
              <feFuncR type="gamma" exponent={TILE_GAMMA} />
              <feFuncG type="gamma" exponent={TILE_GAMMA} />
              <feFuncB type="gamma" exponent={TILE_GAMMA} />
            </feComponentTransfer>
          </filter>
        </svg>
      ) : null}
      {pages > 1 ? (
        <>
          <button className="style-grid__page style-grid__page--back" title="Предыдущие стили" aria-label="Предыдущие стили" onClick={() => turn(-1)}>
            {pageArrow(true)}
          </button>
          <button className="style-grid__page style-grid__page--next" title="Следующие стили" aria-label="Следующие стили" onClick={() => turn(1)}>
            {pageArrow(false)}
          </button>
        </>
      ) : null}
      <div className="style-grid" role="group" aria-label="Стили">
        {shown.map((cell) => {
          if (cell === "new")
            return (
              <button key="new" className="style-grid__cell style-grid__cell--new" title="Новый набор параметров стиля" aria-label="Новый набор параметров стиля" onClick={saveNew}>
                <span className="style-grid__blank style-grid__thumb--new">
                  <svg width="19" height="19" viewBox="0 0 19 19" fill="none" stroke="currentColor" strokeWidth="1.6" aria-hidden>
                    <path d="M9.5 0v19M0 9.5h19" />
                  </svg>
                </span>
              </button>
            );
          const { style, n } = cell;
          const pBox = picture ? pictureBox(style) : null;
          const isLiveThinBorder = Boolean(isLiveVideo && n === 2 && style.stroke);
          const isLiveDoubleFrame = Boolean(isLiveVideo && n === 5 && style.stroke);
          const borderW = picture && style.stroke && !isLiveDoubleFrame && !isLiveThinBorder ? pictureBorderWidth(style.stroke.width, isVideo) : 0;
          const curvedShadow = Boolean(picture && hasCurvedTileShadow(style));
          const liveTileOverride: CSSProperties | undefined = isLiveDoubleFrame
            ? { border: "none", outline: `1px solid ${docColorCss(style.stroke!.color)}`, outlineOffset: 1.5 }
            : isLiveThinBorder
              ? { border: "none", boxSizing: "border-box", boxShadow: "0 0 0 0.5px rgba(0, 0, 0, 0.2)" }
              : undefined;
          return (
            <button
              key={n}
              className="style-grid__cell"
              title={`Стиль ${n}`}
              aria-label={`Стиль ${n}`}
              onContextMenu={tileMenu(n)}
              onClick={() => applyStyle(style)}
            >
              {kind === "line" ? (
                // Как у Keynote: в плитке — сама линия, без фона.
                <span className="style-grid__thumb">
                  <span className="style-grid__line" style={{ borderTopColor: lineTileColor(style.stroke?.color), borderTopWidth: hasTileDashPicture(style.stroke?.dash) ? 0 : LINE_TILE_WIDTH, borderTopStyle: tileDash(style.stroke?.dash), color: lineTileColor(style.stroke?.color), filter: lineTileShadow(style.shadow) }}>
                    {style.stroke && hasTileDashPicture(style.stroke.dash) ? <TileDashPicture dash={style.stroke.dash} /> : null}
                    {style.lineEnds ? (
                      <>
                        <LineEndHead end={style.lineEnds[0]} side="start" />
                        <LineEndHead end={style.lineEnds[1]} side="end" />
                      </>
                    ) : null}
                  </span>
                </span>
              ) : (
                <span
                  className={`style-grid__thumb ${picture ? "style-grid__thumb--picture" : ""} ${isVideo ? "style-grid__thumb--video" : ""} ${style.reflection && !picture ? "style-grid__thumb--reflected" : ""} ${kind === "image" && !picture ? "style-grid__thumb--image" : ""}`}
                  style={picture && pBox ? { ...thumbStyle(style, PICTURE_SHADOW_SCALE, true, isVideo), ...pBox.css, ...liveTileOverride, background: pictureLayer ? "transparent" : picture.background } : thumbStyle(style)}
                >
                  {pictureLayer && picture ? <span className="style-grid__picture" style={{ background: picture.background, filter: TILE_GAMMA_FILTER }} aria-hidden /> : null}
                  {sample ? <span className="style-grid__text">{sample}</span> : null}
                  {picture && pBox && style.reflection ? (
                    <span
                      className="style-grid__reflect-clip"
                      style={{
                        top: borderW ? `calc(100% + ${borderW}px)` : "100%",
                        opacity: Math.min(1, style.reflection.opacity * 0.9),
                      }}
                      aria-hidden
                    >
                      <span
                        className="style-grid__reflect-img"
                        style={{ height: pBox.height, background: picture.background, filter: pictureLayer ? TILE_GAMMA_FILTER : undefined }}
                      />
                    </span>
                  ) : null}
                  {curvedShadow ? (
                    <span
                      className="style-grid__curved-shadow"
                      style={{
                        left: -(borderW + 3),
                        right: -(borderW + 3),
                        top: borderW ? `calc(100% + ${borderW}px)` : "100%",
                        ...(isVideo ? null : { height: CURVED_TILE_SHADOW_DEPTH }),
                      }}
                      aria-hidden
                    >
                      <svg viewBox="0 0 100 10" preserveAspectRatio="none">
                        {isVideo ? (
                          <path d="M 0.5,0 L 99.5,0 L 99.8,4.8 Q 50,-0.4 0.2,4.8 Z" fill="rgba(0, 0, 0, 0.45)" />
                        ) : (
                          // Картинка (кадр kis4): у углов тень на всю глубину, к середине — 1,5 px из 5,5.
                          <path d="M 0,0 L 100,0 L 100,10 Q 50,-4.5 0,10 Z" fill="rgba(0, 0, 0, 0.3)" />
                        )}
                      </svg>
                    </span>
                  ) : null}
                </span>
              )}
            </button>
          );
        })}
        {Array.from({ length: blanks }, (_, i) => (
          <span key={`blank${i}`} className="style-grid__cell" aria-hidden>
            <span className="style-grid__blank" />
          </span>
        ))}
      </div>
      <div className="style-grid__caption">
        {kind === "image"
          ? isVideo
            ? "Стили фильма"
            : "Стили изображений"
          : kind === "line"
            ? "Стили линии"
            : "Стили фигуры"}
      </div>
      <div className="style-grid__dots" aria-hidden>
        {pages > 1 ? Array.from({ length: pages }, (_, i) => <span key={i} className={`style-grid__dot ${i === current ? "style-grid__dot--on" : ""}`} />) : null}
      </div>
    </div>
  );
}
