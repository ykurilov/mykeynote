// Окно «Сочетания клавиш» во время показа (клавиша ? или кнопка на полоске), как в Keynote 14.5:
// тёмная панель в две колонки, клавиши — серыми плашками слева от подписи (замер kctl 05.12).
// Раздела «Фильмы» (K, J, L, I, O) нет: этих клавиш у нас пока нет.
import { useEffect } from "react";

/** Клавиши строки: плашки через «,» (любая из) или «+» (вместе). */
export type Keys = { any: string[] } | { chord: string[] };
type Row = [Keys, string];
type Section = { title: string; rows: Row[] };

export const any = (...k: string[]): Keys => ({ any: k });
export const chord = (...k: string[]): Keys => ({ chord: k });

const LEFT: Section[] = [
  {
    title: "Навигация",
    rows: [
      [any("→", "↓"), "Вперед, к следующей анимации"],
      [any("["), "Вернуться к предыдущей анимации"],
      [any("]"), "Вперед, пропустив анимацию"],
      [chord("Shift", "↓"), "Вперед, к следующему слайду"],
      [any("←", "↑"), "Вернуться к предыдущему слайду"],
      [any("Home"), "Перейти к первому слайду"],
      [any("End"), "Перейти к последнему слайду"],
      [any("Z"), "Возвращаться через уже просмотренные слайды"],
    ],
  },
  {
    title: "Другие",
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
];

const RIGHT: Section[] = [
  {
    title: "Навигатор слайдов",
    rows: [
      [any("Слайд №"), "Открыть навигатор слайдов"],
      [any("+"), "Перейти к следующему слайду в навигаторе слайдов"],
      [any("-"), "Перейти к предыдущему слайду в навигаторе слайдов"],
      [any("Клавиша Return"), "Перейти к текущему слайду в навигаторе слайдов"],
      [any("ESC"), "Закрыть навигатор слайдов"],
    ],
  },
  {
    title: "Экран докладчика",
    rows: [
      [any("X"), "Поменять местами экран слайд-шоу и экран докладчика"],
      [any("R"), "Сбросить таймер"],
      [any("U"), "Прокрутить вверх в заметках"],
      [any("D"), "Прокрутить вниз в заметках"],
      [chord("⌘", "+"), "Увеличить размер шрифта заметки"],
      [chord("⌘", "-"), "Уменьшить размер шрифта заметки"],
    ],
  },
];

export function KeyCaps({ keys }: { keys: Keys }) {
  const caps = "any" in keys ? keys.any : keys.chord;
  const joint = "any" in keys ? "," : "+";
  return (
    <span className="show-help__keys">
      {caps.map((k, i) => (
        <span key={k} className="show-help__keypart">
          {i > 0 && <span className={`show-help__joint${joint === "+" ? " show-help__joint--plus" : ""}`}>{joint}</span>}
          <kbd className={k.length > 1 ? "show-help__cap--wide" : undefined}>{k}</kbd>
        </span>
      ))}
    </span>
  );
}

function Column({ sections }: { sections: Section[] }) {
  return (
    <div className="show-help__column">
      {sections.map((s) => (
        <section key={s.title}>
          <h3>{s.title}</h3>
          {s.rows.map(([keys, label]) => (
            <div className="show-help__row" key={label}>
              <KeyCaps keys={keys} />
              <span>{label}</span>
            </div>
          ))}
        </section>
      ))}
    </div>
  );
}

export function ShortcutsHelp({ onClose }: { onClose: () => void }) {
  useEffect(() => {
    // Пока окно открыто, Esc и ? закрывают его, а не показ.
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" || e.key === "?" || e.key === "/" || e.key === ",") {
        e.preventDefault();
        e.stopImmediatePropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  return (
    <div className="show-help" role="dialog" aria-label="Сочетания клавиш" onMouseDown={(e) => e.stopPropagation()}>
      <button type="button" className="show-help__close" aria-label="Закрыть" onClick={onClose}>
        <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
          <path d="M1 1l8 8M9 1 1 9" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" />
        </svg>
      </button>
      <div className="show-help__title">Сочетания клавиш</div>
      <div className="show-help__body">
        <Column sections={LEFT} />
        <Column sections={RIGHT} />
      </div>
    </div>
  );
}
