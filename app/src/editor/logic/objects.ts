// Новые объекты слайда. Id создаёт тот, кто добавляет объект (окно).
import type { ChartObject } from "../../bindings/ChartObject";
import type { Elbow } from "../../bindings/Elbow";
import type { Fill } from "../../bindings/Fill";
import type { MediaInfo } from "../../bindings/MediaInfo";
import type { ShapeGeometry } from "../../bindings/ShapeGeometry";
import type { Size } from "../../bindings/Size";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TableStyle } from "../../bindings/TableStyle";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import { lineFrameFromEndpoints, type Point } from "./geometry";
import { ROLE_STYLE_NAMES, TEXT_BOX_TEXT_INDENT } from "./textStyle";
import { newTable, tableSize } from "./table";
import { applyTableStyle } from "./tableLook";
import { tableKind, type TableKind } from "./tableKinds";

const ALPHABET = "0123456789abcdefghijklmnopqrstuvwxyz";

function randomTail(): string {
  const bytes = new Uint8Array(10);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => ALPHABET[b % 36]).join("");
}

export const newObjectId = () => `o_${randomTail()}`;
export const newSlideId = () => `s_${randomTail()}`;
export const newBuildId = () => `b_${randomTail()}`;
export const newCommentId = () => `c_${randomTail()}`;

function base(
  frame: SlideObject["frame"],
  content: SlideObject["content"],
): SlideObject {
  return {
    id: newObjectId(),
    frame,
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    // Как в Keynote: у картинки «Сохранять пропорции» включено сразу.
    lockAspect: content.type === "image",
    content,
  };
}

function centered(
  slide: Size,
  width: number,
  height: number,
  at?: Point,
): SlideObject["frame"] {
  const c = at ?? { x: slide.width / 2, y: slide.height / 2 };
  return {
    x: Math.round(c.x - width / 2),
    y: Math.round(c.y - height / 2),
    width,
    height,
    rotation: 0,
  };
}

/** Текст фигуры, у которой его ещё нет: стиль абзаца «Надпись» темы, по центру, без маркеров, как у Keynote (shape_text агента). */
export function emptyShapeText(): TextContent {
  return { ...plainText("label", ""), paragraphStyle: { styleName: ROLE_STYLE_NAMES.label, align: "center", bullet: { type: "none" } }, verticalAlign: "middle" };
}

export function plainText(
  role: TextContent["role"],
  text: string,
): TextContent {
  return {
    body: {
      paragraphs: text
        .split("\n")
        .map((line) => ({
          runs: [{ text: line, style: {} }],
          style: {},
          level: 0,
        })),
    },
    role,
    charStyle: {},
    paragraphStyle: {},
    insets: { top: 8, right: 8, bottom: 8, left: 8 },
    columns: 1,
    columnGap: 18,
    verticalAlign: "top",
    autofit: "none",
  };
}

/** Блок для вставленного обычного текста: как новый блок «Текст» (вставка 4 пт, отступ 18 пт),
 *  текст сверху, высота растёт под текст. */
export function pastedTextBox(slide: Size, text: string): SlideObject {
  const box = newTextBox(slide);
  if (box.content.type === "text") {
    const t = box.content.text;
    box.content.text = { ...plainText("textBox", text), insets: t.insets, paragraphStyle: t.paragraphStyle, autofit: "growHeight" };
  }
  return box;
}

/** Текстовый блок «Текст», как с кнопки Keynote: стиль «Основной текст» темы без правок,
 *  текст посередине по высоте, высота растёт под текст. Размер по тексту — `fitTextBox`. */
/** Подсказка пустого текстового блока, как у Keynote: видна только на холсте редактора (рисует ядро). */
export const TEXT_BOX_PROMPT = "Текст";

/** Пустой ли текст: ни одного знака, кроме пробелов. */
/** В тексте нет ни одного знака (пробел — знак: блок из пробела не пуст, как у Keynote и в ядре). */
export const isEmptyText = (t: TextContent) => t.body.paragraphs.every((p) => p.runs.every((r) => !r.text));

/** Текст блока с подсказкой вместо пустоты — для замера размера, как блок виден на холсте. */
export function withTextBoxPrompt(text: TextContent): TextContent {
  if (text.role !== "textBox" || !isEmptyText(text)) return text;
  const first = text.body.paragraphs[0];
  const run = { ...(first?.runs[0] ?? { style: {} }), text: TEXT_BOX_PROMPT };
  return { ...text, body: { paragraphs: [{ ...(first ?? { style: {}, level: 0 }), runs: [run] }] } };
}

export function newTextBox(slide: Size, at?: Point): SlideObject {
  // Как у Keynote: блок пуст, «Текст» — подсказка (на миниатюре её нет, при правке блок пуст).
  const text = plainText("textBox", "");
  // «Текстовая вставка» нового блока у Keynote — 4 пт.
  text.insets = { top: 4, right: 4, bottom: 4, left: 4 };
  // «Отступ: Текст» нового блока Keynote — 0 пт (замер knQ14-box). Пишется явно:
  // в теме старых файлов его нет, без него блок получил бы 1,1 кегля.
  text.paragraphStyle = { textIndent: TEXT_BOX_TEXT_INDENT };
  text.verticalAlign = "middle";
  text.autofit = "growHeight";
  text.autoWidth = true;
  return base(centered(slide, 600, 80, at), {
    type: "text",
    text,
    fill: { type: "none" },
  });
}

/** Замер высоты текста при ширине области текста (без отступов). */
export type MeasureTextHeight = (text: TextContent, width: number) => Promise<number>;

/** Самая узкая ширина области текста, при которой строки не переносятся, — но не шире `max`:
 *  длинная строка переносится у края слайда, как у Keynote. */
export async function textNaturalWidth(text: TextContent, max: number, measure: MeasureTextHeight): Promise<number> {
  const free = await measure(text, 100000);
  if ((await measure(text, max)) > free + 0.5) return max;
  // Поиск по целым пунктам: шагов не больше, чем бит в ширине (у слайда 1920 — 11).
  let lo = 0;
  let hi = Math.max(1, Math.floor(max));
  if ((await measure(text, hi)) > free + 0.5) return max;
  for (let step = 0; step < TEXT_WIDTH_STEPS && hi - lo > 1; step++) {
    const mid = Math.floor((lo + hi) / 2);
    if ((await measure(text, mid)) > free + 0.5) lo = mid;
    else hi = mid;
  }
  return hi;
}

/** Предел шагов поиска ширины по тексту: хватает на ширину до 65 536 пт с точностью до пункта. */
const TEXT_WIDTH_STEPS = 16;

/** Рамка текстового блока после правки его текста или стиля, как у Keynote: блок «ширина по
 *  тексту» облегает строки (край по выключке на месте, не дальше края слайда), блок «растёт по
 *  тексту» берёт высоту по замеру, край по вертикальной выключке на месте. Рамку, заданную самой правкой, не трогает. */
export async function fitTextToContent(before: SlideObject, after: SlideObject, slide: Size, measure: MeasureTextHeight): Promise<SlideObject> {
  if (after.content.type !== "text") return after;
  if (before.content.type === "text" && before.content.text === after.content.text) return after;
  const text = after.content.text;
  // Пустой блок меряется по подсказке «Текст», как он виден на холсте.
  const shown = withTextBoxPrompt(text);
  const measureShown: MeasureTextHeight = (_t, w) => measure(shown, w);
  // Ширина, заданная правкой, больше не следует за текстом, как у Keynote.
  if (after.frame.width !== before.frame.width && text.autoWidth) {
    const { autoWidth: _w, ...fixed } = text;
    return { ...after, content: { ...after.content, text: fixed } };
  }
  if (after.frame.height !== before.frame.height || after.frame.width !== before.frame.width) return after;
  let frame = after.frame;
  if (text.autoWidth) {
    const padX = text.insets.left + text.insets.right;
    const align = text.body.paragraphs[0]?.style?.align ?? text.paragraphStyle.align;
    const anchor = align === "center" ? frame.x + frame.width / 2 : align === "right" ? frame.x + frame.width : frame.x;
    const room = align === "center" ? 2 * Math.min(anchor, slide.width - anchor) : align === "right" ? anchor : slide.width - anchor;
    const width = Math.max(1, Math.min(room, (await textNaturalWidth(shown, Math.max(1, room - padX), measureShown)) + padX));
    const x = align === "center" ? anchor - width / 2 : align === "right" ? anchor - width : anchor;
    frame = { ...frame, x, width };
  }
  if (text.autofit === "growHeight") {
    const inner = Math.max(1, frame.width - text.insets.left - text.insets.right);
    const h = await measureShown(shown, inner);
    const height = Math.max(20, Math.ceil(h + text.insets.top + text.insets.bottom));
    // Край по выключке по вертикали на месте: блок «посередине» растёт от центра, как у Keynote (замер knQ25).
    const y = text.verticalAlign === "middle" ? frame.y + (frame.height - height) / 2 : text.verticalAlign === "bottom" ? frame.y + frame.height - height : frame.y;
    frame = { ...frame, y, height };
  }
  return frame === after.frame ? after : { ...after, frame };
}

/** Размер блока по тексту, как у Keynote: самая узкая ширина, при которой строки не
 *  переносятся, и высота по замеру; блок остаётся посередине (или в точке `at`). */
export async function fitTextBox(o: SlideObject, slide: Size, at: Point | undefined, measure: MeasureTextHeight): Promise<SlideObject> {
  if (o.content.type !== "text") return o;
  const text = o.content.text;
  const padX = text.insets.left + text.insets.right;
  const padY = text.insets.top + text.insets.bottom;
  let hi = Math.max(1, slide.width * 0.9 - padX);
  const oneLine = await measure(text, hi);
  let lo = 1;
  // Поиск с точностью до пункта: уже нижней границы строки переносятся.
  while (hi - lo > 1) {
    const mid = Math.floor((lo + hi) / 2);
    if ((await measure(text, mid)) > oneLine) lo = mid;
    else hi = mid;
  }
  const width = Math.ceil(hi) + padX;
  const height = Math.ceil(oneLine) + padY;
  return { ...o, frame: { ...o.frame, ...centered(slide, width, height, at) } };
}

export type ShapeKind =
  | "rectangle"
  | "roundedRectangle"
  | "ellipse"
  | "triangle"
  | "rightTriangle"
  | "diamond"
  | "pentagon"
  | "star"
  | "arrow"
  | "doubleArrow"
  | "quoteBubble"
  | "callout"
  | "line"
  | "arrowLine"
  | "curve";

export const SHAPE_KINDS: { id: ShapeKind; label: string }[] = [
  { id: "line", label: "Линия" },
  { id: "arrowLine", label: "Стрелка-линия" },
  { id: "curve", label: "Кривая" },
  { id: "rectangle", label: "Прямоугольник" },
  { id: "roundedRectangle", label: "Скруглённый прямоугольник" },
  { id: "ellipse", label: "Овал" },
  { id: "triangle", label: "Треугольник" },
  { id: "diamond", label: "Ромб" },
  { id: "pentagon", label: "Многоугольник" },
  { id: "star", label: "Звезда" },
  { id: "arrow", label: "Стрелка" },
  { id: "rightTriangle", label: "Прямоугольный треугольник" },
  { id: "doubleArrow", label: "Двойная стрелка" },
  { id: "quoteBubble", label: "Облачко с цитатой" },
  { id: "callout", label: "Прямоугольный комментарий" },
];

export function shapeGeometry(kind: ShapeKind): ShapeGeometry {
  switch (kind) {
    case "rectangle":
      return { type: "rectangle" };
    case "roundedRectangle":
      // «Расстановка › Радиус угла» нового скруглённого прямоугольника Keynote 14 — 15 пт (замер k16, k17).
      return { type: "roundedRectangle", cornerRadius: 15 };
    case "ellipse":
      return { type: "ellipse" };
    case "triangle":
      return { type: "triangle" };
    case "diamond":
      return { type: "diamond" };
    case "pentagon":
      return { type: "polygon", sides: 5 };
    case "star":
      return { type: "star", points: 5, innerRatio: 0.38 };
    case "arrow":
      return { type: "arrow" };
    case "rightTriangle":
    case "doubleArrow":
    case "quoteBubble":
    case "callout":
      return { type: kind };
    case "line":
      return { type: "line", arrowStart: false, arrowEnd: false };
    case "arrowLine":
      return { type: "line", arrowStart: false, arrowEnd: true };
    case "curve":
      // Как «Кривая» агента (CURVE_BEND в crates/agent): середина выше хорды на 60 пт.
      return { type: "line", arrowStart: false, arrowEnd: false, bend: 60 };
  }
}

/** Обводка новой и соединительной линии, как у Keynote 14 (замер k18): 2 пт цвета текста темы. */
const lineStroke = (theme: Theme) => ({ color: theme.palette.text, width: 2, dash: "solid" as const });

/** Открытый контур пера — 1 пт цвета первого акцента темы (замер Keynote для пера не делался). */
const penStroke = (theme: Theme) => ({ color: theme.palette.accents[0] ?? theme.palette.text, width: 1, dash: "solid" as const });

/** Размеры из меню «Вставить › Фигура» Keynote 14 на слайде 1920×1080 (замер k23); прочие — 100×100. */
const NEW_SHAPE_SIZE: Partial<Record<ShapeKind, [number, number]>> = { doubleArrow: [110, 100], star: [110, 110], pentagon: [110, 110], quoteBubble: [130, 64] };

/** Заливка новой фигуры: своя у темы, как у Keynote 14.5 (`Theme::shape_fill` в Rust), иначе первый акцент. */
const newShapeFill = (theme: Theme): Fill => theme.newShapeFill ?? { type: "solid", color: theme.palette.accents[0] ?? theme.palette.text };

/** Залитая фигура с тенью темы, как у Keynote 14.5 (у «Портфолио», «Ремесла» и др.); у темы без тени — без тени. */
const withThemeShadow = (o: SlideObject, theme: Theme): SlideObject => (theme.newShapeShadow ? { ...o, shadow: theme.newShapeShadow } : o);

export function newShapeObject(
  kind: ShapeKind,
  slide: Size,
  theme: Theme,
  at?: Point,
): SlideObject {
  const geometry = shapeGeometry(kind);
  if (geometry.type === "line") {
    // Как Keynote 14 (замер k18): косая 100×100 пт снизу слева вверх направо, посередине.
    const c = at ?? { x: slide.width / 2, y: slide.height / 2 };
    return base(lineFrameFromEndpoints({ x: c.x - 50, y: c.y + 50 }, { x: c.x + 50, y: c.y - 50 }, 40), {
      type: "shape",
      geometry,
      fill: { type: "none" },
      stroke: lineStroke(theme),
    });
  }
  const fill = newShapeFill(theme);
  const [w, h] = NEW_SHAPE_SIZE[kind] ?? [100, 100];
  return withThemeShadow(base(centered(slide, w, h, at), { type: "shape", geometry, fill }), theme);
}

/** Сторона большей стороны новой фигуры из раздела окна «Фигура» (замер Keynote). */
export const LIBRARY_SHAPE_SIDE = 110;

/** Фигура из раздела окна «Фигура»: залита, как новая фигура темы, пропорции — как у рисунка. */
export function newLibraryShapeObject(geometry: ShapeGeometry, aspect: readonly [number, number] | undefined, slide: Size, theme: Theme, at?: Point): SlideObject {
  const [aw, ah] = aspect ?? [1, 1];
  const k = LIBRARY_SHAPE_SIDE / Math.max(aw, ah);
  const fill = newShapeFill(theme);
  return withThemeShadow(base(centered(slide, aw * k, ah * k, at), { type: "shape", geometry, fill }), theme);
}

/** Фигура, нарисованная пером: замкнутая — залита, как новая фигура темы, открытая — линия 1 пт цвета акцента. */
export function newPenShape(frame: SlideObject["frame"], d: string, closed: boolean, theme: Theme): SlideObject {
  return closed
    ? withThemeShadow(base(frame, { type: "shape", geometry: { type: "path", d }, fill: newShapeFill(theme) }), theme)
    : base(frame, { type: "shape", geometry: { type: "path", d }, fill: { type: "none" }, stroke: penStroke(theme) });
}

/** Соединительная линия между двумя объектами: концы ставит ядро (crates/core/src/connections.rs). */
/** Вид соединительной линии — пункты «Соединительная прямая / кривая / угловая» Keynote. */
export type ConnectionKind = "straight" | "curve" | "elbow";

/** Геометрия соединительной линии: как у Keynote — без стрелок, концы «Нет»; кривая — с изгибом «Кривой» из меню фигур. */
function connectionGeometry(kind: ConnectionKind, elbow: Elbow): ShapeGeometry {
  const line = { type: "line" as const, arrowStart: false, arrowEnd: false, connector: true };
  if (kind === "curve") return { ...line, bend: 60 };
  if (kind === "elbow") return { ...line, elbow };
  return line;
}

/** Вид соединительной линии по её геометрии — какой пункт «Соединения» Keynote горит. */
export function connectionKindOf(g: ShapeGeometry): ConnectionKind {
  if (g.type === "line" && g.elbow) return "elbow";
  return g.type === "line" && g.bend ? "curve" : "straight";
}

/** «Соединение» в «Расстановке» Keynote: тот же конец и стрелки, другой вид пути; угловая — в обход через точку у центра слайда. */
export function withConnectionKind(g: ShapeGeometry, kind: ConnectionKind, slide: Size): ShapeGeometry {
  if (g.type !== "line") return g;
  const { bend: _bend, elbow: _elbow, ...plain } = g;
  if (kind === "curve") return { ...plain, bend: 60 };
  if (kind === "elbow") return { ...plain, elbow: { startRight: false, startBottom: false, vertical: false, middle: 0.5, via: defaultElbowVia(slide) } };
  return plain;
}

/** Можно «Переключить тип линии»: выбраны только соединительные линии без замка, как у Keynote. */
export function canToggleLineType(objects: readonly SlideObject[]): boolean {
  return objects.length > 0 && objects.every((o) => !o.locked && o.content.type === "shape" && o.content.geometry?.type === "line" && Boolean(o.content.connection));
}

/** «Формат › Фигуры и линии › Переключить тип линии» (замер Keynote 14, k11): угловая становится прямой,
 *  прямая и кривая — угловой, путь которой идёт через середину прежней линии (там её зелёная ручка). */
export function toggledLineType(o: SlideObject): ShapeGeometry {
  if (o.content.type !== "shape") throw new Error("not a line");
  const g = o.content.geometry;
  if (g.type !== "line") return g;
  if (g.elbow) return withConnectionKind(g, "straight", { width: 0, height: 0 });
  const { x, y, width, height, rotation } = o.frame;
  const a = (rotation * Math.PI) / 180;
  const bend = g.bend ?? 0;
  // Середина дуги — на `bend` пунктов от центра рамки вверх по её оси (плюс — вверх рамки).
  const via: [number, number] = [x + width / 2 + bend * Math.sin(a), y + height / 2 - bend * Math.cos(a)];
  const { bend: _bend, ...plain } = g;
  return { ...plain, elbow: { startRight: false, startBottom: false, vertical: false, middle: 0.5, via } };
}

/** Точка прохода новой соединительной угловой, как у Keynote: на 50 пт левее и ниже центра слайда 960 пт (как Elbow::default_via). */
export function defaultElbowVia(slide: Size): [number, number] {
  const d = (slide.width * 50) / 960;
  return [slide.width / 2 - d, slide.height / 2 + d];
}

export function newConnectionLine(start: string, end: string, theme: Theme, kind: ConnectionKind = "straight", slide?: Size): SlideObject {
  return base({ x: 0, y: 0, width: 1, height: 40, rotation: 0 }, {
    type: "shape",
    // Путь угловой ведёт ядро: в обход объектов через точку прохода у центра слайда (без слайда — поворот посередине).
    geometry: connectionGeometry(kind, { startRight: false, startBottom: false, vertical: false, middle: 0.5, ...(slide ? { via: defaultElbowVia(slide) } : {}) }),
    fill: { type: "none" },
    stroke: lineStroke(theme),
    connection: { start, end },
  });
}

type ShapeContent = Extract<SlideObject["content"], { type: "shape" }>;

/** Линию отпустили от объектов (потянули конец): соединение уходит, «Сдвиг» остаётся при линии,
 *  и она по-прежнему соединительная — как свободная соединительная Keynote (k25). */
export function detachedLine(content: ShapeContent): ShapeContent {
  const { connection, ...rest } = content;
  if (!connection || rest.geometry.type !== "line") return rest;
  const offsets: [number, number] = [connection?.startOffset ?? 0, connection?.endOffset ?? 0];
  const { offsets: _old, ...geometry } = rest.geometry;
  return { ...rest, geometry: { ...geometry, connector: true, ...(offsets[0] || offsets[1] ? { offsets } : {}) } };
}

/** «Сдвиг» [начало, конец]: у соединения, а у свободной соединительной — в самой линии. */
export function lineOffsets(content: ShapeContent): [number, number] {
  if (content.connection) return [content.connection.startOffset ?? 0, content.connection.endOffset ?? 0];
  return content.geometry.type === "line" ? content.geometry.offsets ?? [0, 0] : [0, 0];
}

/** Новый «Сдвиг» начала (0) или конца (1) — туда, где он хранится. */
export function withLineOffset(content: ShapeContent, end: 0 | 1, value: number): ShapeContent {
  if (content.connection) return { ...content, connection: { ...content.connection, [end ? "endOffset" : "startOffset"]: value } };
  if (content.geometry.type !== "line") return content;
  const offsets: [number, number] = [...lineOffsets(content)];
  offsets[end] = value;
  return { ...content, geometry: { ...content.geometry, offsets } };
}

/** Свободная соединительная линия: как Keynote вставляет её без двух выбранных объектов — посередине слайда, ни к чему не привязана. */
export function newFreeConnectionLine(slide: Size, theme: Theme, kind: ConnectionKind = "straight"): SlideObject {
  const line = newShapeObject("line", slide, theme);
  // Как Keynote: 100×100 пт посередине, размер не зависит от слайда. Прямая и кривая — косые
  // снизу слева вверх направо; угловая — из левого верхнего угла вниз и вправо.
  const [cx, cy] = [slide.width / 2, slide.height / 2];
  line.frame = kind === "elbow"
    ? { x: cx - 50, y: cy - 50, width: 100, height: 100, rotation: 0 }
    : lineFrameFromEndpoints({ x: cx - 50, y: cy + 50 }, { x: cx + 50, y: cy - 50 }, line.frame.height);
  if (line.content.type === "shape") line.content = { ...line.content, geometry: connectionGeometry(kind, { startRight: false, startBottom: false, vertical: true, middle: 1 }) };
  return line;
}

/** Картинка, как её ставит Keynote: в натуральную величину в пунктах (по разрешению файла, 72 dpi — пиксель = пункт),
 *  уменьшенная только до размера слайда, по центру. */
export function newImageObject(
  media: MediaInfo,
  slide: Size,
  at?: Point,
  scaleToFit = true,
): SlideObject {
  const [pw, ph] = media.pointSize ?? media.pixelSize ?? [800, 600];
  const k = scaleToFit ? Math.min(1, slide.width / pw, slide.height / ph) : 1;
  const w = Math.round(pw * k);
  const h = Math.round(ph * k);
  return base(centered(slide, w, h, at), {
    type: "image",
    media: media.id,
    description: "",
  });
}

/** Новая таблица, как её вставляет Keynote: 5 строк × 4 столбца, ячейки 432×130 (замер Keynote: 1729×649 посередине слайда 1920×1080),
 *  первый стиль темы (жирные линии заголовка). Вид `kind` из окошка «Таблица» задаёт только заголовки и итоги:
 *  размер у всех четырёх видов один (замер Keynote 02.12); по умолчанию — заголовки строки и столбца. */
export function newTableObjectLikeKeynote(slide: Size, themeStyles: TableStyle[], kind: TableKind = "headers"): SlideObject {
  const cols = 4;
  const colWidth = Math.min(432, Math.floor((slide.width * 0.9) / cols));
  const rowHeight = Math.min(130, Math.floor((slide.height * 0.9) / 5));
  const { headerRows, headerColumns, footerRows } = tableKind(kind);
  const plain = { ...newTable(5, cols, { columnWidth: colWidth, rowHeight }), headerRows, headerColumns, footerRows };
  const style = themeStyles[0];
  const table = style ? applyTableStyle(plain, style) : plain;
  const size = tableSize(table);
  return base(centered(slide, size.width, size.height), { type: "table", ...table });
}

/** Рамка новой диаграммы Keynote на слайде 1920×1080 (s37, s42): у линий и областей уже, у полос сдвинута вправо. */
function newChartFrame(kind: ChartObject["kind"]): [number, number, number, number] {
  if (kind === "pie" || kind === "donut") return [689, 324, 542, 542];
  if (kind === "line" || kind === "area" || kind === "stackedArea") return [178, 352, 1606, 456];
  if (kind === "bar" || kind === "stackedBar") return [237, 352, 1563, 456];
  return [178, 352, 1647, 456];
}

/**
 * Новая диаграмма там же, где её ставит Keynote; подписи осей слева и снизу за рамкой.
 * Так же ставит `addChart` агента (`ChartKind::new_frame`).
 */
export function newChartObject(chart: ChartObject, slide: Size): SlideObject {
  const kx = slide.width / 1920;
  const ky = slide.height / 1080;
  const [x, y, width, height] = newChartFrame(chart.kind);
  if (chart.kind === "pie" || chart.kind === "donut") {
    // Круговая остаётся кругом и на слайде другой формы: квадрат по меньшему масштабу посередине.
    const side = Math.round(width * Math.min(kx, ky));
    return base({ x: Math.round((slide.width - side) / 2), y: Math.round(y * ky), width: side, height: side, rotation: 0 }, { type: "chart", ...chart });
  }
  return base(
    { x: Math.round(x * kx), y: Math.round(y * ky), width: Math.round(width * kx), height: Math.round(height * ky), rotation: 0 },
    { type: "chart", ...chart },
  );
}

/** Новая таблица по центру слайда; со стилем — как плитка «Таблица» на панели инструментов. */
export function newTableObject(
  rows: number,
  cols: number,
  slide: Size,
  style?: TableStyle,
): SlideObject {
  const colWidth = Math.min(280, Math.floor((slide.width * 0.8) / cols));
  const plain = newTable(rows, cols, { columnWidth: colWidth, rowHeight: 80 });
  const table = style ? applyTableStyle(plain, style) : plain;
  const size = tableSize(table);
  return base(centered(slide, size.width, size.height), {
    type: "table",
    ...table,
  });
}

/** Копии для вставки: новые id, сдвиг на `shift` шагов, без роли заполнителя. */
export function cloneForPaste(
  objects: readonly SlideObject[],
  shift: number,
): SlideObject[] {
  const d = 20 * shift;
  return objects.map((o) => {
    const copy: SlideObject = structuredClone(o);
    copy.id = newObjectId();
    delete copy.placeholder;
    copy.frame = { ...copy.frame, x: copy.frame.x + d, y: copy.frame.y + d };
    return copy;
  });
}
