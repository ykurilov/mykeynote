// Расстановка: размеры с сохранением пропорций, выравнивание, группы.
import type { Command } from "../../bindings/Command";
import type { CombinedShape } from "../../bindings/CombinedShape";
import type { CombineFailure } from "../../bindings/CombineFailure";
import type { ShapeCombine } from "../../bindings/ShapeCombine";
import type { Crop } from "../../bindings/Crop";
import type { Frame } from "../../bindings/Frame";
import type { SlideObject } from "../../bindings/SlideObject";
import type { DistributeAxis } from "../../bindings/DistributeAxis";
import { center, rotatePoint, type Point } from "./geometry";
import { layerMove, type LayerAction } from "./layers";

const MIN_SIDE = 1;

/**
 * Новая рамка после правки ширины или высоты. При «Сохранять пропорции» вторая
 * сторона пересчитывается так, чтобы отношение сторон осталось прежним.
 */
export function frameWithSize(frame: Frame, patch: { width?: number; height?: number }, keepAspect: boolean): Frame {
  let { width, height } = { width: patch.width ?? frame.width, height: patch.height ?? frame.height };
  if (keepAspect && frame.width > 0 && frame.height > 0) {
    const ratio = frame.width / frame.height;
    if (patch.width !== undefined && patch.height === undefined) height = width / ratio;
    else if (patch.height !== undefined && patch.width === undefined) width = height * ratio;
  }
  return { ...frame, width: Math.max(MIN_SIDE, width), height: Math.max(MIN_SIDE, height) };
}

/**
 * «Исходный размер» картинки: картинка в своих пикселях (1 пиксель = 1 пт),
 * маска сохраняет ту же долю картинки; левый верхний угол на месте, как при вводе размера.
 */
export function originalSizeFrame(frame: Frame, crop: Crop | undefined, pixelSize: [number, number] | undefined): Frame | null {
  if (!pixelSize || !(pixelSize[0] > 0) || !(pixelSize[1] > 0)) return null;
  const c = crop ?? { left: 0, top: 0, right: 0, bottom: 0 };
  const width = Math.max(MIN_SIDE, pixelSize[0] * (1 - c.left - c.right));
  const height = Math.max(MIN_SIDE, pixelSize[1] * (1 - c.top - c.bottom));
  return { ...frame, width, height };
}

/** Порядок слоёв: кнопка серая, когда сдвигать некуда (например, объект на слайде один). */
export const canLayer = (order: readonly string[], selected: readonly string[], action: LayerAction) =>
  layerMove(order, selected, action) !== null;

/** «Равномерно»: вдоль той оси, по которой объекты разбросаны шире. */
export function evenAxis(objects: SlideObject[]): DistributeAxis {
  const xs = objects.flatMap((o) => [o.frame.x, o.frame.x + o.frame.width]);
  const ys = objects.flatMap((o) => [o.frame.y, o.frame.y + o.frame.height]);
  const spread = (v: number[]) => Math.max(...v) - Math.min(...v);
  return spread(xs) >= spread(ys) ? "horizontal" : "vertical";
}

// Как в Keynote: заполнители макета (заголовок, основной текст) в группу не входят.
export const canGroup = (objects: SlideObject[]) => objects.length >= 2 && objects.every((o) => !o.locked && !o.placeholder);
export const canUngroup = (objects: SlideObject[]) => objects.some((o) => o.content.type === "group") && objects.every((o) => !o.locked);
/** «Сохранять пропорции»: у таблицы серая, как в Keynote, — её размер задают строки и столбцы. */
export const canKeepAspect = (objects: readonly SlideObject[]) => objects.every((o) => o.content.type !== "table");
export const canDistribute = (objects: SlideObject[]) => objects.length >= 3;

/** Угол Keynote в 0..360 по положению курсора относительно центра ручки: 0° — вправо, против часовой. */
export function angleFromPointer(center: { x: number; y: number }, pointer: { x: number; y: number }, snap = false): number {
  const deg = (Math.atan2(-(pointer.y - center.y), pointer.x - center.x) * 180) / Math.PI;
  const a = ((deg % 360) + 360) % 360;
  const out = snap ? Math.round(a / 15) * 15 : a;
  return Math.round(out * 10) / 10 === 360 ? 0 : Math.round(out * 10) / 10;
}

/** Поворот объекта (по часовой, как на холсте) ⇄ угол в поле Keynote (против часовой). */
/** Можно ли повернуть и отразить выбранное. Таблицу и аудио Keynote не поворачивает и не отражает:
 *  с таблицей в выборе «Угол» и «Зеркально» серые; без незакреплённых — тоже. */
export function canTurn(objects: SlideObject[]): boolean {
  return !objects.some((o) => o.content.type === "table") && objects.some((o) => !o.locked && o.content.type !== "audio");
}

export const keynoteAngle = (rotation: number) => Math.round(((360 - rotation) % 360) * 10) / 10 % 360;

/** Объекты слайда вместе с членами групп (группа идёт перед своими членами). */
export function allObjects(objects: readonly SlideObject[]): SlideObject[] {
  return objects.flatMap((o) => (o.content.type === "group" ? [o, ...allObjects(o.content.objects)] : [o]));
}

/** Объект по id: на слайде или внутри группы. */
export const findObject = (objects: readonly SlideObject[], id: string): SlideObject | undefined => allObjects(objects).find((o) => o.id === id);

/** Группа верхнего уровня, в которой лежит объект (или сам объект, если он не в группе). */
export const topLevelOf = (objects: readonly SlideObject[], id: string): SlideObject | undefined =>
  objects.find((o) => o.id === id || (o.content.type === "group" && findObject(o.content.objects, id)));

/** Группы верхнего уровня, внутрь которых вошёл человек: выбран их член, а не сама группа. */
export function enteredGroups(objects: readonly SlideObject[], selectedIds: readonly string[]): SlideObject[] {
  return objects.filter(
    (o) => o.content.type === "group" && !selectedIds.includes(o.id) && selectedIds.some((id) => findObject(o.content.type === "group" ? o.content.objects : [], id)),
  );
}

const isTransformed = (group: SlideObject) => group.frame.rotation !== 0 || group.flipHorizontal || group.flipVertical;

/**
 * Точка слайда в системе членов группы: члены хранятся без поворота и отражения
 * группы, а рендер сначала зеркалит их внутри группы, затем поворачивает всю группу.
 */
export function pointInGroupSpace(p: Point, group: SlideObject): Point {
  const c = center(group.frame);
  let q = rotatePoint(p, c, -group.frame.rotation);
  if (group.flipHorizontal) q = { ...q, x: 2 * c.x - q.x };
  if (group.flipVertical) q = { ...q, y: 2 * c.y - q.y };
  return q;
}

/** Рамка члена так, как её рисует рендер: отражение группы, затем её поворот. */
export function displayFrame(frame: Frame, group: SlideObject): Frame {
  const gc = center(group.frame);
  let c = center(frame);
  let rotation = frame.rotation;
  if (group.flipHorizontal) {
    c = { ...c, x: 2 * gc.x - c.x };
    rotation = -rotation;
  }
  if (group.flipVertical) {
    c = { ...c, y: 2 * gc.y - c.y };
    rotation = -rotation;
  }
  c = rotatePoint(c, gc, group.frame.rotation);
  rotation = (((rotation + group.frame.rotation) % 360) + 360) % 360;
  return { x: c.x - frame.width / 2, y: c.y - frame.height / 2, width: frame.width, height: frame.height, rotation };
}

/** Повёрнутая или отражённая группа верхнего уровня, внутри которой лежит объект. */
export function transformedParent(objects: readonly SlideObject[], id: string): SlideObject | undefined {
  const top = objects.find((o) => o.content.type === "group" && o.id !== id && findObject(o.content.objects, id));
  return top && isTransformed(top) ? top : undefined;
}

/** Фигура с замкнутым контуром: такие Keynote объединяет, вычитает и пересекает. */
export function closedShape(o: SlideObject): boolean {
  if (o.content.type !== "shape") return false;
  // Как в Keynote 14: фигуру с текстом внутри объединить нельзя.
  if (o.content.text?.body.paragraphs.some((p) => p.runs.some((r) => r.text !== ""))) return false;
  const g = o.content.geometry;
  if (!g || g.type === "line") return false;
  return g.type !== "path" || /z/i.test(g.d);
}

/** «Формат › Фигуры и линии › Объединить / Пересечение / Вычесть / Исключить»: две и больше незакреплённых замкнутых фигуры. */
export const canCombine = (objects: readonly SlideObject[]) => objects.length >= 2 && objects.every((o) => !o.locked && closedShape(o));

/** «Формат › Фигуры и линии › Разъединить», как у Keynote: одна незакреплённая фигура-контур из нескольких замкнутых частей. */
/** Что «Разъединить»: ровно один выбранный объект слайда, если он делится на части; иначе null. */
export function breakApartTarget(objects: readonly SlideObject[], selected: readonly string[]): { object: SlideObject; index: number } | null {
  if (selected.length !== 1) return null;
  const index = objects.findIndex((o) => o.id === selected[0]);
  return index >= 0 && canBreakApart([objects[index]]) ? { object: objects[index], index } : null;
}

export function canBreakApart(objects: readonly SlideObject[]): boolean {
  if (objects.length !== 1) return false;
  const [o] = objects;
  if (o.locked || !closedShape(o) || o.content.type !== "shape" || o.content.geometry.type !== "path") return false;
  return hasSeparateParts(o.content.geometry.d);
}

/** Больше стольких контуров или точек меню части не считает: пункт включён, предел и отказ — у ядра
 *  (точки — как MAX_OUTLINE_POINTS в render/combine.rs). */
const MAX_COUNTED_OUTLINES = 500;
const MAX_COUNTED_POINTS = 10_000;

type Poly = [number, number][];

/** Контуры `d` ломаными: кривые — по четырём точкам на отрезок, как сплющивает ядро. */
function outlinePolys(d: string): Poly[] | null {
  const polys: Poly[] = [];
  let poly: Poly | null = null;
  let points = 0;
  for (const [, cmd, args] of d.matchAll(/([A-DF-Za-df-z])([^A-DF-Za-df-z]*)/g)) {
    const n = (args.match(/-?\d*\.?\d+(?:e[-+]?\d+)?/gi) ?? []).map(Number);
    // Точки всех контуров (кривая — четыре на отрезок): больше предела ядра — не считать.
    points += cmd === "C" ? (n.length / 6) * 4 : cmd === "Q" ? n.length : n.length / 2;
    if (points > MAX_COUNTED_POINTS) return null;
    if (cmd === "M") {
      if (polys.length >= MAX_COUNTED_OUTLINES) return null;
      poly = [[n[0], n[1]]];
      polys.push(poly);
      for (let i = 2; i + 1 < n.length; i += 2) poly.push([n[i], n[i + 1]]);
    } else if (cmd === "Z" || cmd === "z") {
      poly = null;
    } else if (!poly || !"LCQ".includes(cmd)) {
      return null; // относительные и прочие команды — не наш контур
    } else {
      const step = cmd === "L" ? 2 : cmd === "Q" ? 4 : 6;
      for (let i = 0; i + step <= n.length; i += step) {
        const [x0, y0] = poly[poly.length - 1];
        const c = n.slice(i, i + step);
        if (cmd === "L") poly.push([c[0], c[1]]);
        else for (const t of [0.25, 0.5, 0.75, 1]) {
          const u = 1 - t;
          poly.push(cmd === "Q"
            ? [u * u * x0 + 2 * u * t * c[0] + t * t * c[2], u * u * y0 + 2 * u * t * c[1] + t * t * c[3]]
            : [u * u * u * x0 + 3 * u * u * t * c[0] + 3 * u * t * t * c[2] + t * t * t * c[4], u * u * u * y0 + 3 * u * u * t * c[1] + 3 * u * t * t * c[3] + t * t * t * c[5]]);
        }
      }
    }
  }
  return polys;
}

const polyArea = (p: Poly) => Math.abs(p.reduce((s, [x, y], i) => { const [x2, y2] = p[(i + 1) % p.length]; return s + x * y2 - x2 * y; }, 0)) / 2;

const pointInPoly = (p: Poly, [x, y]: readonly [number, number]) =>
  p.reduce((inn, [x1, y1], i) => { const [x2, y2] = p[(i + 1) % p.length]; return (y1 > y) !== (y2 > y) && x < ((x2 - x1) * (y - y1)) / (y2 - y1) + x1 ? !inn : inn; }, false);

/**
 * Есть ли в контуре хотя бы две отдельные части — как `split_parts` в render/combine.rs:
 * часть — контур, вокруг которого чётное число других (дыра кольца частью не считается).
 * Общие с ядром случаи — crates/render/tests/fixtures/break_apart_parts.json.
 */
export function hasSeparateParts(d: string): boolean {
  const polys = outlinePolys(d);
  if (!polys) return (d.match(/M/gi)?.length ?? 0) >= 2;
  const area = polys.map(polyArea);
  let parts = 0;
  for (let i = 0; i < polys.length; i++) {
    let around = 0;
    for (let j = 0; j < polys.length; j++) if (j !== i && area[j] > area[i] && pointInPoly(polys[j], polys[i][0])) around++;
    if (around % 2 === 0 && ++parts >= 2) return true;
  }
  return false;
}

/**
 * Как Keynote: первая часть остаётся в исходной фигуре (id, стиль), остальные —
 * её копии с новыми `ids`, слоем прямо над ней (`index` — место исходной на слайде).
 * Зеркало и поворот уже вошли в контуры частей. Один шаг отмены.
 */
export function brokenApartCommand(slide: string, shape: SlideObject, index: number, parts: readonly CombinedShape[], ids: readonly string[]): Command {
  // Как Keynote 14 (k16): заголовок и подпись частям не достаются, имя — только первой.
  const { title: _title, caption: _caption, name, ...plain } = shape;
  const piece = (p: CombinedShape, id: string): SlideObject => ({
    ...plain,
    ...(id === shape.id && name != null ? { name } : {}),
    id,
    flipHorizontal: false,
    flipVertical: false,
    frame: p.frame,
    content: shape.content.type === "shape" ? { ...shape.content, geometry: { type: "path", d: p.d } } : shape.content,
  });
  const [first, ...rest] = parts;
  return {
    type: "batch",
    label: "разъединение",
    commands: [
      { type: "updateObjects", slide, objects: [piece(first, shape.id)] },
      { type: "insertObjects", slide, index: index + 1, objects: rest.map((p, i) => piece(p, ids[i])) },
    ],
  };
}

/** Короткое объяснение для окна, почему фигуры не объединились. */
export function combineProblemText(problem: CombineFailure | "inGroup", op: ShapeCombine): string {
  switch (problem) {
    case "inGroup":
      return "Объединять можно только фигуры вне групп. Разгруппируйте их и повторите.";
    case "empty":
      return op === "intersect" ? "Фигуры не пересекаются: общей части нет." : "От фигур ничего не осталось.";
    case "notShapes":
      return "Объединять можно только замкнутые фигуры без текста, без линий и картинок.";
    case "failed":
      return "Не удалось построить общий контур: фигуры касаются слишком точно. Сдвиньте одну чуть-чуть и повторите.";
    case "tooManyParts":
      return "Слишком много частей: «Разъединить» делит фигуры не больше чем из 10 000 точек контура.";
  }
}

/**
 * Как Keynote: нижняя фигура (`objects` — снизу вверх) получает общий контур и
 * сохраняет стиль и id (фигуры с текстом Keynote не объединяет); остальные удаляются. Один шаг отмены.
 * Зеркало и поворот уже вошли в контур.
 */
export function combinedCommand(slide: string, objects: readonly SlideObject[], result: CombinedShape, label: string): Command {
  const [bottom, ...others] = objects;
  const content = bottom.content.type === "shape" ? { ...bottom.content, geometry: { type: "path" as const, d: result.d } } : bottom.content;
  return {
    type: "batch",
    label,
    commands: [
      { type: "updateObjects", slide, objects: [{ ...bottom, flipHorizontal: false, flipVertical: false, frame: result.frame, content }] },
      { type: "deleteObjects", slide, objects: others.map((o) => o.id) },
    ],
  };
}
