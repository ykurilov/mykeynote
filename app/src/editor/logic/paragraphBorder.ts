// «Границы и фон абзаца» в поле ввода — по тем же правилам, что mk-render
// (crates/render/src/text.rs, paragraph_border_nodes): иначе текст при входе в ввод прыгает.
import type { ParagraphBorder } from "../../bindings/ParagraphBorder";
import { docColorCss } from "./docColor";

const px = (n: number) => `${Math.round(n * 1000) / 1000}px`;

/** С боковой линией соседние абзацы с той же границей — одна рамка (замер B6). */
export function joinsBorder(a: ParagraphBorder | null, b: ParagraphBorder | null): boolean {
  return a !== null && b !== null && (a.left || a.right) && JSON.stringify(a) === JSON.stringify(b);
}

function shown(b: ParagraphBorder | null): b is ParagraphBorder {
  return b !== null && b.stroke.width > 0 && (b.top || b.bottom || b.left || b.right);
}

/** Полоса линии: штрихи — повторяющимся градиентом (вдоль линии), кисти — сплошной. */
function lineImage(b: ParagraphBorder, w: number, vertical: boolean): string {
  const c = docColorCss(b.stroke.color);
  const dash: Record<string, [number, number]> = { dash: [3, 2], dot: [1, 1], longDash: [8, 3], roundDot: [1, 1] };
  const d = dash[b.stroke.dash];
  if (!d) return `linear-gradient(${c}, ${c})`;
  return `repeating-linear-gradient(${vertical ? "to bottom" : "to right"}, ${c} 0 ${px(d[0] * w)}, transparent ${px(d[0] * w)} ${px((d[0] + d[1]) * w)})`;
}

/** Место абзаца в поле, в пикселях экрана. */
export interface ParagraphPlace {
  /** Отступы перед абзацем и после него (уже набранные `padding-top` / `padding-bottom`). */
  spaceTop: number;
  spaceBottom: number;
  /** Отступы абзаца слева и справа (уже набранные `margin-left` / `margin-right`). */
  indentLeft: number;
  indentRight: number;
  /** Уже набранные `padding-left` и `padding-right` (место маркера; справа — у абзаца справа налево). */
  paddingLeft: number;
  paddingRight?: number;
  /** Вставка объекта слева и справа: дальше рамки объекта линии и фон не видны. */
  insetLeft: number;
  insetRight: number;
}

/**
 * Добавки к стилю абзаца: место под линии и рисунок линий и фона слоями фона. Как в ядре,
 * линии и фон идут на всю колонку, а с боковыми линиями — до них, поэтому абзац с оформлением
 * растянут на колонку и дальше (отступы абзаца сдвигают только текст). `t` — пиксели на точку.
 */
export function paragraphDecoration(
  border: ParagraphBorder | null,
  background: string | null,
  prev: ParagraphBorder | null,
  next: ParagraphBorder | null,
  t: number,
  at: ParagraphPlace,
): Record<string, string> {
  const b = shown(border) ? border : null;
  if (!b && !background) return {};
  const sided = !!b && (b.left || b.right);
  const joinsPrev = !!b && joinsBorder(prev, b);
  const joinsNext = !!b && joinsBorder(b, next);
  const w = b ? b.stroke.width * t : 0;
  const off = b ? b.offset * t : 0;
  const gap = off + w;
  const top = !!b && b.top && !joinsPrev ? gap : 0;
  const bottom = !!b && b.bottom && !sided ? gap : 0;
  // Низ рамки из абзацев — ниже строк, места не занимает: абзац продлён вниз, чтобы его нарисовать.
  const below = !!b && sided && b.bottom && !joinsNext ? Math.max(0, gap - at.spaceBottom) : 0;
  // Слева и справа: абзац от края колонки до внешнего края боковой линии, но не за рамку объекта.
  const extL = b?.left ? Math.min(gap, at.insetLeft) : 0;
  const extR = b?.right ? Math.min(gap, at.insetRight) : 0;
  // Отступ от края абзаца до начала полосы (`from` — её начало от края колонки наружу).
  const cutL = (from: number) => extL - Math.min(from, at.insetLeft);
  const cutR = (from: number) => extR - Math.min(from, at.insetRight);
  const textBottom = at.spaceBottom + bottom + below; // от низа абзаца

  const images: string[] = [];
  const sizes: string[] = [];
  const places: string[] = [];
  const layer = (image: string, size: string, place: string) => {
    images.push(image);
    sizes.push(size);
    places.push(place);
  };
  if (b) {
    const reachL = b.left ? off + w / 2 : 0;
    const reachR = b.right ? off + w / 2 : 0;
    const across = `calc(100% - ${px(cutL(reachL) + cutR(reachR))})`;
    if (top > 0) layer(lineImage(b, w, false), `${across} ${px(w)}`, `left ${px(cutL(reachL))} top ${px(at.spaceTop)}`);
    if (b.bottom && !joinsNext) layer(lineImage(b, w, false), `${across} ${px(w)}`, `left ${px(cutL(reachL))} bottom ${px(textBottom - off - w)}`);
    // Боковые линии: видны, пока не целиком за рамкой объекта (как visible_x в ядре).
    const from = b.top && !joinsPrev ? at.spaceTop + w / 2 : joinsPrev ? 0 : at.spaceTop;
    const to = joinsNext ? 0 : b.bottom ? textBottom - off - w / 2 : textBottom;
    const height = joinsNext ? `calc(100% - ${px(from)})` : `calc(100% - ${px(from)} - ${px(to)})`;
    if (b.left && at.insetLeft > off) layer(lineImage(b, w, true), `${px(w)} ${height}`, `left ${px(extL - gap)} top ${px(from)}`);
    if (b.right && at.insetRight > off) layer(lineImage(b, w, true), `${px(w)} ${height}`, `right ${px(extR - gap)} top ${px(from)}`);
  }
  if (background) {
    const c = docColorCss(background);
    const wideL = b?.left ? off : 0;
    const wideR = b?.right ? off : 0;
    layer(
      `linear-gradient(${c}, ${c})`,
      `calc(100% - ${px(cutL(wideL) + cutR(wideR))}) calc(100% - ${px(at.spaceTop + textBottom)})`,
      `left ${px(cutL(wideL))} top ${px(at.spaceTop)}`,
    );
  }
  return {
    "margin-left": px(-extL),
    "margin-right": px(-extR),
    "padding-left": px(at.paddingLeft + at.indentLeft + extL),
    "padding-right": px((at.paddingRight ?? 0) + at.indentRight + extR),
    "padding-top": px(at.spaceTop + top),
    "padding-bottom": px(at.spaceBottom + bottom + below),
    ...(below > 0 ? { "margin-bottom": px(-below) } : {}),
    "background-image": images.join(", "),
    "background-size": sizes.join(", "),
    "background-position": places.join(", "),
    "background-repeat": "no-repeat",
    "background-origin": "border-box",
  };
}
