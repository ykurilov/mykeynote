// Выбор ячеек и правка ячейки всегда внутри показанной таблицы. Документ приходит событием
// после команды, а выбор часто ставят сразу за ней (новые строки, вставка из другой таблицы),
// и отмена убирает строки из-под выбора. Читателей выбора много (холст, инспектор, меню,
// буфер), поэтому выбор за краем держим здесь: читатели его не видят, а когда приходит
// документ, где он помещается, он встаёт на место. Выбрали другое раньше — он забывается.
// Сторож ставится один раз в registerEditorMenu (index.ts), раньше слушателей, читающих выбор.
// Правило для остальных слушателей: выбор читать через useEditor.getState(), а не из аргумента
// слушателя — в аргументе может оказаться выбор до поправки сторожа.
import type { StoreApi } from "zustand";

import { useDocument } from "../core/store";
import type { Presentation } from "../core/types";
import type { EditorState } from "./editorState";
import { allObjects } from "./logic/arrange";
import { type CellSelection, selectionFits } from "./logic/cellSelection";

type CellEditing = Extract<EditorState["editing"], { kind: "cell" }>;

function fits(presentation: Presentation | null, sel: CellSelection): boolean {
  if (!presentation) return true;
  for (const slide of presentation.slides) {
    const o = allObjects(slide.objects).find((x) => x.id === sel.object);
    if (o) return o.content.type === "table" && selectionFits(o.content, sel);
  }
  return false;
}

const asSelection = (e: CellEditing): CellSelection => ({ object: e.object, row: e.row, col: e.col });

/** Поставить сторожа на хранилище редактора; вернуть отписку. */
export function installCellSelectionGuard(editor: StoreApi<EditorState>): () => void {
  let heldCell: CellSelection | null = null;
  let heldEditing: CellEditing | null = null;
  let own = false;

  const check = (s: EditorState, presentation: Presentation | null) => {
    const patch: Partial<EditorState> = {};
    if (s.activeCell && !fits(presentation, s.activeCell)) {
      heldCell = s.activeCell;
      patch.activeCell = null;
    }
    if (s.editing?.kind === "cell" && !fits(presentation, asSelection(s.editing))) {
      heldEditing = s.editing;
      patch.editing = null;
    }
    if (Object.keys(patch).length) {
      own = true;
      editor.setState(patch);
      own = false;
    }
  };

  const offEditor = editor.subscribe((s, prev) => {
    if (own) return;
    // Человек (или команда) выбрал что-то другое — отложенное больше не нужно.
    if (s.activeCell !== prev.activeCell || s.selectedObjects !== prev.selectedObjects) heldCell = null;
    if (s.editing !== prev.editing) heldEditing = null;
    if (s.activeCell !== prev.activeCell || s.editing !== prev.editing) check(editor.getState(), useDocument.getState().presentation);
  });

  const offDocument = useDocument.subscribe((d, prev) => {
    if (d.presentation === prev.presentation) return;
    const s = editor.getState();
    const back: Partial<EditorState> = {};
    if (heldCell && !s.activeCell && fits(d.presentation, heldCell)) back.activeCell = heldCell;
    if (heldEditing && !s.editing && fits(d.presentation, asSelection(heldEditing))) back.editing = heldEditing;
    if (back.activeCell) heldCell = null;
    if (back.editing) heldEditing = null;
    if (Object.keys(back).length) {
      own = true;
      editor.setState(back);
      own = false;
    }
    check(editor.getState(), d.presentation);
  });

  return () => {
    offEditor();
    offDocument();
  };
}
