// Всплывающее окно отдельным окном системы, как NSPopover у Keynote: окно может выйти за край
// окна программы. Страница открывает пустое окно (`window.open`), переносит в него свои стили
// и рисует содержимое через портал React; окно ставит на место и обводит системным материалом
// Rust (windows/popover_window.rs).
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";

/** Высота стрелки над телом окна, в точках. */
export const POPOVER_ARROW = 10;
/** Половина ширины стрелки у основания (форма — в editor.css и popover_window.rs). */
const POPOVER_ARROW_HALF = 14;
/** Скругление тела окна, как у NSPopover. */
export const POPOVER_RADIUS = 10;
/** От края экрана окно держится на этом расстоянии. */
const SCREEN_MARGIN = 8;


export interface PopoverHost {
  win: Window;
  root: HTMLElement;
}

/** Где сейчас стоит окно (левый верхний угол в точках страницы), его метка (`about:blank#метка`),
 *  как его зовут в Tauri и что делать, если его закрыли не мы. */
/** `root` — место содержимого в странице окна; `revealed` — окно уже проявлено. */
const frames = new Map<Window, { x: number; y: number; token: string; label: string | null; gone: () => void; root: HTMLElement | null; revealed: boolean }>();
let opened = 0;

/**
 * Рабочая область экрана окна документа — от Rust (у WKWebView нет `screen.availLeft/availTop`,
 * на втором мониторе область главного экрана была бы чужой): от угла страницы и где была страница.
 */
let screenArea: { left: number; top: number; width: number; height: number; screenX: number; screenY: number } | null = null;

function refreshScreenArea() {
  void invoke<[number, number, number, number] | null>("window_popover_area")
    .then((a) => {
      if (a) screenArea = { left: a[0], top: a[1], width: a[2], height: a[3], screenX: window.screenX, screenY: window.screenY };
    })
    .catch(() => {});
}

/** Рабочую область знаем заранее и обновляем, когда окно переезжает или меняет масштаб экрана. */
let watching = false;
function watchScreenArea() {
  if (watching || !popoverWindowsEnabled()) return;
  watching = true;
  refreshScreenArea();
  try {
    const w = getCurrentWindow();
    void w.onMoved(refreshScreenArea).catch(() => {});
    void w.onScaleChanged(refreshScreenArea).catch(() => {});
  } catch {
    // Окно Tauri недоступно (тесты) — область по screen.
  }
  // Окно закрыто не страницей (Rust заменил его новым) — закрыть на странице именно его.
  void listen<string>("popover-gone", (e) => {
    for (const f of Array.from(frames.values())) if (f.token === e.payload || f.label === e.payload) f.gone();
  }).catch(() => {});
}

/** Всплывающие окна отдельными окнами — только в программе (в тестах и браузере — внутри страницы). */
export function popoverWindowsEnabled(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

// Рабочую область экрана узнаём, как только открылось окно документа: первое всплывающее окно
// на втором мониторе уже встанет по ней.
watchScreenArea();

/** Открыто ли сейчас всплывающее окно отдельным окном. */
export function popoverWindowOpen(): boolean {
  return frames.size > 0;
}

/** Где может стоять всплывающее окно, в точках страницы: в программе — весь экран окна, иначе окно. */
export function popoverArea(): { left: number; top: number; right: number; bottom: number } {
  if (!popoverWindowsEnabled()) return { left: 0, top: 0, right: window.innerWidth, bottom: window.innerHeight };
  if (screenArea) {
    // Окно могло сдвинуться после замера: поправка на его сдвиг.
    const left = screenArea.left - (window.screenX - screenArea.screenX);
    const top = screenArea.top - (window.screenY - screenArea.screenY);
    return { left, top, right: left + screenArea.width, bottom: top + screenArea.height };
  }
  const s = window.screen as Screen & { availLeft?: number; availTop?: number };
  const left = (s.availLeft ?? 0) - window.screenX;
  const top = (s.availTop ?? 0) - window.screenY;
  return { left, top, right: left + s.availWidth, bottom: top + s.availHeight };
}

/** Точка элемента во всплывающем окне — в точках страницы окна документа (для меню и мест). */
export function pagePoint(from: Element | null | undefined, x: number, y: number): { x: number; y: number } {
  const view = from?.ownerDocument.defaultView;
  const f = view && view !== window ? frames.get(view) : undefined;
  return f ? { x: x + f.x, y: y + f.y } : { x, y };
}

function styleText(): string {
  let css = "";
  for (const sheet of Array.from(document.styleSheets)) {
    try {
      for (const rule of Array.from(sheet.cssRules)) css += rule.cssText + "\n";
    } catch {
      // Чужой лист без доступа к правилам — пропускаем.
    }
  }
  return css + "html, body { margin: 0; padding: 0; background: transparent !important; overflow: hidden; }\n";
}

function prepare(win: Window): HTMLElement {
  const d = win.document;
  for (const a of Array.from(document.documentElement.attributes)) d.documentElement.setAttribute(a.name, a.value);
  const style = d.createElement("style");
  style.textContent = styleText();
  d.head.replaceChildren(style);
  // Высоту списков (`--page-vh`) считаем от окна документа, а не от маленького окна.
  d.documentElement.style.setProperty("--page-vh", `${window.innerHeight}px`);
  const root = d.createElement("div");
  root.className = "popover-window";
  d.body.className = document.body.className;
  d.body.replaceChildren(root);
  return root;
}

/** Открыть пустое окно и подготовить в нём место для содержимого. Не открылось — null.
 *  `gone` — окно закрыли не мы (его заменило новое): страница закрывает своё. */
export function openPopoverHost(gone: () => void = () => {}): PopoverHost | null {
  watchScreenArea();
  refreshScreenArea();
  // Метка окна: по ней Rust закрывает окно, даже если его имя до страницы ещё не дошло.
  const token = `${Date.now().toString(36)}-${++opened}`;
  const win = window.open(`about:blank#${token}`, "_blank", "popup,width=1,height=1");
  if (!win) return null;
  const f = { x: 0, y: 0, token, label: null, gone, root: null as HTMLElement | null, revealed: false };
  frames.set(win, f);
  f.root = prepare(win);
  return { win, root: f.root };
}

/** Страница окна могла смениться (окно догрузило пустую страницу) — подготовить заново. */
export function hostAlive(h: PopoverHost): boolean {
  return h.root.isConnected && h.root.ownerDocument === h.win.document;
}

export function reprepare(h: PopoverHost): PopoverHost {
  const root = prepare(h.win);
  const f = frames.get(h.win);
  if (f) f.root = root;
  return { win: h.win, root };
}

/** В окне уже своя страница (`about:blank#метка`), а не пустая первая: её окно больше не сменит. */
export function hostSettled(h: PopoverHost): boolean {
  const f = frames.get(h.win);
  return !!f && settled(h.win, f.token);
}

function settled(win: Window, token: string): boolean {
  try {
    return win.location.hash === `#${token}`;
  } catch {
    return false;
  }
}

export function closePopoverHost(h: PopoverHost) {
  const f = frames.get(h.win);
  if (!f) return;
  frames.delete(h.win);
  // Имени может ещё не быть: Rust найдёт окно этого документа по метке.
  void invoke("window_popover_close", { token: f.token, label: f.label }).catch(() => {});
}

export interface PopoverFrame {
  /** Тело окна в точках страницы окна документа. */
  left: number;
  top: number;
  width: number;
  height: number;
  /** Кончик стрелки от левого края тела; null — окно без стрелки. */
  arrowX: number | null;
  /** Стрелка снизу (окно над кнопкой). */
  arrowDown: boolean;
}

/** Окно с телом `f` — поставить: у края экрана тело сдвигается внутрь, стрелка остаётся над кнопкой.
 *  Возвращает сдвиг тела по горизонтали. */
export function placePopoverHost(h: PopoverHost, f: PopoverFrame): number {
  if (!(f.width >= 1 && f.height >= 1)) return 0;
  const area = popoverArea();
  const left = Math.max(area.left + SCREEN_MARGIN, Math.min(f.left, area.right - SCREEN_MARGIN - f.width));
  const shift = left - f.left;
  const arrow = f.arrowX === null ? 0 : POPOVER_ARROW;
  const x = left;
  const y = f.arrowDown ? f.top : f.top - arrow;
  const prev = frames.get(h.win);
  if (!prev) return shift;
  prev.x = x;
  prev.y = y;
  void invoke<string | null>("window_popover_place", {
    x,
    y,
    width: f.width,
    height: f.height + arrow,
    arrowX: f.arrowX === null ? 0 : Math.max(POPOVER_RADIUS + POPOVER_ARROW_HALF, Math.min(f.arrowX - shift, f.width - POPOVER_RADIUS - POPOVER_ARROW_HALF)),
    arrowTop: f.arrowX === null ? 0 : f.arrowDown ? -arrow : arrow,
    radius: POPOVER_RADIUS,
  })
    .then((label) => {
      const now = frames.get(h.win);
      if (!now) return;
      now.label = label;
      revealWhenPainted(h.win);
    })
    .catch(() => {});
  return shift;
}

/** Окно показано прозрачным; проявить, когда в нём своя страница с содержимым и она нарисовала
 *  два кадра. Пустая первая страница окна сменяется своей позже — нарисованное в ней пропадёт,
 *  поэтому её не показываем. Позже REVEAL_LATEST мс проявляем в любом случае: окно не должно пропасть. */
const REVEAL_LATEST = 1000;
/** Кадры в прозрачном окне могут не идти: два кадра ждём не дольше этого. */
const FRAMES_LATEST = 150;
const SETTLE_POLL = 16;
function revealWhenPainted(win: Window) {
  const start = Date.now();
  const drawn = () => {
    const f = frames.get(win);
    if (!f?.root || !settled(win, f.token)) return false;
    return f.root.isConnected && f.root.ownerDocument === win.document && f.root.childNodes.length > 0;
  };
  const reveal = (force: boolean): void => {
    const f = frames.get(win);
    if (!f || f.revealed) return;
    if (!force && !drawn()) return attempt();
    f.revealed = true;
    void invoke("window_popover_reveal").catch(() => {});
  };
  const attempt = (): void => {
    const f = frames.get(win);
    if (!f || f.revealed) return;
    const late = Date.now() - start >= REVEAL_LATEST;
    if (late) return reveal(true);
    if (!drawn()) return void window.setTimeout(attempt, SETTLE_POLL);
    let waited = false;
    const once = () => {
      if (waited) return;
      waited = true;
      reveal(false);
    };
    try {
      win.requestAnimationFrame(() => win.requestAnimationFrame(once));
    } catch {
      // Окно уже закрыто.
    }
    window.setTimeout(once, FRAMES_LATEST);
  };
  attempt();
}

/** Окно примет ввод с клавиатуры (поле в окне): как у NSPopover, окно документа остаётся главным. */
export function focusPopoverHost() {
  void invoke("window_popover_focus").catch(() => {});
}
