// Список эффектов, как у Keynote: всплывающая панель со стрелкой под кнопкой
// «Добавить эффект» / «Изменить», шириной во всю колонку инспектора.
// Клавиши (стрелки, Return, Esc, буквы) панель забирает себе, чтобы они не доходили до холста.
import { useEffect, useRef, useState, useSyncExternalStore, type MouseEvent } from "react";
import { createPortal } from "react-dom";
import type { MenuEntry, MenuItem } from "../Popover";

interface Opened {
  items: MenuEntry[];
  /** Остриё стрелки: середина кнопки и 5 т ниже неё. */
  tipX: number;
  tipY: number;
  left: number;
  width: number;
}

let opened: Opened | null = null;
const listeners = new Set<() => void>();
const setOpened = (next: Opened | null) => {
  opened = next;
  listeners.forEach((l) => l());
};
const subscribe = (l: () => void) => {
  listeners.add(l);
  return () => listeners.delete(l);
};

/** Открыть список под кнопкой. Неактивный пункт без галочки — заголовок группы. */
export function pickEffect(e: MouseEvent<HTMLElement>, items: MenuEntry[]) {
  const button = e.currentTarget.getBoundingClientRect();
  const column = (e.currentTarget.closest(".inspector") ?? e.currentTarget).getBoundingClientRect();
  setOpened({
    items,
    tipX: button.left + button.width / 2,
    tipY: button.bottom + 5,
    left: column.left + 5,
    width: column.width - 11,
  });
}

const isHeader = (it: MenuItem) => !!it.disabled && it.checked === undefined;
const ARROW_HEIGHT = 10;
const BOTTOM_MARGIN = 31;

export function EffectPickerHost() {
  const state = useSyncExternalStore(subscribe, () => opened);
  return state ? createPortal(<EffectPicker key={`${state.tipX}:${state.tipY}`} state={state} />, document.body) : null;
}

function EffectPicker({ state }: { state: Opened }) {
  const close = () => setOpened(null);
  const panel = useRef<HTMLDivElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const choosable = state.items.flatMap((it, i) => (it !== "separator" && !it.disabled ? [i] : []));
  const [hot, setHot] = useState<number | null>(null);
  const hotRef = useRef(hot);
  hotRef.current = hot;
  const [more, setMore] = useState({ up: false, down: false });
  const typed = useRef({ text: "", at: 0 });

  const choose = (i: number) => {
    const it = state.items[i];
    close();
    if (it !== "separator") it.onSelect?.();
  };

  const measure = () => {
    const l = list.current;
    if (l) setMore({ up: l.scrollTop > 0, down: l.scrollTop + l.clientHeight < l.scrollHeight - 1 });
  };

  useEffect(() => {
    // Отмеченный пункт — в поле зрения, как у Keynote.
    list.current?.querySelector(".effect-picker__item--checked")?.scrollIntoView({ block: "nearest" });
    measure();
    const down = (e: PointerEvent) => {
      if (panel.current && !panel.current.contains(e.target as Node)) close();
    };
    const key = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") return close();
      if (e.key === "Enter") return hotRef.current !== null ? choose(hotRef.current) : close();
      if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        const step = e.key === "ArrowDown" ? 1 : -1;
        return setHot((h) => {
          const at = h === null ? (step > 0 ? -1 : choosable.length) : choosable.indexOf(h);
          return choosable[Math.max(0, Math.min(choosable.length - 1, at + step))] ?? null;
        });
      }
      if (e.key.length === 1 && !e.metaKey && !e.ctrlKey) {
        const now = Date.now();
        typed.current = { text: (now - typed.current.at < 1000 ? typed.current.text : "") + e.key.toLowerCase(), at: now };
        const found = choosable.find((i) => {
          const it = state.items[i];
          return it !== "separator" && it.label.toLowerCase().startsWith(typed.current.text);
        });
        if (found !== undefined) setHot(found);
      }
    };
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("keydown", key, true);
    window.addEventListener("blur", close);
    window.addEventListener("resize", close);
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", close);
      window.removeEventListener("resize", close);
    };
    // Список не меняется, пока панель открыта.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (hot !== null) list.current?.querySelector(`[data-index="${hot}"]`)?.scrollIntoView({ block: "nearest" });
  }, [hot]);

  const top = state.tipY + ARROW_HEIGHT;
  return (
    <div
      ref={panel}
      className="effect-picker"
      role="listbox"
      style={{ left: state.left, top, width: state.width, maxHeight: window.innerHeight - BOTTOM_MARGIN - top }}
    >
      <svg className="effect-picker__arrow" style={{ left: state.tipX - state.left - 15 }} width="30" height="11" viewBox="0 0 30 11" aria-hidden>
        <path d="M0 11C7 11 11.5 1 15 1s8 10 15 10" />
      </svg>
      <div ref={list} className="effect-picker__list" onScroll={measure}>
        {state.items.map((it, i) =>
          it === "separator" ? (
            <div key={i} className="effect-picker__separator" />
          ) : isHeader(it) ? (
            <div key={i} className="effect-picker__header">
              {it.label}
            </div>
          ) : (
            <div
              key={i}
              data-index={i}
              role="option"
              aria-selected={it.checked === true}
              aria-disabled={it.disabled || undefined}
              className={`effect-picker__item ${it.checked ? "effect-picker__item--checked" : ""} ${hot === i ? "effect-picker__item--hot" : ""}`}
              onPointerEnter={() => !it.disabled && setHot(i)}
              onPointerLeave={() => setHot((h) => (h === i ? null : h))}
              onClick={() => !it.disabled && choose(i)}
            >
              {it.checked ? (
                <svg className="effect-picker__check" width="12" height="11" viewBox="0 0 12 11" aria-hidden>
                  <path d="M1.5 6 4.5 9.5 10.5 1.5" />
                </svg>
              ) : null}
              {it.label}
            </div>
          ),
        )}
      </div>
      {more.up ? <Chevron up /> : null}
      {more.down ? <Chevron /> : null}
    </div>
  );
}

function Chevron({ up }: { up?: boolean }) {
  return (
    <div className={`effect-picker__more ${up ? "effect-picker__more--up" : ""}`} aria-hidden>
      <svg width="14" height="8" viewBox="0 0 14 8">
        <path d={up ? "M1 7 7 1l6 6" : "M1 1l6 6 6-6"} />
      </svg>
    </div>
  );
}
