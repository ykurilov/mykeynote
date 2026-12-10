// Панель заметок докладчика: показана ли и какой высоты — из вида документа
// (в историю отмены не встаёт), пока край тянут — временная высота.
import { create } from "zustand";

import { useDocument } from "../core/store";
import { notesHeightOf, withNotes } from "./logic/notesPane";

/** Идёт правка заметок: инспектор показывает «Заметки докладчика», как у Keynote. */
export const useNotesFocus = create<{ editing: boolean }>(() => ({ editing: false }));

export const useNotesDrag = create<{ height: number | null }>(() => ({ height: null }));

export function useNotesView(): { shown: boolean; height: number } {
  const view = useDocument((s) => s.documentPresentation?.view);
  const drag = useNotesDrag((s) => s.height);
  return { shown: view?.notesShown ?? false, height: drag ?? notesHeightOf(view) };
}

/** Записать показ и высоту панели в вид документа. */
export function saveNotesView(shown: boolean, height?: number): Promise<unknown> {
  const doc = useDocument.getState();
  const current = doc.documentPresentation?.view;
  if (!current) return Promise.resolve(null);
  const h = height ?? current.notesHeight;
  const next = withNotes(current, { ...current, notesShown: shown, notesHeight: h });
  if (next.notesShown === current.notesShown && next.notesHeight === current.notesHeight) return Promise.resolve(null);
  return doc.execute({ type: "setView", view: next });
}

export function toggleNotes(): Promise<unknown> {
  return saveNotesView(!(useDocument.getState().documentPresentation?.view?.notesShown ?? false));
}

/** Набранное в заметках, но ещё не записанное (пауза после ввода): записать сейчас — перед отменой, повтором, сохранением. */
let pendingNotes: (() => Promise<unknown>) | null = null;
export function setNotesFlush(flush: (() => Promise<unknown>) | null): void {
  pendingNotes = flush;
}
export function flushNotes(): Promise<unknown> {
  return pendingNotes ? pendingNotes() : Promise.resolve(null);
}
