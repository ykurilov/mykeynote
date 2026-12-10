// «Удалить стиль…» у стиля, которым пользуются абзацы, — лист поверх окна презентации, как у Keynote:
// замена выбирается из пустого списка, «OK» серая, пока стиль для замены не выбран.
import { useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";

import "../../../../password/password.css";

export function ListStyleDeleteSheet({ others, onDelete, onClose }: { others: string[]; onDelete: (replaceWith: string) => void; onClose: () => void }) {
  const [replaceWith, setReplaceWith] = useState("");
  // Фокус на листе, а не на списке: у Keynote список без синей рамки, Escape закрывает лист.
  const sheet = useRef<HTMLFormElement>(null);
  useEffect(() => sheet.current?.focus(), []);
  return createPortal(
    <div className="pw-overlay list-style-delete-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <form
        className="pw-sheet list-style-delete"
        role="dialog"
        aria-modal
        aria-label="Удалить стиль"
        tabIndex={-1}
        ref={sheet}
        onSubmit={(e) => {
          e.preventDefault();
          if (replaceWith) onDelete(replaceWith);
        }}
        onKeyDown={(e) => e.key === "Escape" && onClose()}
      >
        <p className="pw-sheet__title list-style-delete__title">Стиль, который Вы хотите удалить, используется в документе. Выберите стиль для замены:</p>
        <select className="list-style-delete__choice" aria-label="Стиль для замены" value={replaceWith} onChange={(e) => setReplaceWith(e.target.value)}>
          <option value="" disabled hidden />
          {others.map((n) => (
            <option key={n} value={n}>
              {n}
            </option>
          ))}
        </select>
        <div className="pw-sheet__buttons pw-sheet__buttons--plain list-style-delete__buttons">
          <button type="button" className="pw-btn" onClick={onClose}>
            Отменить
          </button>
          <button type="submit" className="pw-btn pw-btn--default" disabled={!replaceWith}>
            OK
          </button>
        </div>
      </form>
    </div>,
    document.body,
  );
}
