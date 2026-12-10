// Ячейки, которые видит инспектор таблицы: при вводе — ячейка под курсором,
// иначе выбранные ячейки. Без `object` — ячейка любой таблицы.
import { useShallow } from "zustand/react/shallow";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useEditor, type EditorState } from "../../editorState";
import { selectionFits, type CellSelection } from "../../logic/cellSelection";

export type ActiveCell = Omit<CellSelection, "object"> & { object?: string };

/** Ячейки таблицы `object` (без него — любой таблицы) из состояния редактора. Выбор, который
 *  в таблицу не помещается, — как ничего: новые строки выбирают раньше, чем ядро пришлёт таблицу с ними. */
export function pickActiveCell(s: Pick<EditorState, "editing" | "activeCell">, object?: SlideObject): ActiveCell | null {
  const mine = (id: string) => object === undefined || id === object.id;
  const cell: ActiveCell | null =
    s.editing?.kind === "cell" && mine(s.editing.object) ? { row: s.editing.row, col: s.editing.col } : s.activeCell && mine(s.activeCell.object) ? s.activeCell : null;
  if (!cell || object?.content.type !== "table") return cell;
  return selectionFits(object.content, { ...cell, object: object.id }) ? cell : null;
}

export function useActiveCell(object?: SlideObject): ActiveCell | null {
  // Сравнение по полям: новый объект на каждый вызов иначе зацикливает перерисовку.
  return useEditor(useShallow((s) => pickActiveCell(s, object)));
}
