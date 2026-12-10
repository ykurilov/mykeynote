// Комментарии к слайду, как в Keynote: стикер у объекта или в точке слайда.
import type { AuthorColor } from "../../bindings/AuthorColor";
import type { CommentColor } from "../../bindings/CommentColor";
import type { SlideComment } from "../../bindings/SlideComment";
import type { SlideObject } from "../../bindings/SlideObject";
import { docColorCss } from "./docColor";
import { displayFrame, findObject, transformedParent } from "./arrange";
import { newCommentId } from "./objects";

/** Пустой комментарий: у выбранного объекта (его левый верхний угол) или в точке слайда — как у Keynote, в его центре. */
/** Keynote не даёт комментировать выбранную таблицу: «Комментарий» в меню и на панели серый (кадр Keynote 14.5, 02.12). */
export function canComment(selected: readonly SlideObject[]): boolean {
  return !selected.some((o) => o.content.type === "table");
}

export function newComment({ author, object, at, now }: { author: string; object?: SlideObject; at?: { x: number; y: number }; now: Date }): SlideComment {
  const c: SlideComment = { id: newCommentId(), author, created: now.toISOString(), text: "", x: object?.frame.x ?? at?.x ?? 0, y: object?.frame.y ?? at?.y ?? 0 };
  return object ? { ...c, object: object.id } : c;
}

/** Где стоит стикер: за объектом, пока он есть, иначе в своей точке. */
/** Левый верхний угол объекта комментария в координатах слайда (учитывая поворот/отражение группы) или точка слайда. */
export function commentAnchor(c: SlideComment, objects: readonly SlideObject[]): { x: number; y: number; height: number } {
  const o = c.object ? findObject(objects, c.object) : undefined;
  if (!o) return { x: c.x, y: c.y, height: 0 };
  const parent = transformedParent(objects, o.id);
  const f = parent ? displayFrame(o.frame, parent) : o.frame;
  return { x: f.x, y: f.y, height: f.height };
}

const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;
const WEEKDAYS = ["Вс", "Пн", "Вт", "Ср", "Чт", "Пт", "Сб"];
const SHORT_MONTHS = ["янв.", "февр.", "мар.", "апр.", "мая", "июн.", "июл.", "авг.", "сент.", "окт.", "нояб.", "дек."];

/** Время в заметке, как у Keynote 14 (пара pD, 04.12): без времени и первую минуту — «Только что»; до часа —
 *  «1 мин назад», «5 минут назад»; до суток — «2 часа назад»; до недели — «Ср 23:26»; в этом году — «26 нояб., 05:26»;
 *  раньше — «30/10/2025». Время из будущего Keynote заменяет моментом открытия и пишет полной датой. */
export function commentTime(iso: string, now = Date.now()): string {
  if (!iso) return "Только что";
  const t = new Date(iso).getTime();
  if (!Number.isFinite(t)) return "";
  if (t > now) return commentDate(new Date(now).toISOString());
  const ago = now - t;
  if (ago < MINUTE) return "Только что";
  if (ago < HOUR) {
    const m = Math.floor(ago / MINUTE);
    return m === 1 ? "1 мин назад" : `${m} ${plural(m, "минуту", "минуты", "минут")} назад`;
  }
  if (ago < DAY) {
    const h = Math.floor(ago / HOUR);
    return `${h} ${plural(h, "час", "часа", "часов")} назад`;
  }
  const d = new Date(t);
  const hm = `${two(d.getHours())}:${two(d.getMinutes())}`;
  if (ago < 7 * DAY) return `${WEEKDAYS[d.getDay()]} ${hm}`;
  if (d.getFullYear() === new Date(now).getFullYear()) return `${d.getDate()} ${SHORT_MONTHS[d.getMonth()]}, ${hm}`;
  return `${two(d.getDate())}/${two(d.getMonth() + 1)}/${d.getFullYear()}`;
}

function two(n: number): string {
  return String(n).padStart(2, "0");
}

function plural(n: number, one: string, few: string, many: string): string {
  const [n10, n100] = [n % 10, n % 100];
  if (n10 === 1 && n100 !== 11) return one;
  return n10 >= 2 && n10 <= 4 && (n100 < 12 || n100 > 14) ? few : many;
}

type CommentedSlide = { id: string; objects?: readonly SlideObject[]; comments?: readonly SlideComment[] | null };

/** Комментарии слайда в порядке обхода Keynote 14 (сверено 04.12): по месту стикера сверху вниз, при равной высоте
 *  слева направо — у объекта это его левый верхний угол, у свободного стикера его точка; когда создан, не важно. */
export function commentsInOrder(slide: CommentedSlide): SlideComment[] {
  const objects = slide.objects ?? [];
  const placed = (slide.comments ?? []).map((c) => ({ c, at: commentAnchor(c, objects) }));
  return placed.sort((a, b) => a.at.y - b.at.y || a.at.x - b.at.x).map((p) => p.c);
}

/** Соседний комментарий по всей презентации (по слайдам, внутри слайда — в порядке Keynote) для стрелок ‹ ›. */
export function neighbourComment(slides: readonly CommentedSlide[], id: string, step: -1 | 1): { slide: string; id: string } | null {
  const all = slides.flatMap((s) => commentsInOrder(s).map((c) => ({ slide: s.id, id: c.id })));
  const i = all.findIndex((c) => c.id === id);
  return i < 0 ? null : (all[i + step] ?? null);
}

/** «Вид › Комментарии › Следующий/Предыдущий», как у Keynote 14 (сверено 03.12): по кругу, от комментария `from`
 *  (открытый или последний, к которому переходили, — Keynote помнит его и после закрытия), а без него — от текущего
 *  слайда: вперёд — первый на нём или дальше, назад — последний на нём или раньше. */
export function menuComment(slides: readonly CommentedSlide[], current: string | undefined, from: string | null, step: -1 | 1): { slide: string; id: string } | null {
  const all = slides.flatMap((s, at) => commentsInOrder(s).map((c) => ({ slide: s.id, id: c.id, at })));
  if (!all.length) return null;
  const i = from ? all.findIndex((c) => c.id === from) : -1;
  const here = slides.findIndex((s) => s.id === current);
  const found = i >= 0 ? all[(i + step + all.length) % all.length] : step > 0 ? (all.find((c) => c.at >= here) ?? all[0]) : ([...all].reverse().find((c) => c.at <= here) ?? all[all.length - 1]);
  return { slide: found.slide, id: found.id };
}

/** «Вид › Комментарии › Авторский цвет» Keynote 14 по порядку меню: подпись и цвета стикера — фон свободного стикера,
 *  заливка квадратика у объекта, акцент (обводка квадратика, линия у края, имя автора, «Удалить», ‹ ›).
 *  Замер по кадрам Keynote 14, 03.12. */
// top/bottom — заливка свободного стикера сверху и снизу: у Keynote 14 вертикальный переход вокруг note
// (замер кадров Keynote 14 по всем 10 цветам «Вид › Комментарии › Авторский цвет», 04.12).
export const AUTHOR_COLORS: readonly { color: CommentColor; title: string; note: string; mark: string; accent: string; top: string; bottom: string }[] = [
  { color: "yellow", title: "Желтый", note: "#fdf7b3", mark: "#fdf4a4", accent: "#b79a3d", top: "#fffdc6", bottom: "#fff6a4" },
  { color: "green", title: "Зеленый", note: "#e4fb9b", mark: "#dffc88", accent: "#74b847", top: "#ecfcba", bottom: "#defc87" },
  { color: "blue", title: "Синий", note: "#c0dcf9", mark: "#b2d5f7", accent: "#3b85da", top: "#d6ecfa", bottom: "#b4d4f8" },
  { color: "pink", title: "Розовый", note: "#f8d4f3", mark: "#f6cbee", accent: "#dd7fd7", top: "#fae9fa", bottom: "#faccf0" },
  { color: "purple", title: "Пурпурный", note: "#e9d2fc", mark: "#e8d2fb", accent: "#9d79e5", top: "#ebd5fc", bottom: "#e8d2fb" },
  { color: "turquoise", title: "Бирюзовый", note: "#d5f8f2", mark: "#cbf6ec", accent: "#6dbfa9", top: "#e2fef8", bottom: "#cef5ec" },
  { color: "orange", title: "Оранжевый", note: "#fae0b0", mark: "#f9dda6", accent: "#ec923d", top: "#fce8bf", bottom: "#fadea6" },
  { color: "red", title: "Красный", note: "#f7d1d7", mark: "#f6cfd6", accent: "#e83e5c", top: "#f7d6d6", bottom: "#f8d0d6" },
  { color: "brown", title: "Коричневый", note: "#ecbfa7", mark: "#e4b499", accent: "#7f453a", top: "#f8d0bc", bottom: "#e3b89a" },
  { color: "blueGray", title: "Серо-голубой", note: "#d1dcfd", mark: "#c9d7fc", accent: "#5e75ae", top: "#dce4ff", bottom: "#cad9ff" },
];

/** Цвет стикеров автора: из документа, а без записи — жёлтый. */
export const authorColor = (colors: readonly AuthorColor[] | undefined, author: string): CommentColor => colors?.find((c) => c.author === author)?.color ?? "yellow";

/** CSS-переменные цветов стикера для автора: числа Keynote — в Display P3, как он их и показывает. */
export function commentTint(color: CommentColor): Record<string, string> {
  const c = AUTHOR_COLORS.find((k) => k.color === color) ?? AUTHOR_COLORS[0];
  return {
    "--comment-note": docColorCss(c.note),
    "--comment-note-top": docColorCss(c.top),
    "--comment-note-bottom": docColorCss(c.bottom),
    "--comment-mark": docColorCss(c.mark),
    "--comment-accent": docColorCss(c.accent),
  };
}

export const withCommentText = (list: readonly SlideComment[], id: string, text: string): SlideComment[] => list.map((c) => (c.id === id ? { ...c, text } : c));

export const withoutComment = (list: readonly SlideComment[], id: string): SlideComment[] => list.filter((c) => c.id !== id);

const MONTHS = ["января", "февраля", "марта", "апреля", "мая", "июня", "июля", "августа", "сентября", "октября", "ноября", "декабря"];

/** «04 декабря 2026 г. в 05:26» по местному времени, как у Keynote 14. */
export function commentDate(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return "";
  return `${two(d.getDate())} ${MONTHS[d.getMonth()]} ${d.getFullYear()} г. в ${two(d.getHours())}:${two(d.getMinutes())}`;
}
