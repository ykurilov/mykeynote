// Окно «Справка → Сочетания клавиш»: все сочетания строки меню по меню, с поиском.
// Список строит меню (`editor_shortcuts`), так что он всегда совпадает с ярлыками в меню. Esc закрывает.
import { invoke } from "@tauri-apps/api/core";
import { useEffect, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { filterShortcuts, groupShortcuts, type Shortcut } from "../logic/shortcuts";

let opened = false;
const listeners = new Set<() => void>();
const setOpened = (v: boolean) => {
  opened = v;
  listeners.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

/** Открыть окно «Сочетания клавиш». */
export function showShortcuts() {
  setOpened(true);
}

export function ShortcutsHost() {
  const open = useSyncExternalStore(subscribe, () => opened);
  return open ? createPortal(<Shortcuts onClose={() => setOpened(false)} />, document.body) : null;
}

function Shortcuts({ onClose }: { onClose: () => void }) {
  const [list, setList] = useState<Shortcut[] | null>(null);
  const [query, setQuery] = useState("");
  useEffect(() => {
    let alive = true;
    void invoke<Shortcut[]>("editor_shortcuts")
      .then((l) => alive && setList(l))
      .catch(() => alive && setList([]));
    return () => {
      alive = false;
    };
  }, []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  const groups = list ? groupShortcuts(filterShortcuts(list, query)) : [];
  return (
    <div className="layout-dialog__backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="layout-dialog shortcuts" role="dialog" aria-modal="true" aria-label="Сочетания клавиш">
        <h2 className="layout-dialog__title">Сочетания клавиш</h2>
        <input className="shortcuts__search" type="search" placeholder="Поиск" aria-label="Поиск команды" value={query} autoFocus onChange={(e) => setQuery(e.target.value)} />
        <div className="shortcuts__list">
          {groups.map((g) => (
            <section key={g.menu} aria-label={g.menu}>
              <h3 className="shortcuts__menu">{g.menu}</h3>
              {g.rows.map((s) => (
                <div key={s.item} className="shortcuts__row">
                  <span>{s.item}</span>
                  <kbd>{s.keys}</kbd>
                </div>
              ))}
            </section>
          ))}
          {list && !groups.length && <p className="replace-fonts__empty">Ничего не найдено.</p>}
        </div>
        <div className="layout-dialog__buttons">
          <button type="button" className="layout-dialog__primary" onClick={onClose}>
            Готово
          </button>
        </div>
      </div>
    </div>
  );
}
