// Строки абзацев поля ввода — как у ядра (mk-render, line_box.rs) и Keynote.
//
// Ядро ставит строку по шрифтам её букв: база — на самом большом «подъёме» строки шрифта,
// низ — по самому глубокому «спуску», у каждого шрифта свои. Браузер же ставит базу на
// середине строки (половина высоты строки + середина шрифта). Поэтому у каждого куска своя
// высота строки (ответ ядра) и своя поправка: рамка куска поднята так, чтобы над базой было
// столько же, сколько у ядра, а буквы куска возвращены на базу сдвигом. Тогда браузер сам
// собирает строку из рамок кусков, как ядро. Весь абзац сдвинут на поправку шрифта абзаца.
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { ParagraphLineBoxes } from "../../bindings/ParagraphLineBoxes";
import { cachedLineBoxes } from "./lineBoxes";
import type { MeasureMarker } from "./paragraphLayout";

const px = (n: number) => `${Math.round(n * 1000) / 1000}px`;

/** Свойства, которые ставит раскладка строк: при новой раскладке снимаются. */
const DIV_PROPS = ["line-height", "position", "top", "--lift", "--column-top-baseline", "--column-top-middle", "--column-top-height"];
const SPAN_PROPS = ["line-height", "vertical-align", "--line-raise", "--top0"];

/**
 * Сдвиг абзаца: база строки ядра минус база, которую поставит браузер (половина строки +
 * середина шрифта `middle`), в пикселях экрана.
 */
export function paragraphShift(lines: ParagraphLineBoxes, scale: number, middle: number): number {
  return lines.next.baseline * scale - (lines.next.height * scale) / 2 - middle;
}

/**
 * Подъём рамки куска над базой абзаца: сверху над базой у браузера — половина строки +
 * середина шрифта + подъём, у ядра — база строки куска (за вычетом сдвига всего абзаца).
 */
export function inlineRaise(lines: ParagraphLineBoxes, scale: number, middle: number, shift: number): number {
  return lines.next.baseline * scale - shift - (lines.next.height * scale) / 2 - middle;
}

/** Запрос строк для элемента поля: его шрифт (по вычисленному стилю) и правило абзаца. */
function elementQuery(el: HTMLElement, paragraph: LineBoxQuery, scale: number): { query: LineBoxQuery; font: string; sizePx: number } | null {
  const cs = getComputedStyle(el);
  const sizePx = parseFloat(cs.fontSize);
  if (!(sizePx > 0) || !(scale > 0)) return null;
  const family = cs.fontFamily.split(",")[0].trim().replace(/^["']|["']$/g, "");
  const weight = parseInt(cs.fontWeight) || 400;
  const script = (el.closest("[data-script]")?.getAttribute("data-script") ?? "none") as NonNullable<LineBoxQuery["style"]["script"]>;
  const style = { fontFamily: family, fontSize: Math.round((sizePx / scale) * 100) / 100, fontWeight: weight, bold: weight >= 600, italic: cs.fontStyle !== "normal", script };
  return { query: { ...paragraph, style }, font: `${cs.fontStyle} ${cs.fontWeight} ${cs.fontSize} ${cs.fontFamily}`, sizePx };
}

/**
 * Разложить строки абзаца `div`. `paragraph` — запрос строк абзаца (правило и значение), `top` —
 * верхний абзац поля: его первая строка не ужимается при интервале меньше одинарного.
 */
export function layoutLines(div: HTMLElement, paragraph: LineBoxQuery, scale: number, top: boolean, measure: MeasureMarker) {
  const spans = Array.from(div.querySelectorAll<HTMLElement>("*")).filter((el) => el.tagName !== "BR");
  const own = elementQuery(div, paragraph, scale);
  const lines = own && cachedLineBoxes(own.query);
  // Ответа ядра ещё нет (запрос ушёл): прежняя раскладка остаётся до ответа — строки не мигают
  // браузерными. По ответу поле раскладывается заново (onLineBoxes).
  if (own && !lines) return;
  // Куски: запросы до снятия стилей (стиль куска читается по вычисленному шрифту, не по строке).
  const asked = spans.map((el) => {
    const q = elementQuery(el, paragraph, scale);
    return { el, q, lines: q && cachedLineBoxes(q.query) };
  });
  if (asked.some((a) => a.q && !a.lines)) return;
  for (const k of DIV_PROPS) div.style.removeProperty(k);
  for (const el of spans) {
    for (const k of SPAN_PROPS) el.style.removeProperty(k);
    el.removeAttribute("data-line");
  }
  if (!own || !lines) return;
  const m = measure("H", own.sizePx, own.font);
  const shift = m ? paragraphShift(lines, scale, m.middle) : 0;
  div.style.setProperty("line-height", px(lines.next.height * scale));
  if (Math.abs(shift) > 0.001) {
    div.style.setProperty("position", "relative");
    div.style.setProperty("top", px(shift));
  }
  if (m) {
    // Подъём абзаца и верхняя строка колонки по ядру — для раскладки колонок (fieldColumns).
    if (Math.abs(shift) > 0.001) div.style.setProperty("--lift", px(-shift));
    div.style.setProperty("--column-top-baseline", px(lines.columnTop.baseline * scale));
    div.style.setProperty("--column-top-middle", px(m.middle));
    div.style.setProperty("--column-top-height", px(lines.columnTop.height * scale));
  }

  // Куски: своя строка и подъём рамки; подъём считается от рамки родителя.
  const raised = new Map<Element, number>([[div, 0]]);
  const placed: { el: HTMLElement; lines: ParagraphLineBoxes }[] = [{ el: div, lines }];
  for (const { el, q, lines: b } of asked) {
    const mm = q && measure("H", q.sizePx, q.font);
    const parent = raised.get(el.parentElement!) ?? 0;
    if (!q || !b || !mm) {
      raised.set(el, parent);
      continue;
    }
    const raise = inlineRaise(b, scale, mm.middle, shift);
    const own = raise - parent;
    raised.set(el, raise);
    el.style.setProperty("line-height", px(b.next.height * scale));
    el.style.setProperty("vertical-align", px(own));
    // Буквы — обратно на базу (editor.css: top = свой сдвиг куска + --line-raise).
    el.style.setProperty("--top0", el.style.top || "0px");
    el.style.setProperty("--line-raise", px(own));
    el.setAttribute("data-line", "");
    placed.push({ el, lines: b });
  }

  // Верхняя строка поля: база — по верхней строке колонки ядра у кусков первой строки.
  if (top) {
    const first = firstLineElements(div, placed.map((p) => p.el));
    const on = placed.filter((p) => p.el === div || first.has(p.el));
    const lift = Math.max(...on.map((p) => p.lines.columnTop.baseline)) - Math.max(...on.map((p) => p.lines.next.baseline));
    if (lift > 0) div.style.setProperty("padding-top", px(lift * scale));
  }
}

/** Элементы, чьи буквы стоят в первой строке абзаца. */
function firstLineElements(div: HTMLElement, els: HTMLElement[]): Set<HTMLElement> {
  const walker = document.createTreeWalker(div, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  let line: DOMRect | null = null;
  const out = new Set<HTMLElement>();
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.textContent) continue;
    range.setStart(node, 0);
    range.setEnd(node, 1);
    const r = range.getClientRects()[0];
    if (!r) continue;
    line ??= r;
    // Первая буква куска ниже низа первой строки — кусок начинается со второй строки.
    if (r.top >= line.bottom - 0.5) break;
    for (let el = node.parentElement; el && el !== div; el = el.parentElement) if (els.includes(el)) out.add(el);
  }
  return out;
}
