// Окно показа не даёт себе заснуть: пока на экране ничего не меняется, WebKit перестаёт обновлять окно,
// и на загруженном Mac первый кадр перехода после щелчка выходит с опозданием до секунды — переход «застывает»,
// а потом прыгает в середину. Невидимая точка в углу меняется каждый кадр, и окно всё время готово рисовать.
export function keepShowAwake(doc: Document): () => void {
  const dot = doc.createElement("div");
  Object.assign(dot.style, { position: "fixed", right: "0", bottom: "0", width: "1px", height: "1px", background: "#000", opacity: "0.01", zIndex: "2147483647", pointerEvents: "none" });
  doc.body.appendChild(dot);
  const win = doc.defaultView ?? window;
  let odd = false;
  let raf = 0;
  const step = () => {
    odd = !odd;
    dot.style.opacity = odd ? "0.02" : "0.01";
    raf = win.requestAnimationFrame(step);
  };
  raf = win.requestAnimationFrame(step);
  return () => {
    win.cancelAnimationFrame(raf);
    dot.remove();
  };
}
