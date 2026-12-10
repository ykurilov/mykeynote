// Окно «Сочетания клавиш» показа в окне (? или кнопка на полоске), как у Keynote 14.5 (кадр 05.12):
// отдельное тёмное окно 520×874, разделы сворачиваются, «Навигация» открыта сразу.
// Раздела «Фильмы» (K, J, L, I, O) нет: этих клавиш у нас пока нет.
// Окно забирает фокус, но клавиши, как у Keynote, действуют на показ: справка передаёт их окну,
// которое её открыло (`?from=`), а то разыгрывает их как свои.
import { emitTo } from "@tauri-apps/api/event";
import { useEffect, useState } from "react";

import { any, chord, KeyCaps, type Keys } from "./ShortcutsHelp";
import { FORWARD_KEY_EVENT } from "./shortcutsWindowLink";
import "./show.css";

export { listenForwardedKeys } from "./shortcutsWindowLink";

type Section = { title: string; rows: [Keys, string][] };

const SECTIONS: Section[] = [
  {
    title: "Навигация",
    rows: [
      [any("→", "↓"), "Вперед, к следующей анимации"],
      [any("["), "Вернуться к предыдущей анимации"],
      [any("]"), "Вперед, пропустив анимацию"],
      [chord("Shift", "↓"), "Вперед, к следующему слайду"],
      [any("←", "↑"), "Вернуться к предыдущему слайду"],
      [any("Home"), "Перейти к первому слайду"],
      [any("Конец"), "Перейти к последнему слайду"],
      [any("Z"), "Возвращаться через уже просмотренные слайды"],
    ],
  },
  {
    title: "Вид",
    rows: [
      [any("ESC"), "Завершить режим презентации"],
      [any("?"), "Показать или скрыть окно сочетаний клавиш"],
      [any("H"), "Скрыть презентацию и переключить на последнее использованное приложение"],
      [any("F"), "Приостановить презентацию. Нажмите любую клавишу, чтобы возобновить"],
      [any("B"), "Приостановить презентацию и показать черный экран"],
      [any("W"), "Приостановить презентацию и показать белый экран"],
      [any("C"), "Показать или скрыть указатель (курсор стрелкой)"],
      [any("S"), "Показать текущий номер слайда"],
    ],
  },
  {
    title: "Окно экрана докладчика",
    rows: [
      [any("R"), "Сбросить таймер"],
      [any("U"), "Прокрутить вверх в заметках"],
      [any("D"), "Прокрутить вниз в заметках"],
      [chord("⌘", "+"), "Увеличить размер шрифта заметки"],
      [chord("⌘", "-"), "Уменьшить размер шрифта заметки"],
      [any("Слайд №"), "Открыть навигатор слайдов"],
      [any("Return"), "Перейти к текущему слайду в навигаторе слайдов"],
    ],
  },
];

function Chevron({ open }: { open: boolean }) {
  return (
    <svg className="show-keys__chevron" viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
      <path d={open ? "M1 3l4 4 4-4" : "M3 1l4 4-4 4"} fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

export function ShortcutsWindow() {
  const [open, setOpen] = useState<Record<string, boolean>>({ [SECTIONS[0].title]: true });

  useEffect(() => {
    const from = new URLSearchParams(window.location.search).get("from");
    const onKey = (e: KeyboardEvent) => {
      if (!from) return;
      e.preventDefault();
      const { key, code, shiftKey, metaKey, altKey, ctrlKey } = e;
      void emitTo(from, FORWARD_KEY_EVENT, { key, code, shiftKey, metaKey, altKey, ctrlKey }).catch((err) => console.error(err));
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="show-keys">
      {SECTIONS.map((s) => {
        const expanded = !!open[s.title];
        return (
          <section key={s.title} className="show-keys__section">
            <button type="button" className="show-keys__header" aria-expanded={expanded} onClick={() => setOpen((o) => ({ ...o, [s.title]: !expanded }))}>
              <Chevron open={expanded} />
              <span>{s.title}</span>
            </button>
            {expanded && (
              <div className="show-keys__body">
                {s.rows.map(([keys, label]) => (
                  <div className="show-keys__row" key={label}>
                    <KeyCaps keys={keys} />
                    <span>{label}</span>
                  </div>
                ))}
              </div>
            )}
          </section>
        );
      })}
    </div>
  );
}
