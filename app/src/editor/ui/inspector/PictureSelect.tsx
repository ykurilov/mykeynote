// Всплывающий список с картинками, как «Концы» и вид обводки у Keynote: в кнопке и
// в пунктах — рисунок, у отмеченного пункта галочка. Меню открывается так, чтобы
// отмеченный пункт лёг на кнопку; закрывается щелчком мимо, Esc и уходом из окна.
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { popupArrows } from "../controls";

export interface PictureOption<T extends string> {
  value: T;
  /** Название пункта для чтения с экрана и подсказки. */
  label: string;
  picture: ReactNode;
}

const ITEM_H = 24;
const PAD = 5;
const EDGE = 8;

export function PictureSelect<T extends string>({
  value,
  options,
  onChange,
  label,
  width,
  from = "chosen",
  mixedLabel,
}: {
  value: T | "mixed";
  options: PictureOption<T>[];
  onChange: (v: T) => void;
  label: string;
  width: number | string;
  /** Какой пункт ложится на кнопку: отмеченный (обычно) или первый — тогда меню идёт вниз, как список «Со свистом» у Keynote. */
  from?: "chosen" | "first";
  /** Подпись смешанного состояния, как в Keynote («Несколько направлений»). */
  mixedLabel?: string;
}) {
  const button = useRef<HTMLButtonElement>(null);
  const [open, setOpen] = useState<{ left: number; top: number; width: number } | null>(null);
  const current = options.find((o) => o.value === value);

  const show = () => {
    const r = button.current?.getBoundingClientRect();
    if (!r) return;
    const index = from === "first" ? 0 : Math.max(0, options.findIndex((o) => o.value === value));
    const menuW = Math.max(r.width, 100);
    const menuH = options.length * ITEM_H + 2 * PAD;
    const top = Math.min(Math.max(EDGE, r.top + r.height / 2 - PAD - index * ITEM_H - ITEM_H / 2), window.innerHeight - menuH - EDGE);
    // На целых пикселях: иначе образцы в пунктах ложатся между пикселями и края расплываются.
    setOpen({ left: Math.round(Math.min(r.left, window.innerWidth - menuW - EDGE)), top: Math.round(Math.max(EDGE, top)), width: Math.round(menuW) });
  };

  return (
    <>
      <button
        ref={button}
        type="button"
        className="popup popup--popup picture-select"
        style={{ width }}
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open !== null}
        title={current?.label}
        onClick={() => (open ? setOpen(null) : show())}
      >
        <span className="picture-select__value">{value === "mixed" ? (mixedLabel ?? "Несколько") : current?.picture}</span>
        <span className="popup__arrows" aria-hidden>
          {popupArrows}
        </span>
      </button>
      {open
        ? createPortal(
            <PictureMenu
              at={open}
              label={label}
              options={options}
              value={value}
              onClose={() => setOpen(null)}
              onChoose={(v) => {
                setOpen(null);
                if (v !== value) onChange(v);
              }}
              anchor={button.current}
            />,
            document.body,
          )
        : null}
    </>
  );
}

function PictureMenu<T extends string>({
  at,
  label,
  options,
  value,
  onClose,
  onChoose,
  anchor,
}: {
  at: { left: number; top: number; width: number };
  label: string;
  options: PictureOption<T>[];
  value: T | "mixed";
  onClose: () => void;
  onChoose: (v: T) => void;
  anchor: HTMLElement | null;
}) {
  const menu = useRef<HTMLDivElement>(null);
  const [hot, setHot] = useState(() => Math.max(0, options.findIndex((o) => o.value === value)));
  const hotRef = useRef(hot);
  hotRef.current = hot;

  useLayoutEffect(() => menu.current?.focus(), []);
  useEffect(() => {
    const down = (e: PointerEvent) => {
      const t = e.target as Node;
      if (menu.current?.contains(t)) return;
      // Щелчок по своей кнопке закроет меню её же обработчиком.
      if (anchor?.contains(t)) return;
      onClose();
    };
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") onClose();
      else if (e.key === "ArrowDown") setHot((h) => Math.min(options.length - 1, h + 1));
      else if (e.key === "ArrowUp") setHot((h) => Math.max(0, h - 1));
      else if (e.key === "Enter" || e.key === " ") onChoose(options[hotRef.current].value);
      else return;
      e.preventDefault();
      e.stopPropagation();
    };
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("keydown", key, true);
    window.addEventListener("blur", onClose);
    window.addEventListener("resize", onClose);
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("keydown", key, true);
      window.removeEventListener("blur", onClose);
      window.removeEventListener("resize", onClose);
    };
  }, [anchor, onChoose, onClose, options]);

  return (
    <div ref={menu} className="picture-menu" role="listbox" aria-label={label} tabIndex={-1} style={{ left: at.left, top: at.top, minWidth: at.width }}>
      {options.map((o, i) => (
        <div
          key={o.value}
          role="option"
          aria-selected={o.value === value}
          aria-label={o.label}
          title={o.label}
          className={`picture-menu__item ${i === hot ? "picture-menu__item--hot" : ""}`}
          onPointerEnter={() => setHot(i)}
          onClick={() => onChoose(o.value)}
        >
          {o.value === value ? (
            <svg className="picture-menu__check" width="12" height="11" viewBox="0 0 12 11" aria-hidden>
              <path d="M1.5 6 4.5 9.5 10.5 1.5" />
            </svg>
          ) : null}
          {o.picture}
        </div>
      ))}
    </div>
  );
}
