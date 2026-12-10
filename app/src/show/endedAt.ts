import { useDocument } from "../core/store";
import type { SlideId } from "../core/types";

/** Куда показ дошёл к выходу: документ и последний показанный слайд. */
export interface ShowEndedAt {
  doc: string;
  slide: SlideId;
}

/**
 * Как у Keynote 14.5: после выхода из показа редактор встаёт на последний показанный слайд.
 * Чужой документ не трогаем; слайд, удалённый во время показа (например агентом), не выбираем.
 * Возвращает, это ли окно возвращается с показа: тогда оно сообщит, когда нарисуется.
 */
export function selectLastShownSlide(at: ShowEndedAt): boolean {
  const { doc, presentation, selectSlide } = useDocument.getState();
  if (doc !== at.doc) return false;
  if (presentation?.slides.some((s) => s.id === at.slide)) selectSlide(at.slide);
  return true;
}
