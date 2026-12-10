// Перо на холсте, как в Keynote. Два режима:
//  * `draw` — «Рисовать пером»: щелчок ставит острую точку, протяжка — гладкую
//    с ручками, щелчок по первой точке замыкает фигуру; Return и Esc — готово
//    (меньше двух точек — фигуры нет), и фигура, как в Keynote, сразу
//    остаётся в правке точек. Вид будущей линии (`draft`) правят в инспекторе
//    во время рисования.
//  * `edit` — «Разрешить изменения»: точки фигуры двигают, щелчок по контуру
//    добавляет точку, Delete убирает, двойной щелчок меняет острая ↔ округлая.
// Холст читает режим через `usePenMode` и зовёт функции ниже.
import { create } from "zustand";

import type { Frame } from "../bindings/Frame";
import type { ShapeGeometry } from "../bindings/ShapeGeometry";
import type { SlideObject } from "../bindings/SlideObject";
import { useDocument } from "../core/store";
import { currentSlide, insertObjects, seal, selectedObjects, updateObjects } from "./actions";
import { useEditor } from "./editorState";
import { allObjects } from "./logic/arrange";
import { latestOnly } from "./logic/latestOnly";
import { newPenShape } from "./logic/objects";
import { deleteNode, setNodeKind, shapeFromPath, shapeFromPaths, type NodeKind, type PenPath } from "./logic/penPath";
import { canResetHandles, shapePenPaths, withHandlesReset } from "./logic/resetHandles";

export interface NodeRef {
  path: number;
  node: number;
}

export type PenMode =
  | { kind: "draw"; path: PenPath; draft?: SlideObject }
  /** Точки — в осях рамки `origin` (рамка фигуры, когда режим начался). */
  | { kind: "edit"; object: string; origin: Frame; paths: PenPath[]; selected: NodeRef | null }
  | null;

export const usePenMode = create<{ mode: PenMode }>(() => ({ mode: null }));
const mode = () => usePenMode.getState().mode;

// ---------- Рисование

/** Щелчки пера фокус не забирают: поле ввода отпускаем сразу, иначе Return и Esc уйдут в него. */
function releaseTextField() {
  const el = typeof document === "undefined" ? null : (document.activeElement as HTMLElement | null);
  if (el?.closest?.("input, textarea, [contenteditable='true']")) el.blur();
}

export function startPenDrawing() {
  finishPointEdit();
  releaseTextField();
  useEditor.setState({ selectedObjects: [], editing: null, activeCell: null, focus: "canvas" });
  const theme = useDocument.getState().presentation?.theme;
  const draft = theme ? newPenShape({ x: 0, y: 0, width: 1, height: 1, rotation: 0 }, "M0 0L1 1", false, theme) : undefined;
  usePenMode.setState({ mode: { kind: "draw", path: { nodes: [], closed: false }, draft } });
}

export function setDrawingPath(path: PenPath) {
  const m = mode();
  if (m?.kind === "draw") usePenMode.setState({ mode: { ...m, path } });
}

/** Правка вида будущей линии из инспектора, пока рисуют. */
export function editPenDraft(f: (o: SlideObject) => SlideObject) {
  const m = mode();
  if (m?.kind === "draw" && m.draft) usePenMode.setState({ mode: { ...m, draft: f(m.draft) } });
}

/** Готово: контур из двух и больше точек становится фигурой на слайде и остаётся
 *  в правке точек с выбранной последней вершиной, как в Keynote. */
export async function finishPenDrawing(closed = false) {
  const m = mode();
  if (m?.kind !== "draw") return;
  usePenMode.setState({ mode: null });
  const path = { ...m.path, closed };
  const shape = shapeFromPath(path, 0, null);
  const theme = useDocument.getState().presentation?.theme;
  if (!shape || !theme) return;
  const made = newPenShape(shape.frame, shape.d, closed, theme);
  // Открытая линия берёт вид, выбранный во время рисования.
  const object = !closed && m.draft && m.draft.content.type === "shape" && made.content.type === "shape"
    ? { ...m.draft, id: made.id, frame: made.frame, content: { ...m.draft.content, geometry: made.content.geometry } }
    : made;
  await insertObjects([object]);
  editPoints(object, { path: 0, node: Math.max(0, path.nodes.length - 1) });
}

export const cancelPen = () => usePenMode.setState({ mode: null });

// ---------- Правка точек

/** Фигуру можно править по точкам: одна, не линия и не закреплена. */
export function pointEditable(o: SlideObject | undefined): boolean {
  return !!o && !o.locked && o.content.type === "shape" && o.content.geometry.type !== "line";
}

/** Точки фигуры в осях её рамки; готовую фигуру сначала обводим её контуром. */
const shapePaths = shapePenPaths;

/** «Формат › Фигуры и линии › Сбросить манипуляторы текста и объекта»: фигуры — простыми контурами, один шаг отмены. */
export async function resetHandlesOfSelection() {
  const chosen = selectedObjects();
  // У контура, как у Keynote (k22), пункт включён, но сбрасывать нечего: без пустого шага отмены.
  if (!canResetHandles(chosen) || chosen.every((o) => withHandlesReset(o) === o)) return;
  await updateObjects(withHandlesReset, { label: "сброс манипуляторов" });
}

export function startPointEdit(selected: NodeRef | null = null) {
  const chosen = selectedObjects();
  editPoints(chosen.length === 1 ? chosen[0] : undefined, selected);
}

/** Правка точек этой фигуры; только что вставленную передают сразу — документ узнаёт о ней позже. */
function editPoints(object: SlideObject | undefined, selected: NodeRef | null) {
  if (!object || !pointEditable(object)) return;
  releaseTextField();
  usePenMode.setState({ mode: { kind: "edit", object: object.id, origin: object.frame, paths: shapePaths(object), selected } });
}

export function finishPointEdit() {
  if (mode()?.kind !== "edit") return;
  usePenMode.setState({ mode: null });
  void sendLive.flush().then(seal);
}

// Как в Keynote: правка точек кончается, когда фигуру перестают выделять.
useEditor.subscribe((s) => {
  const m = mode();
  if (m?.kind === "edit" && !(s.selectedObjects.length === 1 && s.selectedObjects[0] === m.object)) finishPointEdit();
});

const sendLive = latestOnly((p: { id: string; frame: Frame; d: string }) =>
  updateObjects(
    (o) => (o.content.type === "shape" ? { ...o, frame: p.frame, content: { ...o.content, geometry: withPathPoints(o.content.geometry, p.d) } } : o),
    { ids: [p.id], coalesceKey: `pen-points:${p.id}`, label: "изменение точек" },
  ),
);

/** Новый контур; концы линии остаются, пока путь открыт. */
function withPathPoints(g: ShapeGeometry, d: string): ShapeGeometry {
  const open = !/[Zz]/.test(d);
  const ends = g.type === "path" && open ? { ...(g.startHead ? { startHead: g.startHead } : {}), ...(g.endHead ? { endHead: g.endHead } : {}) } : {};
  return { type: "path", d, ...ends };
}

/** Перед отменой и повтором: недошедшие точки — в документ, чтобы отмена взяла и их. */
export async function penBeforeHistory() {
  if (mode()?.kind === "edit") await sendLive.flush();
}

/** После отмены и повтора: точки правки — снова из документа; фигуры нет — правка кончается. */
export function penAfterHistory() {
  const m = mode();
  if (m?.kind !== "edit") return;
  const object = allObjects(currentSlide()?.objects ?? []).find((o) => o.id === m.object);
  if (!object || !pointEditable(object)) return void usePenMode.setState({ mode: null });
  usePenMode.setState({ mode: { ...m, origin: object.frame, paths: shapePaths(object), selected: null } });
}

/** Новые точки фигуры; `final` — конец протяжки, один шаг отмены. */
export async function setEditPaths(paths: PenPath[], selected: NodeRef | null, final: boolean) {
  const m = mode();
  if (m?.kind !== "edit") return;
  usePenMode.setState({ mode: { ...m, paths, selected } });
  const shape = shapeFromPaths(paths, m.origin.rotation, m.origin);
  if (!shape) return;
  await sendLive({ id: m.object, frame: shape.frame, d: shape.d });
  if (final) {
    await sendLive.flush();
    await seal();
  }
}

export function selectNode(selected: NodeRef | null) {
  const m = mode();
  if (m?.kind === "edit") usePenMode.setState({ mode: { ...m, selected } });
}

const editSelected = (f: (p: PenPath, node: number) => PenPath, keepSelection: boolean) => {
  const m = mode();
  if (m?.kind !== "edit" || !m.selected) return;
  const { path, node } = m.selected;
  const paths = m.paths.map((p, i) => (i === path ? f(p, node) : p));
  void setEditPaths(paths, keepSelection ? m.selected : null, true);
};

export const setSelectedNodeKind = (kind: NodeKind) => editSelected((p, n) => setNodeKind(p, n, kind), true);
export const deleteSelectedNode = () => editSelected((p, n) => deleteNode(p, n), false);
export const penNodeSelected = () => {
  const m = mode();
  return m?.kind === "edit" && m.selected !== null;
};
