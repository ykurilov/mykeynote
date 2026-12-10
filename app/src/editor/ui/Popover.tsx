// Всплывающее окно под кнопкой и контекстное меню. Закрываются щелчком мимо и Esc.
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type ReactNode } from "react";
import { createPortal } from "react-dom";

import { closePopoverHost, focusPopoverHost, hostAlive, hostSettled, openPopoverHost, pagePoint, placePopoverHost, popoverWindowsEnabled, POPOVER_ARROW, reprepare, type PopoverHost } from "./popoverWindow";

/** Esc закрывает окно, где бы ни был фокус (как у Keynote). */
export function useEscapeKey(onClose: () => void) {
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, [onClose]);
}

function useDismiss(onClose: () => void) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const down = (e: PointerEvent) => {
      if (ref.current && !ref.current.contains(e.target as Node)) onClose();
    };
    window.addEventListener("pointerdown", down, true);
    window.addEventListener("blur", onClose);
    return () => {
      window.removeEventListener("pointerdown", down, true);
      window.removeEventListener("blur", onClose);
    };
  }, [onClose]);
  useEscapeKey(onClose);
  return ref;
}

interface PopoverProps {
  onClose: () => void;
  children: ReactNode;
  className?: string;
  align?: "center" | "left" | "right";
  style?: CSSProperties;
}

/** Всплывающее окно со стрелкой к кнопке. В программе — отдельное окно системы, как у Keynote. */
export function Popover(p: PopoverProps) {
  const [windowed, setWindowed] = useState(popoverWindowsEnabled);
  return windowed ? <WindowPopover {...p} onFail={() => setWindowed(false)} /> : <PagePopover {...p} />;
}

function PagePopover({ onClose, children, className, align = "center", style }: PopoverProps) {
  const ref = useDismiss(onClose);
  return (
    <div ref={ref} className={`popover popover--${align} ${className ?? ""}`} role="dialog" style={style}>
      {children}
    </div>
  );
}

const TYPING = "input, textarea, [contenteditable]:not([contenteditable=false])";

/**
 * Окно системы. На странице остаётся пустой двойник окна с теми же классами и местом: по нему
 * видно, где окно стояло бы на странице и где стрелка, — туда и ставится окно системы.
 */
function WindowPopover({ onClose, children, className, align = "center", style, onFail }: PopoverProps & { onFail: () => void }) {
  const [host, setHost] = useState<PopoverHost | null>(null);
  const [size, setSize] = useState<{ w: number; h: number } | null>(null);
  const [shift, setShift] = useState(0);
  /** Где стрелка: сверху тела, снизу или её нет. */
  const [arrowSide, setArrowSide] = useState<"top" | "bottom" | "none">("top");
  const ghost = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const placed = useRef("");
  const close = useRef(onClose);
  close.current = onClose;

  useLayoutEffect(() => {
    const h = openPopoverHost(() => close.current());
    if (!h) return onFail();
    setHost(h);
    // Окно догружает свою пустую страницу поверх первой — тогда готовим её заново. Пока она не
    // пришла, смотрим каждый кадр: окно проявится, только когда содержимое в ней.
    let check = 0;
    const tick = () => {
      setHost((cur) => (cur && !hostAlive(cur) ? reprepare(cur) : cur));
      check = window.setTimeout(tick, hostSettled(h) ? 200 : 16);
    };
    check = window.setTimeout(tick, 16);
    return () => {
      window.clearTimeout(check);
      closePopoverHost(h);
    };
    // Окно открывается один раз на всё время жизни.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  // Размер тела — по содержимому в окне.
  useLayoutEffect(() => {
    const el = body.current;
    if (!host || !el) return;
    const measure = () => setSize((s) => (s && s.w === el.offsetWidth && s.h === el.offsetHeight ? s : { w: el.offsetWidth, h: el.offsetHeight }));
    measure();
    const Observer = (host.win as Window & typeof globalThis).ResizeObserver ?? ResizeObserver;
    const ro = new Observer(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, [host]);

  // Место — по двойнику на странице, после каждой отрисовки (кнопка могла сдвинуться).
  useLayoutEffect(() => {
    const g = ghost.current;
    if (!host || !g || !size) return;
    const r = g.getBoundingClientRect();
    const before = getComputedStyle(g, "::before");
    const hasArrow = before.content !== "none" && before.display !== "none";
    const arrowLeft = parseFloat(before.left);
    const arrowTop = parseFloat(before.top);
    const frame = {
      left: r.left,
      top: r.top,
      width: r.width,
      height: r.height,
      arrowX: hasArrow && Number.isFinite(arrowLeft) ? arrowLeft : null,
      arrowDown: hasArrow && Number.isFinite(arrowTop) && arrowTop > r.height / 2,
    };
    const key = JSON.stringify(frame);
    if (key === placed.current) return;
    placed.current = key;
    setShift(placePopoverHost(host, frame));
    setArrowSide(frame.arrowX === null ? "none" : frame.arrowDown ? "bottom" : "top");
  });

  // Закрыть: щелчок в окне документа, Esc в любом из окон, программа ушла в фон.
  useEffect(() => {
    if (!host) return;
    const shut = () => close.current();
    const escape = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        shut();
      }
    };
    const blurred = () =>
      window.setTimeout(() => {
        if (!document.hasFocus() && !host.win.document.hasFocus()) shut();
      }, 100);
    const typing = (e: Event) => {
      if ((e.target as Element | null)?.closest?.(TYPING)) focusPopoverHost();
    };
    const d = host.win.document;
    window.addEventListener("pointerdown", shut, true);
    window.addEventListener("keydown", escape, true);
    window.addEventListener("blur", blurred);
    host.win.addEventListener("keydown", escape, true);
    host.win.addEventListener("blur", blurred);
    d.addEventListener("pointerdown", typing, true);
    d.addEventListener("focusin", typing, true);
    return () => {
      window.removeEventListener("pointerdown", shut, true);
      window.removeEventListener("keydown", escape, true);
      window.removeEventListener("blur", blurred);
      host.win.removeEventListener("keydown", escape, true);
      host.win.removeEventListener("blur", blurred);
      d.removeEventListener("pointerdown", typing, true);
      d.removeEventListener("focusin", typing, true);
    };
  }, [host]);

  // Поле в окне получило фокус при открытии (переименование) — окну нужна клавиатура.
  useEffect(() => {
    if (host?.win.document.activeElement?.closest(TYPING)) focusPopoverHost();
  });

  const arrow = arrowSide === "top" ? POPOVER_ARROW : 0;
  return (
    <>
      <div
        ref={ghost}
        aria-hidden
        className={`popover popover--${align} ${className ?? ""} popover--ghost`}
        style={{ ...style, ...(size ? { width: size.w, height: size.h, minHeight: 0, maxHeight: "none" } : null) }}
      />
      {host
        ? createPortal(
            <div
              ref={body}
              className={`popover popover--window popover--window-${arrowSide} ${className ?? ""}`}
              role="dialog"
              style={{ ...style, position: "absolute", left: 0, top: arrow, right: "auto", bottom: "auto", transform: "none", margin: 0, ["--arrow-shift" as string]: `${shift}px` }}
            >
              {children}
            </div>,
            host.root,
          )
        : null}
    </>
  );
}

export interface MenuItem {
  label: string;
  onSelect?: () => void;
  disabled?: boolean;
  /** Подменю: пункт раскрывает эти пункты. */
  items?: MenuEntry[];
  /** Пункт с галочкой: true — отмечен. */
  checked?: boolean;
  /** Системное подменю «Службы» macOS (подпись — `label`). */
  services?: boolean;
}

export type MenuEntry = MenuItem | "separator";

/**
 * Системное меню macOS в точке окна (в точках от левого верхнего угла; `from` — элемент, от
 * которого точка, если он во всплывающем окне),
 * как контекстные и выпадающие меню Keynote. Вне Tauri — ничего не делает.
 */
export async function popupMenu(items: MenuEntry[], x: number, y: number, from?: Element | null): Promise<void> {
  if (!("__TAURI_INTERNALS__" in window)) return;
  // Меню из всплывающего окна: точка — в точках страницы окна документа.
  ({ x, y } = pagePoint(from, x, y));
  const { Menu, MenuItem, CheckMenuItem, PredefinedMenuItem, Submenu } = await import("@tauri-apps/api/menu");
  const { LogicalPosition } = await import("@tauri-apps/api/dpi");
  type Built = Awaited<ReturnType<typeof MenuItem.new>> | Awaited<ReturnType<typeof CheckMenuItem.new>> | Awaited<ReturnType<typeof PredefinedMenuItem.new>> | Awaited<ReturnType<typeof Submenu.new>>;
  const build = (list: MenuEntry[]): Promise<Built[]> =>
    Promise.all(
      list.map(async (it): Promise<Built> =>
        it === "separator"
          ? PredefinedMenuItem.new({ item: "Separator" })
          : it.services
            ? PredefinedMenuItem.new({ item: "Services", text: it.label })
          : it.items
            ? Submenu.new({ text: it.label, enabled: !it.disabled, items: await build(it.items) })
            : it.checked !== undefined
              ? CheckMenuItem.new({ text: it.label, checked: it.checked, enabled: !it.disabled, action: it.onSelect })
              : MenuItem.new({ text: it.label, enabled: !it.disabled, action: it.onSelect }),
      ),
    );
  const menu = await Menu.new({ items: await build(items) });
  await menu.popup(new LogicalPosition(x, y));
  // Действие пункта приходит отдельным событием: меню освобождаем чуть позже.
  setTimeout(() => void menu.close(), 2000);
}

/** Контекстное меню в точке щелчка — системное, как в Keynote. */
export function ContextMenu({ x, y, items, onClose }: { x: number; y: number; items: MenuEntry[]; onClose: () => void }) {
  useEffect(() => {
    void popupMenu(items, x, y).finally(onClose);
    // Меню показывается один раз на каждое открытие.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  return null;
}
