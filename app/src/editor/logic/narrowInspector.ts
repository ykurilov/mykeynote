// Правая панель (инспектор) в узком окне, как у Keynote: окно сузили до порога — панель
// прячется, окно снова шире — возвращается та же вкладка. Панель, которую закрыл сам человек,
// рост окна не открывает.
import type { InspectorTab } from "../editorState";

/** Ширина окна (пт), на которой и уже Keynote прячет правую панель; с 811 она видна и сама возвращается (замер s23b). */
export const INSPECTOR_HIDE_WIDTH = 810;

export type NarrowInspector = { width: number; inspector: InspectorTab | null; hiddenByWidth: InspectorTab | null };

export function inspectorOnResize(s: NarrowInspector): NarrowInspector {
  const narrow = s.width <= INSPECTOR_HIDE_WIDTH;
  if (narrow && s.inspector && !s.hiddenByWidth) return { ...s, inspector: null, hiddenByWidth: s.inspector };
  if (!narrow && s.hiddenByWidth) return { ...s, inspector: s.inspector ?? s.hiddenByWidth, hiddenByWidth: null };
  return s;
}
