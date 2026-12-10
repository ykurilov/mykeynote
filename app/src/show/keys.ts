// Клавиши показа и докладчика — как в Keynote 14.5 (окно «Сочетания клавиш», замер kctl2 05.12).
// Чистая функция: клавиша → команда. Что делать с командой, решает окно.
import type { NavAction } from "./navigation";

/** Команды, которые выполняет окно показа или докладчика, а не ход показа. */
export type LocalCommand =
  | { pause: "black" | "white" | "freeze" }
  | "resume"
  | "pointer"
  | "slideNumber"
  | "hide"
  | "swap"
  | "resetTimer"
  | "notesUp"
  | "notesDown"
  | "fontUp"
  | "fontDown"
  | "help"
  | "navigator";

export type ShowCommand = NavAction | LocalCommand;

export interface KeyInput {
  key: string;
  shiftKey?: boolean;
  metaKey?: boolean;
  ctrlKey?: boolean;
  altKey?: boolean;
}

/** Русская раскладка: буква на месте английской (й→q, и→b …). */
const RU_TO_EN: Record<string, string> = {
  й: "q", ц: "w", у: "e", к: "r", е: "t", н: "y", г: "u", ш: "i", щ: "o", з: "p", х: "[", ъ: "]",
  ф: "a", ы: "s", в: "d", а: "f", п: "g", р: "h", о: "j", л: "k", д: "l",
  я: "z", ч: "x", с: "c", м: "v", и: "b", т: "n", ь: "m", ю: ".",
};

const NAV_KEYS: Record<string, ShowCommand> = {
  ArrowRight: "next",
  " ": "next",
  Enter: "next",
  n: "next",
  PageDown: "next",
  ArrowDown: "next",
  "[": "prev",
  p: "prev",
  PageUp: "prev",
  Backspace: "prev",
  Delete: "prev",
  "]": "skipNext",
  ArrowLeft: "prevSlide",
  ArrowUp: "prevSlide",
  z: "back",
  Home: "first",
  End: "last",
  Escape: "end",
  q: "end",
  ".": "end",
  b: { pause: "black" },
  w: { pause: "white" },
  f: { pause: "freeze" },
  c: "pointer",
  s: "slideNumber",
  h: "hide",
  x: "swap",
  r: "resetTimer",
  u: "notesUp",
  d: "notesDown",
  "?": "help",
  "/": "help",
  "-": "navigator",
};

/**
 * Клавиша → команда. `buffer` — номер в поле навигатора слайдов: непустой — навигатор открыт.
 * `paused` — показ на паузе (B, W, F): любая клавиша возобновляет. `slideCount` — сколько слайдов
 * в колоде: до него навигатор листает «+» и «↓».
 */
export function showKey(input: KeyInput, buffer: string, paused: boolean, slideCount = Infinity): { command: ShowCommand | null; buffer: string } {
  const lower = input.key.length === 1 ? input.key.toLowerCase() : input.key;
  const key = RU_TO_EN[lower] ?? lower;
  if (paused) return { command: "resume", buffer: "" };
  if (input.metaKey || input.ctrlKey) {
    if (key === "=" || key === "+") return { command: "fontUp", buffer };
    if (key === "-") return { command: "fontDown", buffer };
    return { command: null, buffer };
  }
  if (/^[0-9]$/.test(key)) return { command: null, buffer: (buffer + key).slice(-4) };
  // Открытый навигатор забирает клавиши, кроме Q: она и тут завершает показ (замер kpn 05.12).
  if (buffer && key === "q") return { command: "end", buffer: "" };
  if (buffer) return { command: key === "Enter" ? { goTo: Number(buffer) } : null, buffer: navigatorField(key, buffer, slideCount) };
  if (input.shiftKey) {
    if (key === "ArrowRight") return { command: "skipNext", buffer: "" };
    if (key === "ArrowLeft" || key === "PageUp") return { command: "prevSlide", buffer: "" };
    if (key === "ArrowDown" || key === "PageDown") return { command: "nextSlide", buffer: "" };
  }
  const command = NAV_KEYS[key] ?? null;
  return { command, buffer: "" };
}

/** Поле навигатора после клавиши: «+»/«↓» и «−»/«↑» листают в пределах колоды, Return и Esc закрывают. */
function navigatorField(key: string, buffer: string, slideCount: number): string {
  const n = Number(buffer);
  switch (key) {
    case "Backspace":
      return buffer.slice(0, -1);
    case "Enter":
    case "Escape":
      return "";
    case "+":
    case "=":
    case "ArrowDown":
      return String(Math.max(1, Math.min(n + 1, slideCount)));
    case "-":
    case "ArrowUp":
      return String(Math.max(1, Math.min(n - 1, slideCount)));
    default:
      return buffer;
  }
}

/** Команда двигает показ (её исполняет окно показа). */
export function isNavAction(c: ShowCommand): c is NavAction {
  return typeof c === "string"
    ? ["next", "prev", "nextSlide", "prevSlide", "skipNext", "back", "end", "first", "last"].includes(c)
    : "goTo" in c;
}
