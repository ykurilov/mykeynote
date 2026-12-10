// Правый край ленты слайдов: тянешь — лента и миниатюры меняют ширину,
// утянул далеко влево — лента прячется. Итог пишется в документ при отпускании.
// Спрятанная лента уходит вместе с краем, поэтому движение и отпускание
// слушаются на всём окне, пока кнопка мыши зажата.
import { useEditor } from "../editorState";
import { dragNavigator } from "../logic/navigatorWidth";
import { dragOutline, outlineOn } from "../logic/outline";
import { useDocument } from "../../core/store";
import { currentNavigatorWidth, saveNavigatorView } from "../navigatorView";

/** Тянуть край от точки `startX` до отпускания кнопки. */
function followPointer(startX: number, startWidth: number) {
  // В «Структуре» тянут колонку строк — у неё свои пределы ширины.
  const drag = outlineOn(useDocument.getState().documentPresentation?.view) ? dragOutline : dragNavigator;
  const move = (e: PointerEvent) => {
    const next = drag(startWidth, e.clientX - startX);
    const cur = useEditor.getState().navigatorDrag;
    if (cur?.width !== next.width || cur.hidden !== next.hidden) useEditor.setState({ navigatorDrag: next });
  };
  const finish = () => {
    stop();
    const drag = useEditor.getState().navigatorDrag;
    if (!drag) return;
    void saveNavigatorView(drag.width, drag.hidden).finally(() => useEditor.setState({ navigatorDrag: null }));
  };
  const stop = () => {
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", finish);
    window.removeEventListener("pointercancel", finish);
  };
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", finish);
  window.addEventListener("pointercancel", finish);
}

export function NavigatorResizer() {
  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.button !== 0) return;
    e.preventDefault();
    const width = currentNavigatorWidth();
    useEditor.setState({ navigatorDrag: { width, hidden: false } });
    followPointer(e.clientX, width);
    try {
      e.currentTarget.setPointerCapture(e.pointerId);
    } catch {
      // Указатель уже отпущен — тянуть нечего.
    }
  };

  return (
    <div
      className="navigator__resize"
      role="separator"
      aria-orientation="vertical"
      aria-label="Ширина ленты слайдов"
      onPointerDown={onPointerDown}
    />
  );
}
