// Вид объектов панели инструментов: значок, подпись и ширина кнопки — общие для
// самой панели, окна настройки и призрака при перетаскивании.
import type { ReactNode } from "react";

import { toolbarLabel, type ToolbarDisplay, type ToolbarItemId } from "../logic/toolbarSet";
import { CatalogIcon } from "./ToolbarCatalogIcons";
import { ToolbarIcon } from "./Icons";

const OWN_ICONS: Partial<Record<ToolbarItemId, () => ReactNode>> = {
  view: ToolbarIcon.view,
  addSlide: ToolbarIcon.addSlide,
  play: ToolbarIcon.play,
  table: ToolbarIcon.table,
  text: ToolbarIcon.text,
  shape: ToolbarIcon.shape,
  media: ToolbarIcon.media,
};

export function toolbarIcon(id: ToolbarItemId): ReactNode {
  const own = OWN_ICONS[id];
  if (own) return own();
  const drawn = (CatalogIcon as Record<string, (() => ReactNode) | undefined>)[id];
  return drawn ? drawn() : null;
}

/**
 * Ширина кнопки Keynote с подписью: у кнопок набора по умолчанию — замер Keynote,
 * у остальных — по ширине подписи (11 пт) с полями, не уже значка.
 */
const MEASURED: Partial<Record<ToolbarItemId, number>> = {
  view: 52,
  addSlide: 102,
  play: 52,
  table: 60,
  chart: 76.5,
  text: 48,
  shape: 54.5,
  media: 52,
  comment: 89.5,
  share: 53.5,
};

let canvas: HTMLCanvasElement | null = null;
/** Ширина подписи 11 пт системным шрифтом (вне браузера — по числу букв). */
export function labelWidth(text: string, size = 11): number {
  try {
    canvas ??= document.createElement("canvas");
    const ctx = canvas.getContext("2d");
    if (ctx) {
      ctx.font = `${size}px -apple-system, "SF Pro Text", sans-serif`;
      const w = ctx.measureText(text).width;
      if (w > 0) return w;
    }
  } catch {
    // нет холста — считаем по буквам
  }
  return text.length * size * 0.56;
}

/** Ширина значка без подписи и поля подписи. */
const ICON_ONLY_WIDTH = 40;
const TEXT_PAD = 16;

export function toolbarItemWidth(id: ToolbarItemId, display: ToolbarDisplay, text = toolbarLabel(id)): number {
  if (display === "icon") return ICON_ONLY_WIDTH;
  const label = Math.ceil(labelWidth(text)) + TEXT_PAD;
  return MEASURED[id] ?? Math.max(48, label + 2);
}

/** Объект в окне настройки и призрак: значок в светлой подложке и подпись под ним. */
export function PaletteFace({ id }: { id: ToolbarItemId }) {
  if (id === "space" || id === "flexSpace") {
    return (
      <span className="tb-face">
        <span className={`tb-face__space ${id === "flexSpace" ? "tb-face__space--flex" : ""}`}>{id === "flexSpace" ? <FlexArrows /> : null}</span>
        <span className="tb-face__label">{toolbarLabel(id)}</span>
      </span>
    );
  }
  if (id === "inspector") {
    return (
      <span className="tb-face tb-face--inspector">
        <span className="tb-face__trio">
          {(["format", "animate", "document"] as const).map((t) => (
            <span key={t} className="tb-face__part">
              <span className={`tb-face__bezel ${t === "format" ? "tb-face__bezel--on" : ""}`}>{ToolbarIcon[t]()}</span>
              <span className="tb-face__label">{{ format: "Формат", animate: "Анимация", document: "Документ" }[t]}</span>
            </span>
          ))}
        </span>
      </span>
    );
  }
  return (
    <span className="tb-face">
      <span className="tb-face__bezel">{id === "zoom" ? <span className="tb-face__zoom">{ToolbarIcon.chevron()}</span> : toolbarIcon(id)}</span>
      <span className="tb-face__label">{toolbarLabel(id)}</span>
    </span>
  );
}

/** Стрелки адаптивного пробела ←·····→. */
export function FlexArrows() {
  return (
    <svg width="34" height="8" viewBox="0 0 34 8" fill="none" stroke="currentColor" strokeWidth={0.8} aria-hidden>
      <path d="M1 4h32" strokeDasharray="1 1.6" />
      <path d="M4 1.5 1 4l3 2.5M30 1.5 33 4l-3 2.5" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}
