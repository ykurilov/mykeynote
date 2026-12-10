// Колонки поля ввода как у Keynote (замер Q38) и mk-render (Flow, LinePlace::ColumnTop):
// колонки заполняются по очереди на всю высоту области, строка переходит в следующую колонку
// целиком (по высоте строки), при интервале меньше одинарного верхняя строка каждой колонки
// держит буквы, как первая строка текста. Выравнивание по вертикали — по самой высокой колонке.
import type { TextContent } from "../../bindings/TextContent";

/** Свойства, которые поставила раскладка колонок: при новой раскладке снимаем только их, чужие стили
 *  поля и абзацев не трогаем. Отступы абзаца сверху и снизу, `top` и высоту первой строки раскладка
 *  абзацев ставит заново перед каждым вызовом — их здесь не учитываем. */
const owned = new WeakMap<HTMLElement, Set<string>>();
function setOwned(el: HTMLElement, k: string, v: string) {
  el.style.setProperty(k, v);
  let set = owned.get(el);
  if (!set) owned.set(el, (set = new Set()));
  set.add(k);
}
function releaseOwned(el: HTMLElement) {
  for (const k of owned.get(el) ?? []) el.style.removeProperty(k);
  owned.delete(el);
}
const px = (el: HTMLElement, k: string) => parseFloat(el.style.getPropertyValue(k)) || 0;

/** Разложить колонки поля. Вызывается после раскладки абзацев (их стили уже свежие).
 *  `hideOverflow` — текст фигуры: как у Keynote (замер kclip 05.12), строки, которые не влезли,
 *  скрыты и при вводе, а влезшие стоят по выравниванию. Такое поле — одна колонка, лишнее уходит за неё. */
export function layoutColumns(field: HTMLElement, content: TextContent, hideOverflow = false) {
  const divs = Array.from(field.children).filter((el) => el.tagName === "DIV") as HTMLElement[];
  releaseOwned(field);
  for (const div of divs) releaseOwned(div);
  if (content.columns <= 1) {
    const room = field.parentElement ? innerHeight(field.parentElement) : field.clientHeight;
    if (!hideOverflow || field.scrollHeight <= room + 0.5) return;
    setOwned(field, "column-count", "1");
    // Строка влезла, если влезла она сама: интервал после абзаца у ядра (Flow) не решает. Отступ
    // снизу браузер переносит в колонку вместе со строкой, а внешний отступ у края колонки отбрасывает.
    for (const div of divs) {
      const after = div.style.getPropertyValue("padding-bottom");
      if (!(parseFloat(after) > 0)) continue;
      // padding-bottom — без захвата: раскладка абзацев ставит его заново перед каждым вызовом,
      // а снятие захваченного стёрло бы свежий интервал.
      div.style.setProperty("padding-bottom", "0px");
      setOwned(div, "margin-bottom", after);
    }
  }
  setOwned(field, "column-fill", "auto");
  setOwned(field, "orphans", "1");
  setOwned(field, "widows", "1");
  const room = field.parentElement ? innerHeight(field.parentElement) : field.clientHeight;
  // Абзацы сдвинуты `top` так, чтобы база строк встала как у ядра (fieldLines): подъём `--lift`.
  const lift = new Map<HTMLElement, number>(divs.filter((d) => px(d, "--lift") !== 0).map((d) => [d, px(d, "--lift")]));
  const byInk = lift.size > 0 && columnsBreakByInk();
  let extra = 0;
  let drop = 0;
  if (byInk) {
    // WebKit переносит строку в следующую колонку, когда за низ колонки выходят буквы, и сам опускает
    // верхнюю строку колонки до верха букв, но подъём `top` на часть абзаца в новой колонке не переносит.
    // Поэтому подъём — отступом (строки стоят там же, где их рисует ядро), а колонке добавляем вылет
    // букв под строкой ядра: тогда строка уходит дальше ровно тогда, когда у ядра.
    for (const [div, s] of lift) {
      div.style.removeProperty("position");
      div.style.removeProperty("top");
      setOwned(div, "margin-top", `${-s}px`);
      setOwned(div, "margin-bottom", `${px(div, "margin-bottom") + s}px`);
    }
    extra = Math.max(0, ...[...lift].map(([div, s]) => inkBelowLine(div) - s));
    setOwned(field, "height", `${room + extra}px`);
    // Отступ у верха колонки WebKit срезает: верхняя строка каждой следующей колонки стоит вплотную
    // к её верху, а у ядра база ниже (LinePlace::ColumnTop). Все колонки опускаем на эту разницу,
    // первую возвращаем отступом первого абзаца, высоту колонок уменьшаем на столько же — строки
    // переходят в следующую колонку там же.
    drop = columnTopDrop(field, content.columns);
    if (drop > 0.05) {
      setOwned(field, "padding-top", `${drop}px`);
      setOwned(divs[0], "margin-top", `${px(divs[0], "margin-top") - drop}px`);
    } else drop = 0;
  }
  setOwned(field, "height", `${room + extra - drop}px`);
  // Для выравнивания по вертикали в рамке поле занимает ровно область.
  if (extra) setOwned(field, "margin-bottom", `${-extra}px`);
  if (lift.size) keepColumnTops(field, content.columns, lift);
  if (field.scrollWidth > field.clientWidth + 1) {
    // Текст не помещается в колонки: как у Keynote (замер Q40), всё после последней колонки спрятано
    // и при правке. Браузер ставит лишние колонки справа за промежутком — их и отрезаем; вылет букв
    // последней колонки вправо (курсив, курсор) — до середины промежутка.
    const gap = parseFloat(getComputedStyle(field).columnGap) || 0;
    setOwned(field, "clip-path", `inset(-100vh ${-gap / 2}px -100vh -100vh)`);
    // У фигуры влезшие строки — по выравниванию в рамке, как у Keynote.
    if (content.columns <= 1 && content.verticalAlign !== "top") alignColumns(field, content, room, extra, lift, drop);
    return;
  }
  if (content.verticalAlign !== "top") alignColumns(field, content, room, extra, lift, drop);
}

/**
 * Как у Keynote (замер Q39): по вертикали каждая колонка выравнивается отдельно — на свою долю
 * свободного места. Сдвиг колонки — отступом над её верхней строкой: абзац, целиком стоящий
 * в колонке с её верха, сдвигается сам (раскладку колонок это не трогает), у продолжения абзаца — повтором отступа в каждой части
 * (clone). WebKit повторять отступ у блоков не умеет: тогда вниз сдвигается всё поле на сдвиг
 * колонки-продолжения, а первая колонка поднимается обратно (её место в высоте поля сохраняется).
 */
function alignColumns(field: HTMLElement, content: TextContent, room: number, extra: number, lift: Map<HTMLElement, number>, drop: number) {
  const k = content.verticalAlign === "middle" ? 0.5 : 1;
  const columns = content.columns;
  const columnOf = columnIndex(field, columns);
  const bottoms = columnBottoms(field, columns, columnOf, lift, drop);
  // Чуть меньше доли свободного места: строка у самого низа не должна уйти в следующую колонку.
  const shift = bottoms.map((b) => (b > 0 ? Math.max(0, k * (room - b) - 0.05) : 0));
  const tops = Array.from({ length: columns }, (_, c) => topGlyph(field, c, columnOf));
  const rel = (y: number) => y - field.getBoundingClientRect().top;
  const placed = tops.map((g) => (g ? rel(g.rect.top) : 0));
  let base = 0;
  if (!blocksCloneDecoration()) {
    for (let c = 1; c < columns; c++) if (tops[c] && hasGlyphBefore(tops[c]!)) base = Math.max(base, shift[c]);
  }
  if (base > 0) setOwned(field, "top", `${base}px`);
  // Какие строки в какой колонке: сдвиг не должен переносить строки между колонками.
  const breaks = () => Array.from(fragments(field), (f) => columnOf(f.rect)).join();
  const before = breaks();
  for (let c = 0; c < columns; c++) {
    const top = topGlyph(field, c, columnOf);
    if (!top) continue;
    const div = top.div;
    const target = placed[c] + shift[c] - base;
    // Сдвиг от уже поставленного места: поправка колонки слева могла сдвинуть и эту.
    const delta = target - rel(top.rect.top);
    if (Math.abs(delta) < 0.05) continue;
    const apply = columnShift(field, div, c, columnOf, !hasGlyphBefore(top), room, extra, drop);
    if (!apply) continue;
    const saved = { div: div.style.cssText, field: field.style.cssText };
    // Низ строки по рамке букв известен с точностью до округления движка: если строка всё же
    // ушла в соседнюю колонку, сдвигаем на полточки меньше.
    for (let i = 0; i < 6; i++) {
      const d = delta - Math.sign(delta) * 0.5 * i;
      if (Math.sign(d) !== Math.sign(delta)) break;
      div.style.cssText = saved.div;
      field.style.cssText = saved.field;
      apply(d);
      if (div.style.getPropertyValue("break-before") === "column") {
        // Верхнюю строку колонки WebKit сам опускает до верха букв, а строку ниже отступа — нет:
        // досчитываем то, что движок убрал.
        const now = topGlyph(field, c, columnOf);
        const miss = now ? target - (delta - d) - rel(now.rect.top) : 0;
        if (Math.abs(miss) >= 0.05) div.style.setProperty("padding-top", `${Math.max(0, px(div, "padding-top") + miss)}px`);
      }
      if (breaks() === before) break;
      if (i === 5) {
        div.style.cssText = saved.div;
        field.style.cssText = saved.field;
      }
    }
  }
}

/** Как сдвинуть верх колонки: у первой — отступом первого абзаца, у абзаца с верха колонки —
 *  его отступом после явного перехода, у продолжения абзаца — повтором отступа (clone). */
function columnShift(field: HTMLElement, div: HTMLElement, column: number, columnOf: (r: DOMRect) => number, startsHere: boolean, room: number, extra: number, drop: number): ((d: number) => void) | null {
  if (column === 0) {
    return (d) => {
      if (d > 0) div.style.setProperty("padding-top", `${px(div, "padding-top") + d}px`);
      else {
        // Первая колонка выше поля: поднимаем первый абзац, а высоту колонок уменьшаем на столько же,
        // чтобы в первую колонку вошли те же строки.
        setOwned(div, "margin-top", `${px(div, "margin-top") + d}px`);
        setOwned(field, "height", `${room + extra - drop + d}px`);
        setOwned(field, "margin-bottom", `${-extra - d}px`);
      }
    };
  }
  const own = startsHere ? columnParagraphs(div, column, columnOf) : null;
  if (own) {
    // Абзацы колонки не уходят в следующую: сдвигаем их самих, раскладку колонок это не трогает.
    return (d) => {
      for (const p of own) {
        p.style.setProperty("position", "relative");
        p.style.setProperty("top", `${(parseFloat(p.style.top) || 0) + d}px`);
      }
    };
  }
  if (startsHere) {
    // Абзац начинается с верха колонки и уходит в следующую; без явного перехода отступ
    // остался бы в низу предыдущей колонки, а строка — на месте.
    return (d) => {
      if (d <= 0) return;
      setOwned(div, "break-before", "column");
      setOwned(div, "-webkit-column-break-before", "always");
      div.style.setProperty("padding-top", `${px(div, "padding-top") + d}px`);
    };
  }
  if (!blocksCloneDecoration()) return null;
  return (d) => {
    if (d <= 0) return;
    const clone = div.style.getPropertyValue("box-decoration-break") === "clone";
    const was = { top: px(div, "padding-top") + px(div, "margin-top"), bottom: px(div, "padding-bottom") + px(div, "margin-bottom") };
    const add = (clone ? px(div, "padding-top") : 0) + d;
    setOwned(div, "box-decoration-break", "clone");
    setOwned(div, "-webkit-box-decoration-break", "clone");
    div.style.setProperty("padding-top", `${add}px`);
    setOwned(div, "margin-top", `${was.top - add}px`);
    div.style.setProperty("padding-bottom", "0px");
    setOwned(div, "margin-bottom", `${was.bottom}px`);
  };
}

/** Абзацы колонки, начиная с верхнего, если ни один не уходит в следующую колонку; иначе null. */
function columnParagraphs(first: HTMLElement, column: number, columnOf: (r: DOMRect) => number): HTMLElement[] | null {
  const own: HTMLElement[] = [];
  for (let el: Element | null = first; el; el = el.nextElementSibling) {
    const cols = Array.from(fragments(el as HTMLElement), (f) => columnOf(f.rect));
    if (cols.length && cols.every((c) => c > column)) break;
    if (cols.some((c) => c > column)) return null;
    own.push(el as HTMLElement);
  }
  return own;
}

/**
 * На сколько верхняя строка второй колонки (WebKit ставит её вплотную к верху колонки) выше, чем у ядра:
 * база по рамке буквы — середина рамки + середина шрифта (`--column-top-middle`, fieldLines).
 */
function columnTopDrop(field: HTMLElement, columns: number): number {
  const columnOf = columnIndex(field, columns);
  const top = topGlyph(field, 1, columnOf);
  if (!top || top.div.style.getPropertyValue("--column-top-baseline") === "") return 0;
  const baseline = top.rect.top + top.rect.height / 2 + px(top.div, "--column-top-middle");
  return field.getBoundingClientRect().top + px(top.div, "--column-top-baseline") - baseline;
}

/** Номер колонки по положению на экране. */
function columnIndex(field: HTMLElement, columns: number): (r: DOMRect) => number {
  const box = field.getBoundingClientRect();
  const gap = parseFloat(getComputedStyle(field).columnGap) || 0;
  const step = (field.clientWidth + gap) / columns;
  return (r: DOMRect) => Math.floor((r.left - box.left + gap / 2) / step);
}

/** Первая буква колонки. */
function topGlyph(field: HTMLElement, col: number, columnOf: (r: DOMRect) => number): Glyph | null {
  for (const f of fragments(field)) {
    const c = columnOf(f.rect);
    if (c === col) return glyphOf(f, columnOf);
    if (c > col) return null;
  }
  return null;
}

let cloneBlocks: boolean | undefined;

/** Повторяет ли движок отступ блока в каждой его части по колонкам (Chromium — да, WebKit — нет). */
function blocksCloneDecoration(): boolean {
  if (cloneBlocks !== undefined) return cloneBlocks;
  const probe = document.createElement("div");
  probe.style.cssText = "position:absolute;visibility:hidden;left:0;top:0;width:200px;height:40px;column-count:2;column-gap:0;column-fill:auto;font:10px sans-serif;line-height:10px;orphans:1;widows:1;";
  probe.innerHTML = '<div style="padding-top:20px;box-decoration-break:clone;-webkit-box-decoration-break:clone">a<br>b<br>c</div>';
  document.body.append(probe);
  const text = probe.firstElementChild!.lastChild!;
  const range = document.createRange();
  range.selectNodeContents(text);
  // «c» во второй колонке: с повтором отступа — на 20 точек ниже верха колонки.
  cloneBlocks = range.getBoundingClientRect().top - probe.getBoundingClientRect().top > 15;
  probe.remove();
  return cloneBlocks;
}

function innerHeight(el: HTMLElement): number {
  const cs = getComputedStyle(el);
  return el.clientHeight - (parseFloat(cs.paddingTop) || 0) - (parseFloat(cs.paddingBottom) || 0);
}

let inkBreaks: boolean | undefined;

/**
 * Переносит ли движок строку в следующую колонку по буквам, а не по высоте строки (WebKit).
 * Ответ запоминается навсегда: это правило движка, а не свойство шрифта. Проба берёт системный
 * sans-serif (он есть всегда, грузить нечего), и при кегле 20 и строке 10 буквы любого шрифта
 * выходят под строку на 6–7 точек — с запасом в обе стороны, загрузка шрифтов документа ответ не меняет.
 */
function columnsBreakByInk(): boolean {
  if (inkBreaks !== undefined) return inkBreaks;
  const probe = document.createElement("div");
  // Четыре строки по 10 точек ровно входят в колонку 40, но буквы последней (кегль 20) выходят ниже.
  probe.style.cssText = "position:absolute;visibility:hidden;left:0;top:0;width:200px;height:40px;column-count:2;column-gap:0;column-fill:auto;font:20px sans-serif;line-height:10px;orphans:1;widows:1;";
  probe.innerHTML = "<div>a<br>b<br>c<br>d</div>";
  document.body.append(probe);
  const text = probe.firstElementChild!.lastChild!;
  const range = document.createRange();
  range.selectNodeContents(text);
  inkBreaks = range.getBoundingClientRect().left - probe.getBoundingClientRect().left > 50;
  probe.remove();
  return inkBreaks;
}

/** Насколько буквы абзаца выходят под его строку (рамка шрифта против высоты строки). */
function inkBelowLine(div: HTMLElement): number {
  const first = firstGlyph(div);
  if (!first) return 0;
  const line = parseFloat(getComputedStyle(div).lineHeight);
  return Number.isFinite(line) ? Math.max(0, (first.rect.height - line) / 2) : 0;
}

type Glyph = { div: HTMLElement; node: Text; offset: number; rect: DOMRect };

function firstGlyph(div: HTMLElement): Glyph | null {
  for (const g of glyphs(div)) return g;
  return null;
}

type Fragment = { div: HTMLElement; node: Text; rect: DOMRect };

/** Куски строк текста по порядку: один замер на узел текста, а не на каждую букву. */
function* fragments(root: HTMLElement): Generator<Fragment> {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
    if (!/\S/.test(n.data)) continue;
    const div = (n.parentElement?.closest(".text-editor > div") as HTMLElement | null) ?? root;
    range.selectNodeContents(n);
    for (const rect of range.getClientRects()) if (rect.width > 0 || rect.height > 0) yield { div, node: n, rect };
  }
}

/** Первая буква куска строки. */
function glyphOf(f: Fragment, column: (r: DOMRect) => number): Glyph | null {
  const range = document.createRange();
  const col = column(f.rect);
  const data = f.node.data;
  const rectAt = (i: number) => {
    range.setStart(f.node, i);
    range.setEnd(f.node, i + 1);
    const rects = Array.from(range.getClientRects()).filter((r) => r.width > 0 || r.height > 0);
    return rects[rects.length - 1];
  };
  // Буквы узла идут по колонкам и строкам по порядку: первую букву куска ищем делением пополам,
  // а не замером каждой буквы до него (в длинном абзаце их тысячи).
  const before = (i: number) => {
    let j = i;
    while (j < data.length && /\s/.test(data[j])) j++;
    if (j >= data.length) return false;
    const r = rectAt(j);
    if (!r) return false;
    const c = column(r);
    return c < col || (c === col && r.top < f.rect.top - 1);
  };
  let lo = 0;
  let hi = data.length;
  while (lo < hi) {
    const mid = (lo + hi) >> 1;
    if (before(mid)) lo = mid + 1;
    else hi = mid;
  }
  for (let i = lo; i < data.length; i++) {
    if (/\s/.test(data[i])) continue;
    const rect = rectAt(i);
    if (!rect) continue;
    const c = column(rect);
    if (c === col && Math.abs(rect.top - f.rect.top) < 1) return { div: f.div, node: f.node, offset: i, rect };
    if (c > col || (c === col && rect.top > f.rect.top + 1)) break;
  }
  return null;
}

function* glyphs(root: HTMLElement): Generator<Glyph> {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  for (let n = walker.nextNode() as Text | null; n; n = walker.nextNode() as Text | null) {
    const div = (n.parentElement?.closest(".text-editor > div") as HTMLElement | null) ?? root;
    for (let i = 0; i < n.data.length; i++) {
      if (/\s/.test(n.data[i])) continue;
      range.setStart(n, i);
      range.setEnd(n, i + 1);
      const rects = Array.from(range.getClientRects()).filter((r) => r.width > 0 || r.height > 0);
      if (rects.length) yield { div, node: n, offset: i, rect: rects[rects.length - 1] };
    }
  }
}

/**
 * Верхняя строка каждой колонки — как первая строка текста (LinePlace::ColumnTop в mk-render): рамка букв
 * от верха колонки, но не ниже, чем при одинарном интервале. Сдвиг — замером: WebKit сам
 * опускает такую строку, Chromium — нет; оставшееся добираем отступом части абзаца в колонке.
 */
function keepColumnTops(field: HTMLElement, columns: number, tight: Map<HTMLElement, number>) {
  const box = field.getBoundingClientRect();
  const columnOf = columnIndex(field, columns);
  const topOf = (col: number) => topGlyph(field, col, columnOf);
  // Отступы абзацев до поправок: «перед» и «после» абзаца, как их считает ядро.
  const spacing = new Map([...field.children].map((d) => [d as HTMLElement, { before: px(d as HTMLElement, "padding-top"), after: px(d as HTMLElement, "padding-bottom") }]));
  const own = new Map<HTMLElement, { top: number; bottom: number; add: number }>();
  for (let col = 1; col < columns; col++) {
    // Поправка двигает строки, а WebKit свой подъём пересчитывает — меряем, пока не встанет.
    for (let tries = 0; tries < 4; tries++) {
      const top = topOf(col);
      if (!top || !tight.has(top.div)) break;
      const div = top.div;
      const size = parseFloat(getComputedStyle(top.node.parentElement!).fontSize);
      const line = parseFloat(getComputedStyle(div).lineHeight);
      // Верхняя строка колонки — как у ядра: база на `--column-top-baseline` ниже верха колонки. База —
      // середина рамки буквы + середина шрифта (рамка — буквы у Chromium или вся строка у WebKit).
      const e1 = box.top + px(div, "--column-top-baseline") - (top.rect.top + top.rect.height / 2 + px(div, "--column-top-middle"));
      if (hasGlyphBefore(top)) {
        if (Math.abs(e1) < 0.25) break;
        // Часть абзаца в новой колонке: отступ сверху у каждой части (clone), у первой части он снят полем.
        const was = own.get(div) ?? { top: px(div, "padding-top") + px(div, "margin-top"), bottom: px(div, "padding-bottom") + px(div, "margin-bottom"), add: 0 };
        // Отрицательного отступа не бывает: поднять продолжение абзаца нечем, оставляем как есть.
        if (was.add + e1 < 0) break;
        was.add += e1;
        own.set(div, was);
        setOwned(div, "box-decoration-break", "clone");
        setOwned(div, "-webkit-box-decoration-break", "clone");
        div.style.setProperty("padding-top", `${was.add}px`);
        setOwned(div, "margin-top", `${was.top - was.add}px`);
        div.style.setProperty("padding-bottom", "0px");
        setOwned(div, "margin-bottom", `${was.bottom}px`);
        continue;
      }
      // Абзац начинается наверху колонки: его первая строка высотой как у ядра
      // (одинарная строка шрифта) — по ней встаёт следующая строка колонки.
      const next = nextLine(field, top, col, columnOf);
      // Строки ниже в колонке нет — высоту строки не трогаем, двигаем только отступом.
      let e2 = e1;
      if (next && Number.isFinite(line)) {
        const height = px(div, "--column-top-height");
        const between = next.div === div ? 0 : (spacing.get(div)?.after ?? 0) + (spacing.get(next.div)?.before ?? 0);
        const nextHeight = parseFloat(getComputedStyle(next.div).lineHeight);
        const lifted = tight.get(next.div) ?? 0;
        e2 = box.top + height + between + (nextHeight - next.rect.height) / 2 - lifted - next.rect.top;
      }
      if (Math.abs(e1) < 0.25 && Math.abs(e2) < 0.25) break;
      // Высота строки δh двигает её буквы на δh/2, следующую строку — на δh; отступ — обе.
      const current = parseFloat(div.style.getPropertyValue("--first-line-height")) * size || line;
      const grow = 2 * (e2 - e1);
      const pad = px(div, "padding-top") + e1 - grow / 2;
      // Отрицательного отступа не бывает: поднять строку выше верха колонки нечем.
      if (pad < 0) break;
      div.style.setProperty("--first-line-height", String((current + grow) / size));
      div.style.setProperty("padding-top", `${pad}px`);
    }
  }
}

/** Первая буква следующей строки в той же колонке. */
function nextLine(field: HTMLElement, after: Glyph, col: number, columnOf: (r: DOMRect) => number): Glyph | null {
  let seen = false;
  for (const f of fragments(field)) {
    if (!seen) {
      seen = f.node === after.node && Math.abs(f.rect.top - after.rect.top) < 1 && columnOf(f.rect) === col;
      continue;
    }
    if (columnOf(f.rect) !== col) return null;
    if (f.rect.top > after.rect.top + 1) return glyphOf(f, columnOf);
  }
  return null;
}

function hasGlyphBefore(g: Glyph): boolean {
  const range = document.createRange();
  range.setStart(g.div, 0);
  range.setEnd(g.node, g.offset);
  return range.toString().trim() !== "";
}

/**
 * Низ строк каждой колонки от верха поля, как у ядра, без отступа после абзаца. По буквам: рамка
 * абзаца, разорванного колонками, у браузеров одна на все части. Низ строки ядра — на
 * (строка + рамка букв)/2 ниже верха букв плюс подъём абзаца.
 */
function columnBottoms(field: HTMLElement, columns: number, columnOf: (r: DOMRect) => number, lift: Map<HTMLElement, number>, drop: number): number[] {
  const top = field.getBoundingClientRect().top;
  const bottoms = new Array<number>(columns).fill(0);
  const lines = new Map<Element, number>();
  for (const f of fragments(field)) {
    const c = columnOf(f.rect);
    if (c < 0 || c >= columns) continue;
    // Колонки WebKit опущены на `drop` (columnTopDrop): низ строки ядра — на столько же выше.
    const raise = (lift.get(f.div) ?? 0) + drop;
    const el = f.node.parentElement!;
    let line = lines.get(el);
    if (line === undefined) {
      line = parseFloat(getComputedStyle(el).lineHeight);
      if (!Number.isFinite(line)) line = f.rect.height;
      lines.set(el, line);
    }
    bottoms[c] = Math.max(bottoms[c], f.rect.top - top + (line + f.rect.height) / 2 + raise);
  }
  return bottoms;
}
