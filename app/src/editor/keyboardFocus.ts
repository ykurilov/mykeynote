// Кольцо фокуса у кнопок, переключателей и списков инспектора — только с клавиатуры, как у Keynote.
// WebKit показывает его и после нажатия через специальные возможности macOS, поэтому смотрим, чем
// человек действовал последним: клавиша — `data-keyboard` на <html>, мышь или касание — снимаем.
let started = false;

export function trackKeyboardFocus(doc: Document = document) {
  if (started) return;
  started = true;
  const root = doc.documentElement;
  doc.addEventListener("keydown", (e) => {
    if (!e.metaKey && !e.ctrlKey) root.dataset.keyboard = "";
  }, true);
  doc.addEventListener("pointerdown", () => delete root.dataset.keyboard, true);
}
