// Перетаскивание в окне «Настроить панель инструментов…», как у Keynote: объект из окна
// встаёт в панель, кнопка панели переносится или выбрасывается за её пределы, набор по
// умолчанию заменяет весь ряд. Указатель ведём сами (pointer events): системное
// перетаскивание WebKit рисует свой призрак и теряет его над строкой заголовка.
import { create } from "zustand";

import { insertToolbarItem, removeToolbarItem, type ToolbarItemId } from "../logic/toolbarSet";
import { saveToolbarSetup, useToolbarSetup } from "../toolbarStore";

export type DragSource = { kind: "palette"; id: ToolbarItemId } | { kind: "toolbar"; index: number } | { kind: "default" };

export interface ToolbarDrag {
  source: DragSource;
  /** Что тащим: кнопка или весь набор по умолчанию. */
  id: ToolbarItemId | "default";
  x: number;
  y: number;
  /** Место вставки в ряду без перетаскиваемой кнопки; null — указатель не над панелью. */
  at: number | null;
  /** Где схватили объект: сдвиг указателя от его левого верхнего угла и ширина. Призрак едет с тем же сдвигом, как в macOS. */
  grab: { dx: number; dy: number; width: number };
}

export const useToolbarDrag = create<{ drag: ToolbarDrag | null }>(() => ({ drag: null }));

/** Ряд панели без кнопки, которую тащат из него. */
export function baseItems(items: readonly ToolbarItemId[], drag: ToolbarDrag | null): ToolbarItemId[] {
  return drag?.source.kind === "toolbar" ? removeToolbarItem(items, drag.source.index) : [...items];
}

/** Ряд, каким он станет, если отпустить сейчас (null у `at` — без вставки). */
export function droppedItems(items: readonly ToolbarItemId[], drag: ToolbarDrag, defaults: readonly ToolbarItemId[]): ToolbarItemId[] {
  const base = baseItems(items, drag);
  if (drag.at === null) return base;
  if (drag.id === "default") return [...defaults];
  return insertToolbarItem(base, drag.id, drag.at);
}

/** Место вставки по центрам кнопок ряда (`data-tb-slot` — индекс в ряду без перетаскиваемой). */
export function insertionIndex(x: number, centers: readonly number[]): number {
  return centers.filter((c) => c < x).length;
}

/** Насколько указатель может уйти выше и ниже ряда, оставаясь «над панелью». */
const ROW_SLACK = 12;

function hitRow(x: number, y: number): number | null {
  const row = document.querySelector<HTMLElement>(".toolbar__row");
  if (!row) return null;
  const r = row.getBoundingClientRect();
  if (x < r.left || x > r.right || y < r.top - ROW_SLACK || y > r.bottom + ROW_SLACK) return null;
  const centers = [...row.querySelectorAll<HTMLElement>("[data-tb-slot]")]
    .sort((a, b) => Number(a.dataset.tbSlot) - Number(b.dataset.tbSlot))
    .map((el) => {
      const b = el.getBoundingClientRect();
      return b.left + b.width / 2;
    });
  return insertionIndex(x, centers);
}

/** Начать перетаскивание с нажатия; короткий щелчок без движения ничего не меняет. */
export function startToolbarDrag(e: React.PointerEvent, source: DragSource, defaults: readonly ToolbarItemId[]): void {
  if (e.button !== 0) return;
  e.preventDefault();
  const items = useToolbarSetup.getState().setup.items;
  const id = source.kind === "palette" ? source.id : source.kind === "toolbar" ? items[source.index] : "default";
  const x0 = e.clientX;
  const y0 = e.clientY;
  // Сдвиг считаем от самого объекта (значок с подписью), а не от его ячейки.
  const target = e.currentTarget as HTMLElement;
  const box = (target.querySelector<HTMLElement>(".tb-face, .tool") ?? target).getBoundingClientRect();
  const grab = { dx: x0 - box.left, dy: y0 - box.top, width: box.width };
  let started = false;
  const move = (ev: PointerEvent) => {
    if (!started && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 3) return;
    started = true;
    useToolbarDrag.setState({ drag: { source, id, x: ev.clientX, y: ev.clientY, at: hitRow(ev.clientX, ev.clientY), grab } });
  };
  const up = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", up);
    window.removeEventListener("pointercancel", up);
    const drag = useToolbarDrag.getState().drag;
    useToolbarDrag.setState({ drag: null });
    if (!started || !drag) return;
    const setup = useToolbarSetup.getState().setup;
    const next = droppedItems(setup.items, drag, defaults);
    if (next.join() !== setup.items.join()) saveToolbarSetup({ ...setup, items: next });
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", up);
  window.addEventListener("pointercancel", up);
}
