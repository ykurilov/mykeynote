/** Щелчок в окне докладчика. Панель следующего слайда, как у Keynote 14: левой кнопкой вперёд, правой или ⌃-щелчком назад.
 * Текущий слайд, как у Keynote 14: любой щелчок левой или правой кнопкой на шаг назад, в том числе по надписи «Конец слайд-шоу».
 * Правая кнопка там тоже назад: так же, как в панели следующего слайда, она означает «назад».
 * Кнопки, ссылки, поля, видео и аудио, заметки, подписи панелей и пустое место не листают. */
export function presenterClick(
  e: { button: number; ctrlKey: boolean },
  target: Pick<Element, "closest"> | null,
): "next" | "prev" | null {
  const inNext = !!target?.closest?.(".presenter__pane--next .presenter__slot");
  const inCurrent = !!target?.closest?.(".presenter__pane--current .presenter__slot");
  if (!inNext && !inCurrent) return null;
  if (target!.closest("button, a, input, textarea, select, video, audio, [contenteditable='true']")) return null;
  if (e.button !== 0 && e.button !== 2) return null;
  if (inCurrent) return "prev";
  if (e.button === 2 || e.ctrlKey) return "prev";
  return "next";
}
