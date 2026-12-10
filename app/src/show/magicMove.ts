// «Волшебный сдвиг»: какие объекты двух слайдов — «один и тот же», и как
// перевести объект из его рамки на старом слайде в рамку на новом.
import type { Frame } from "../bindings/Frame";
import type { TextUnit } from "../bindings/TextUnit";
import type { Slide, SlideObject } from "../core/types";

/** Пара объектов: `same` — вид не меняется, только рамка; иначе старый вид тает в новый. */
export interface MagicPair {
  from: string;
  to: string;
  same: boolean;
  fromFrame: Frame;
  toFrame: Frame;
}

/** Вид объекта без рамки, id и служебных флагов. */
function look(o: SlideObject): string {
  return JSON.stringify([o.content, o.opacity, o.shadow ?? null, o.reflection ?? null, o.flipHorizontal, o.flipVertical]);
}

const isText = (o: SlideObject) => o.content.type === "text";

/**
 * Пары по порядку надёжности: тот же id (объекты макета, тот же объект),
 * затем одинаковое содержимое (копия слайда), затем тот же заполнитель (заголовок с новым текстом).
 * При сопоставлении слов или символов текстовые объекты целиком не сопоставляются — их ведут
 * слова и буквы (`matchUnits`).
 */
export function matchObjects(from: Slide, to: Slide, matching: TextUnit = "object"): MagicPair[] {
  const takes = (o: SlideObject) => matching === "object" || !isText(o);
  const toObjects = to.objects.filter(takes);
  const free = new Set(toObjects.map((o) => o.id));
  const pairs: MagicPair[] = [];
  const left = from.objects.filter(takes).filter((a) => {
    const b = toObjects.find((o) => o.id === a.id);
    if (!b) return true;
    free.delete(b.id);
    pairs.push(pair(a, b));
    return false;
  });
  const passes: ((a: SlideObject, b: SlideObject) => boolean)[] = [
    (a, b) => JSON.stringify(a.content) === JSON.stringify(b.content),
    (a, b) => a.placeholder !== undefined && a.placeholder === b.placeholder,
  ];
  let rest = left;
  for (const fits of passes) {
    rest = rest.filter((a) => {
      const b = toObjects.find((o) => free.has(o.id) && fits(a, o));
      if (!b) return true;
      free.delete(b.id);
      pairs.push(pair(a, b));
      return false;
    });
  }
  return pairs;
}

function pair(a: SlideObject, b: SlideObject): MagicPair {
  return { from: a.id, to: b.id, same: look(a) === look(b), fromFrame: a.frame, toFrame: b.frame };
}

const num = (v: number) => {
  const r = Math.round(v * 1000) / 1000;
  return Object.is(r, -0) ? 0 : r;
};

/** Центр рамки — точка, вокруг которой крутится и масштабируется объект (`transform-origin`). */
export function frameCenter(f: Frame): string {
  return `${num(f.x + f.width / 2)}px ${num(f.y + f.height / 2)}px`;
}

/**
 * CSS-преобразование (вокруг центра `a`), которое ставит объект, нарисованный в рамке `a`,
 * в рамку `b`. Список функций всегда одинаков — анимация плавно ведёт каждую.
 */
export function morph(a: Frame, b: Frame): string {
  const dx = b.x + b.width / 2 - (a.x + a.width / 2);
  const dy = b.y + b.height / 2 - (a.y + a.height / 2);
  const sx = a.width > 0 ? b.width / a.width : 1;
  const sy = a.height > 0 ? b.height / a.height : 1;
  return `translate(${num(dx)}px, ${num(dy)}px) rotate(${num(b.rotation)}deg) scale(${num(sx)}, ${num(sy)}) rotate(${num(-a.rotation)}deg)`;
}

/** Ход «Волшебного сдвига» у Keynote 14.5 — ease-in-out (эталон `magicMoveKeynote145`, тот же у фильма). */
export const MAGIC_MOVE_BEZIER = [0.42, 0, 0.58, 1];
export const MAGIC_MOVE_EASE = `cubic-bezier(${MAGIC_MOVE_BEZIER.join(", ")})`;

/**
 * Как проявляются объекты, слова и буквы нового слайда без пары. «Несопоставленные объекты гаснут» —
 * как у Keynote 14.5: в последнюю треть пути по ease-in-out; выключено — невидимы до конца и появляются сразу.
 */
export function unmatchedAppear(fade: boolean): { keyframes: Keyframe[]; easing: string } {
  if (!fade) return { keyframes: [{ opacity: 0 }, { opacity: 1 }], easing: "steps(1, jump-end)" };
  return { keyframes: [{ opacity: 0 }, { opacity: 0, offset: 2 / 3, easing: MAGIC_MOVE_EASE }, { opacity: 1 }], easing: "linear" };
}

/** Как гаснет старое без пары при «Несопоставленные объекты гаснут»: за первую треть пути по ease-in-out (Keynote 14.5). Выключено — null, пропадает сразу. */
export function unmatchedVanish(fade: boolean): { keyframes: Keyframe[]; easing: string } | null {
  return fade ? { keyframes: [{ opacity: 1, easing: MAGIC_MOVE_EASE }, { opacity: 0, offset: 1 / 3 }, { opacity: 0 }], easing: "linear" } : null;
}

/** Слово или буква в пути меняет цвет плавно, как у Keynote; тот же цвет или заливка не цветом — null. */
export function unitRecolor(fromFill: string, toFill: string): Keyframe[] | null {
  const colour = /^(rgba?\(|color\(|#)/;
  if (fromFill === toFill || !colour.test(fromFill) || !colour.test(toFill)) return null;
  return [{ fill: fromFill }, { fill: toFill }];
}

/** Слово или буква слайда: текст, группа (объект для слов, слово для букв) и рамка на слайде, если известна. */
export interface TextUnitRef {
  key: string;
  group: string;
  box?: Box | null;
}

function centreDistance(a: TextUnitRef, b: TextUnitRef): number {
  if (!a.box || !b.box) return 0;
  return Math.hypot(a.box.x + a.box.width / 2 - b.box.x - b.box.width / 2, a.box.y + a.box.height / 2 - b.box.y - b.box.height / 2);
}

/**
 * Пары слов или букв двух слайдов, как у Keynote (замер k8): сначала самые длинные общие куски
 * подряд внутри одной группы — объекта для слов, слова для букв (при равной длине — что раньше на старом слайде), затем оставшиеся
 * одинаковые единицы — ближайшие друг к другу. Возвращает [номер на старом, номер на новом] по порядку старого.
 */
export function matchUnits(from: TextUnitRef[], to: TextUnitRef[]): [number, number][] {
  if (from.length * to.length > MATCH_SEARCH_LIMIT) return matchUnitsInOrder(from, to);
  const m = to.length;
  const usedFrom = new Uint8Array(from.length);
  const usedTo = new Uint8Array(m);
  const pairs: [number, number][] = [];
  const take = (i: number, j: number) => {
    usedFrom[i] = 1;
    usedTo[j] = 1;
    pairs.push([i, j]);
  };
  // Длина общего куска от (i, j) без учёта занятых — один раз, с конца.
  const longest = new Uint16Array(from.length * m);
  for (let i = from.length - 1; i >= 0; i--) {
    for (let j = m - 1; j >= 0; j--) {
      if (from[i].key !== to[j].key) continue;
      const goesOn = i + 1 < from.length && j + 1 < m && from[i + 1].group === from[i].group && to[j + 1].group === to[j].group;
      longest[i * m + j] = Math.min(65535, 1 + (goesOn ? longest[(i + 1) * m + j + 1] : 0));
    }
  }
  const runDistance = (i: number, j: number, length: number) => {
    let d = 0;
    for (let k = 0; k < length; k++) d += centreDistance(from[i + k], to[j + k]);
    return d;
  };
  // Очередь кусков: длиннее — раньше, при равной — раньше на старом слайде, затем ближе.
  // Длина в очереди — верхняя граница: кусок, задетый уже взятым, возвращается укороченным.
  const queue = new RunQueue();
  for (let i = 0; i < from.length; i++) for (let j = 0; j < m; j++) if (longest[i * m + j] >= 2) queue.push({ i, j, length: longest[i * m + j], distance: runDistance(i, j, longest[i * m + j]) });
  for (let run = queue.pop(); run; run = queue.pop()) {
    let k = 0;
    while (k < run.length && !usedFrom[run.i + k] && !usedTo[run.j + k]) k++;
    if (k < run.length) {
      if (k >= 2) queue.push({ ...run, length: k, distance: runDistance(run.i, run.j, k) });
      continue;
    }
    for (k = 0; k < run.length; k++) take(run.i + k, run.j + k);
  }
  const singles: { i: number; j: number; distance: number }[] = [];
  for (let i = 0; i < from.length; i++) {
    if (usedFrom[i]) continue;
    for (let j = 0; j < m; j++) if (longest[i * m + j] > 0 && !usedTo[j]) singles.push({ i, j, distance: centreDistance(from[i], to[j]) });
  }
  singles.sort((a, b) => a.distance - b.distance || a.i - b.i || a.j - b.j);
  for (const { i, j } of singles) if (!usedFrom[i] && !usedTo[j]) take(i, j);
  return pairs.sort((a, b) => a[0] - b[0]);
}

/**
 * Сколько пар «старая × новая единица» ещё ищем кусками; больше — простой проход, чтобы переход не подвис.
 * Замер: 900 × 900 букв из повторяющихся кусков — ~0,7 с, обычный текст — 20–50 мс; 500 × 500 — до ~0,2 с.
 */
const MATCH_SEARCH_LIMIT = 250_000;

/** Простой проход: k-е вхождение текста на старом слайде — с k-м на новом. */
function matchUnitsInOrder(from: TextUnitRef[], to: TextUnitRef[]): [number, number][] {
  const waiting = new Map<string, number[]>();
  to.forEach((t, j) => {
    const list = waiting.get(t.key);
    if (list) list.push(j);
    else waiting.set(t.key, [j]);
  });
  const next = new Map<string, number>();
  const pairs: [number, number][] = [];
  from.forEach((t, i) => {
    const at = next.get(t.key) ?? 0;
    const j = waiting.get(t.key)?.[at];
    if (j === undefined) return;
    next.set(t.key, at + 1);
    pairs.push([i, j]);
  });
  return pairs;
}

interface Run {
  i: number;
  j: number;
  length: number;
  distance: number;
}

/** Двоичная куча кусков: первым выходит лучший (длиннее, раньше на старом слайде, ближе). */
class RunQueue {
  private items: Run[] = [];
  private static before(a: Run, b: Run): boolean {
    return a.length !== b.length ? a.length > b.length : a.i !== b.i ? a.i < b.i : a.distance !== b.distance ? a.distance < b.distance : a.j < b.j;
  }
  push(run: Run): void {
    const items = this.items;
    items.push(run);
    let at = items.length - 1;
    while (at > 0) {
      const up = (at - 1) >> 1;
      if (!RunQueue.before(items[at], items[up])) break;
      [items[at], items[up]] = [items[up], items[at]];
      at = up;
    }
  }
  pop(): Run | undefined {
    const items = this.items;
    const top = items[0];
    const last = items.pop();
    if (items.length > 0 && last) {
      items[0] = last;
      let at = 0;
      for (;;) {
        const l = at * 2 + 1;
        const r = l + 1;
        let best = at;
        if (l < items.length && RunQueue.before(items[l], items[best])) best = l;
        if (r < items.length && RunQueue.before(items[r], items[best])) best = r;
        if (best === at) break;
        [items[at], items[best]] = [items[best], items[at]];
        at = best;
      }
    }
    return top;
  }
}

export interface Box {
  x: number;
  y: number;
  width: number;
  height: number;
}
/** Аффинное преобразование: `x' = a·x + c·y + e`, `y' = b·x + d·y + f`. */
export interface Affine {
  a: number;
  b: number;
  c: number;
  d: number;
  e: number;
  f: number;
}

const times = (m: Affine, n: Affine): Affine => ({
  a: m.a * n.a + m.c * n.b,
  b: m.b * n.a + m.d * n.b,
  c: m.a * n.c + m.c * n.d,
  d: m.b * n.c + m.d * n.d,
  e: m.a * n.e + m.c * n.f + m.e,
  f: m.b * n.e + m.d * n.f + m.f,
});
function inverse(m: Affine): Affine {
  const det = m.a * m.d - m.b * m.c || 1;
  return { a: m.d / det, b: -m.b / det, c: -m.c / det, d: m.a / det, e: (m.c * m.f - m.d * m.e) / det, f: (m.b * m.e - m.a * m.f) / det };
}

/**
 * Начальное преобразование слова или буквы нового слайда: ставит её из новой рамки `to`
 * в старую `from` (рамки — на слайде; масштаб по высоте, середины совпадают). `parent` —
 * преобразование группы, где лежит единица, в координаты слайда: результат — в координатах группы.
 */
export function unitMorph(from: Box, to: Box, parent: Affine = { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 }): Affine {
  const s = to.height > 0 ? from.height / to.height : 1;
  const onSlide: Affine = {
    a: s,
    b: 0,
    c: 0,
    d: s,
    e: from.x + from.width / 2 - s * (to.x + to.width / 2),
    f: from.y + from.height / 2 - s * (to.y + to.height / 2),
  };
  const r = times(inverse(parent), times(onSlide, parent));
  return { a: num(r.a), b: num(r.b), c: num(r.c), d: num(r.d), e: num(r.e), f: num(r.f) };
}
