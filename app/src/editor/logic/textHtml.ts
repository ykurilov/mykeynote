// Текст объекта ⇄ разметка поля ввода (contentEditable).
// Абзац — <div data-p="индекс" data-level>, кусок — <span style> со своими
// полями стиля. Общий стиль объекта задаёт само поле, поэтому в кусок
// попадает только то, что было у куска. Кегль в поле — в пикселях экрана
// (точки слайда × масштаб).
import type { CharStyle } from "../../bindings/CharStyle";
import type { Paragraph } from "../../bindings/Paragraph";
import type { TextAlign } from "../../bindings/TextAlign";
import { cssAlign } from "./autoAlign";
import { fontStack } from "./fontStack";
import type { TextBody } from "../../bindings/TextBody";
import type { TextContent } from "../../bindings/TextContent";
import type { Theme } from "../../bindings/Theme";
import type { Capitalization } from "../../bindings/Capitalization";
import type { Ligatures } from "../../bindings/Ligatures";
import type { TextOutline } from "../../bindings/TextOutline";
import type { TextScript } from "../../bindings/TextScript";
import type { TextShadow } from "../../bindings/TextShadow";
import type { TextRun } from "../../bindings/TextRun";
import { runStyle } from "./paragraphLayout";
import { resolveCharStyle } from "./textStyle";
import { docColorCss, docColorFromCss } from "./docColor";

const escapeHtml = (s: string) =>
  s.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const escapeAttr = (s: string) => escapeHtml(s).replace(/"/g, "&quot;");

export function charStyleCss(s: CharStyle, scale: number): string {
  const css: string[] = [];
  if (s.fontFamily) css.push(`font-family: ${fontStack(s.fontFamily)}`);
  if (s.fontSize !== undefined && s.fontSize !== null)
    css.push(`font-size: ${round(s.fontSize * scale)}px`);
  if (s.fontWeight !== undefined && s.fontWeight !== null)
    css.push(`font-weight: ${s.fontWeight}`);
  else if (s.bold !== undefined && s.bold !== null)
    css.push(`font-weight: ${s.bold ? 700 : 400}`);
  if (s.italic !== undefined && s.italic !== null)
    css.push(`font-style: ${s.italic ? "italic" : "normal"}`);
  const deco = [
    s.underline ? "underline" : "",
    s.strikethrough ? "line-through" : "",
  ].filter(Boolean);
  if (s.underline !== undefined || s.strikethrough !== undefined)
    css.push(`text-decoration: ${deco.length ? deco.join(" ") : "none"}`);
  if (s.color) css.push(`color: ${docColorCss(s.color)}`);
  if (s.letterSpacing !== undefined && s.letterSpacing !== null)
    css.push(`letter-spacing: ${round(s.letterSpacing * scale)}px`);
  // Смещение не меняет высоту строки, как в mk-render: сдвиг, а не vertical-align.
  const [part, rise] = scriptMetrics(s.script);
  if (part !== 1) {
    // Кегль куска уменьшается от своего или от кегля поля; сдвиг — в долях исходного кегля.
    if (s.fontSize != null) css.push(`font-size: ${round(s.fontSize * part * scale)}px`);
    else css.push(`font-size: ${part * 100}%`);
    css.push("position: relative", `top: calc(${round(-rise / part)}em - ${round((s.baselineShift ?? 0) * scale)}px)`);
  } else if (s.baselineShift !== undefined && s.baselineShift !== null)
    css.push("position: relative", `top: ${round(-s.baselineShift * scale)}px`);
  if (s.capitalization) css.push(...capitalizationCss(s.capitalization));
  if (s.ligatures) css.push(`font-variant-ligatures: ${LIGATURE_CSS[s.ligatures]}`);
  if (s.outline)
    css.push(
      s.outline.on && s.outline.width > 0
        ? `-webkit-text-stroke: ${round(s.outline.width * scale)}px ${docColorCss(s.outline.color)}`
        : "-webkit-text-stroke: 0",
    );
  if (s.textShadow)
    css.push(
      s.textShadow.on
        ? `text-shadow: ${round(s.textShadow.offsetX * scale)}px ${round(s.textShadow.offsetY * scale)}px ${round(s.textShadow.blur * scale)}px ${docColorCss(s.textShadow.color)}`
        : "text-shadow: none",
    );
  if (s.highlight) css.push(`background-color: ${docColorCss(s.highlight)}`);
  return css.join("; ");
}

/** Доля кегля и сдвиг вверх в долях кегля, как TextScript::metrics в mk-model. */
export const SCRIPT_SCALE = 2 / 3;
export function scriptMetrics(script: TextScript | undefined): [number, number] {
  if (script === "superscript") return [SCRIPT_SCALE, 0.24];
  if (script === "subscript") return [SCRIPT_SCALE, -0.07];
  return [1, 0];
}

const LIGATURE_CSS: Record<Ligatures, string> = {
  default: "normal",
  none: "none",
  all: "common-ligatures discretionary-ligatures",
};

/** Регистр в поле ввода: текст в модели остаётся как набран. */
export function capitalizationCss(c: Capitalization): string[] {
  if (c === "allCaps") return ["text-transform: uppercase", "font-variant: normal"];
  if (c === "smallCaps") return ["font-variant: small-caps", "text-transform: none"];
  if (c === "titleCase" || c === "startCase") return ["text-transform: capitalize", "font-variant: normal"];
  return ["text-transform: none", "font-variant: normal"];
}

/**
 * Поля, которые нельзя прочитать из CSS без потерь (насыщенность, смещение,
 * регистр, имя стиля символов), лежат в data-атрибутах куска.
 */
export function charStyleData(s: CharStyle, charStyleName?: string): string {
  const attrs: string[] = [];
  if (s.fontWeight !== undefined && s.fontWeight !== null)
    attrs.push(`data-fw="${s.fontWeight}"`);
  if (s.baselineShift !== undefined && s.baselineShift !== null)
    attrs.push(`data-bl="${s.baselineShift}"`);
  if (s.capitalization) attrs.push(`data-caps="${s.capitalization}"`);
  if (s.script) attrs.push(`data-script="${s.script}"`);
  if (s.ligatures) attrs.push(`data-lig="${s.ligatures}"`);
  if (s.outline) attrs.push(`data-ol="${escapeAttr(JSON.stringify(s.outline))}"`);
  if (s.textShadow) attrs.push(`data-tsh="${escapeAttr(JSON.stringify(s.textShadow))}"`);
  if (s.highlight) attrs.push(`data-hl="${s.highlight}"`);
  if (charStyleName) attrs.push(`data-cs="${escapeAttr(charStyleName)}"`);
  return attrs.join(" ");
}

const round = (n: number) => Math.round(n * 100) / 100;

export function bodyToHtml(content: TextContent, scale: number, theme?: Theme): string {
  return content.body.paragraphs
    .map((p, i) => {
      // Кегль абзаца: стиля абзаца, если он свой у абзаца, иначе всего поля.
      const fieldSize = theme ? resolveCharStyle(theme, content, {}, p.style).fontSize : undefined;
      const align = cssAlign(p.style.align, p.runs.map((r) => r.text).join(""));
      // Без темы (панель заметок): если у всех непустых кусков абзаца задан кегль, ставим
      // минимальный на <div>, чтобы невидимая опора строки 22px не раздувала межстрочный интервал.
      const nonEmpty = p.runs.filter((r) => r.text.length > 0);
      const strutSize =
        theme === undefined &&
        nonEmpty.length > 0 &&
        nonEmpty.every((r) => r.style.fontSize !== undefined && r.style.fontSize !== null)
          ? Math.min(...nonEmpty.map((r) => r.style.fontSize!))
          : undefined;
      const divCss = [
        align ? `text-align: ${align}` : "",
        strutSize !== undefined ? `font-size: ${round(strutSize * scale)}px` : "",
      ]
        .filter(Boolean)
        .join("; ");
      const style = divCss
        ? `${p.style.align === "auto" ? ' data-align="auto"' : ""} style="${divCss}"`
        : "";
      const named = (r: TextRun) =>
        r.charStyleName
          ? theme?.charStyles.find((c) => c.name === r.charStyleName)?.style
          : undefined;
      // Кегль абзаца в поле — по самому мелкому куску (paragraphLayout).
      // Куски без своего кегля тогда показываются кеглем объекта явно.
      const smaller =
        theme !== undefined &&
        fieldSize !== undefined &&
        p.runs.some((r) => runStyle(theme, content, r, p.style).fontSize < fieldSize);
      const runs = p.runs
        .filter((r) => r.text.length > 0)
        .map((r) => {
          const n = named(r);
          let css = [n ? charStyleCss(n, scale) : "", charStyleCss(r.style, scale)]
            .filter(Boolean)
            .join("; ");
          let data = charStyleData(r.style, r.charStyleName);
          if (smaller && r.style.fontSize == null && n?.fontSize == null) {
            css = [css, `font-size: ${round(fieldSize! * scriptMetrics(r.style.script ?? n?.script)[0] * scale)}px`].filter(Boolean).join("; ");
            data = [data, "data-inh"].filter(Boolean).join(" ");
          }
          return css || data
            ? `<span${data ? ` ${data}` : ""} style="${escapeAttr(css)}">${escapeHtml(r.text)}</span>`
            : escapeHtml(r.text);
        })
        .join("");
      // «\n» последним символом абзаца браузер не показывает новой строкой: добавляем невидимый символ.
      const tail = p.runs.map((r) => r.text).join("").endsWith("\n") ? "\u200B" : "";
      return `<div data-p="${i}" data-level="${p.level}"${style}>${runs + tail || "<br>"}</div>`;
    })
    .join("");
}

function toHex(color: string): string | undefined {
  const c = color.trim().toLowerCase();
  const p3 = docColorFromCss(c);
  if (p3) return p3;
  if (/^#[0-9a-f]{6}([0-9a-f]{2})?$/.test(c)) return c;
  if (/^#[0-9a-f]{3}$/.test(c))
    return `#${c[1]}${c[1]}${c[2]}${c[2]}${c[3]}${c[3]}`;
  const m = c.match(/^rgba?\(([^)]+)\)$/);
  if (!m) return undefined;
  const parts = m[1]
    .split(/[\s,/]+/)
    .filter(Boolean)
    .map(Number);
  const hex = (n: number) =>
    Math.max(0, Math.min(255, Math.round(n)))
      .toString(16)
      .padStart(2, "0");
  const base = `#${hex(parts[0])}${hex(parts[1])}${hex(parts[2])}`;
  return parts.length > 3 && parts[3] < 1 ? base + hex(parts[3] * 255) : base;
}

/** Стиль, который задают элемент и его предки до абзаца. */
export function styleFromElements(
  chain: Element[],
  scale: number,
): { style: CharStyle; charStyleName?: string } {
  const s: CharStyle = {};
  let charStyleName: string | undefined;
  // От дальнего предка к ближнему: ближний важнее.
  for (const el of chain) {
    const tag = el.tagName.toLowerCase();
    if (tag === "b" || tag === "strong") s.bold = true;
    if (tag === "i" || tag === "em") s.italic = true;
    if (tag === "u") s.underline = true;
    if (tag === "s" || tag === "strike") s.strikethrough = true;
    if (tag === "font") {
      const color = el.getAttribute("color");
      if (color) s.color = toHex(color) ?? s.color;
      const face = el.getAttribute("face");
      if (face) s.fontFamily = face.replace(/["']/g, "");
    }
    const st = (el as HTMLElement).style;
    if (!st) continue;
    const weight = el.getAttribute("data-fw");
    if (weight) s.fontWeight = Number(weight);
    else if (st.fontWeight) {
      s.bold = st.fontWeight === "bold" || Number(st.fontWeight) >= 600;
      // Новая жирность из поля (⌘B) главнее прежней насыщенности.
      delete s.fontWeight;
    }
    const shift = el.getAttribute("data-bl");
    if (shift) s.baselineShift = Number(shift);
    const caps = el.getAttribute("data-caps");
    if (caps) s.capitalization = caps as Capitalization;
    const script = el.getAttribute("data-script");
    if (script) s.script = script as TextScript;
    const lig = el.getAttribute("data-lig");
    if (lig) s.ligatures = lig as Ligatures;
    const ol = el.getAttribute("data-ol");
    if (ol) s.outline = JSON.parse(ol) as TextOutline;
    const tsh = el.getAttribute("data-tsh");
    if (tsh) s.textShadow = JSON.parse(tsh) as TextShadow;
    const hl = el.getAttribute("data-hl");
    if (hl) s.highlight = hl;
    if (el.hasAttribute("data-cs")) charStyleName = el.getAttribute("data-cs") || undefined;
    if (st.fontStyle)
      s.italic = st.fontStyle === "italic" || st.fontStyle === "oblique";
    const deco = st.textDecorationLine || st.textDecoration;
    if (deco) {
      s.underline = deco.includes("underline");
      s.strikethrough = deco.includes("line-through");
    }
    // P3 из style читаем и как текст: не всякий движок разбора CSS знает color(display-p3 …).
    const p3 = /(?:^|;)\s*color:\s*(color\([^)]*\))/i.exec(el.getAttribute("style") ?? "")?.[1];
    const color = st.color || p3;
    if (color) s.color = toHex(color) ?? s.color;
    // data-inh: кегль объекта, показанный явно (bodyToHtml), — не свой кегль куска.
    if (st.fontSize && st.fontSize.endsWith("px") && !el.hasAttribute("data-inh"))
      s.fontSize = Math.round((parseFloat(st.fontSize) / scale / scriptMetrics(script as TextScript | undefined)[0]) * 2) / 2;
    if (st.fontFamily)
      s.fontFamily = st.fontFamily.split(",")[0].replace(/["']/g, "").trim();
    if (st.letterSpacing && st.letterSpacing.endsWith("px"))
      s.letterSpacing = round(parseFloat(st.letterSpacing) / scale);
  }
  // Поля, которые не задавались, не должны появиться как undefined.
  return {
    style: Object.fromEntries(
      Object.entries(s).filter(([, v]) => v !== undefined),
    ) as CharStyle,
    charStyleName,
  };
}

const sameStyle = (
  a: { style: CharStyle; charStyleName?: string },
  b: { style: CharStyle; charStyleName?: string },
) =>
  a.charStyleName === b.charStyleName &&
  JSON.stringify(Object.entries(a.style).sort()) ===
    JSON.stringify(Object.entries(b.style).sort());

/** Убрать из куска то, что и так даёт его стиль символов (в поле оно показано CSS-ом стиля). */
function withoutNamedStyle(
  style: CharStyle,
  name: string | undefined,
  theme: Theme | undefined,
): CharStyle {
  const named = name ? theme?.charStyles.find((c) => c.name === name)?.style : undefined;
  if (!named) return style;
  const out = { ...style } as Record<string, unknown>;
  for (const [k, v] of Object.entries(named))
    if (v !== undefined && JSON.stringify(out[k]) === JSON.stringify(v)) delete out[k];
  return out as CharStyle;
}

const BLOCKS = new Set([
  "div",
  "p",
  "li",
  "h1",
  "h2",
  "h3",
  "h4",
  "h5",
  "h6",
  "blockquote",
]);

/** Прочитать текст из поля ввода. Стиль абзацев берётся из `base` по data-p. */
export function htmlToBody(
  root: HTMLElement,
  scale: number,
  base: TextContent,
  theme?: Theme,
): TextBody {
  type Draft = {
    runs: { text: string; style: CharStyle; charStyleName?: string }[];
    block: Element | null;
  };
  const paragraphs: Paragraph[] = [];
  const finished: Draft[] = [];
  let current = null as Draft | null;

  const startParagraph = (block: Element | null) => {
    current = { runs: [], block };
    finished.push(current);
  };

  const walk = (node: Node, chain: Element[], block: Element | null) => {
    if (node.nodeType === 3) {
      const text = node.textContent ?? "";
      // Узел из одних невидимых символов — опора курсора (после переноса в конце абзаца), не текст.
      if (!text.replace(/\u200B/g, "")) return;
      if (!current || current.block !== block) startParagraph(block);
      const found = styleFromElements(chain, scale);
      const style = {
        style: withoutNamedStyle(found.style, found.charStyleName, theme),
        charStyleName: found.charStyleName,
      };
      const runs = current!.runs;
      const last = runs[runs.length - 1];
      if (last && sameStyle(last, style)) last.text += text;
      else
        runs.push({
          text,
          style: style.style,
          ...(style.charStyleName ? { charStyleName: style.charStyleName } : {}),
        });
      return;
    }
    if (node.nodeType !== 1) return;
    const el = node as Element;
    const tag = el.tagName.toLowerCase();
    if (tag === "br") {
      // <br> в пустом абзаце — заглушка WebKit; между текстом — новый абзац.
      if (current && current.block === block && current.runs.length > 0)
        startParagraph(block);
      else if (!current || current.block !== block) startParagraph(block);
      return;
    }
    if (BLOCKS.has(tag)) {
      startParagraph(el);
      for (const child of Array.from(el.childNodes)) walk(child, [], el);
      current = null;
      return;
    }
    for (const child of Array.from(el.childNodes))
      walk(child, [...chain, el], block);
  };

  for (const child of Array.from(root.childNodes)) walk(child, [], null);

  for (const p of finished) {
    const block = p.block as HTMLElement | null;
    const index = Number(block?.getAttribute("data-p") ?? NaN);
    const original = Number.isInteger(index)
      ? base.body.paragraphs[index]
      : undefined;
    const style = { ...(original?.style ?? {}) };
    const align = block?.getAttribute("data-align") === "auto" ? "auto" : block?.style?.textAlign;
    if (align && ["left", "center", "right", "justify", "auto"].includes(align))
      style.align = align as TextAlign;
    const levelAttr = block?.getAttribute("data-level");
    const level =
      levelAttr !== null && levelAttr !== undefined
        ? Number(levelAttr) || 0
        : (original?.level ?? 0);
    // Невидимый символ, который держит видимой строку после «\n» в конце абзаца (bodyToHtml, insertLineBreak),
    // в текст не идёт — ни в конце, ни сразу после «\n» (человек набрал за ним). Свои невидимые символы
    // человека в других местах остаются.
    if (p.runs.some((r) => r.text.includes("\n"))) {
      let afterBreak = false;
      for (const r of p.runs) {
        let out = "";
        for (const ch of r.text) {
          if (ch === "\u200B" && afterBreak) continue;
          out += ch;
          afterBreak = ch === "\n";
        }
        r.text = out;
      }
      p.runs = p.runs.filter((r, i) => r.text || (i === 0 && p.runs.length === 1));
      for (let last = p.runs[p.runs.length - 1]; last && /\u200B$/.test(last.text); last = p.runs[p.runs.length - 1]) {
        last.text = last.text.replace(/\u200B+$/, "");
        if (!last.text) p.runs.pop();
      }
    }
    paragraphs.push({
      runs: p.runs.length ? p.runs : [{ text: "", style: {} }],
      style,
      level,
    });
  }
  if (paragraphs.length === 0)
    paragraphs.push({ runs: [{ text: "", style: {} }], style: {}, level: 0 });
  return { paragraphs };
}
