// Цвета документа (`#rrggbb[aa]`) — числа в пространстве Display P3: так их показывает Keynote.
// В CSS и SVG окна приложения они идут как `color(display-p3 …)`, иначе WebKit прочтёт их как sRGB и цвет поблекнет.

const round = (v: number, digits: number) => String(Math.round(v * 10 ** digits) / 10 ** digits);

/** CSS-цвет для цвета документа; не hex (`none`, `transparent`) — как есть. */
export function docColorCss(color: string): string {
  const m = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})?$/i.exec(color.trim());
  if (!m) return color;
  const [r, g, b] = [m[1], m[2], m[3]].map((h) => round(parseInt(h, 16) / 255, 4));
  const a = m[4] === undefined ? "" : ` / ${round(parseInt(m[4], 16) / 255, 3)}`;
  return `color(display-p3 ${r} ${g} ${b}${a})`;
}

/** Обратно: `color(display-p3 …)` → hex документа с теми же числами; другое — undefined. */
export function docColorFromCss(css: string): string | undefined {
  const m = /^color\(\s*display-p3\s+([\d.]+)\s+([\d.]+)\s+([\d.]+)\s*(?:\/\s*([\d.]+%?))?\s*\)$/i.exec(css.trim());
  if (!m) return undefined;
  const hex = (v: number) => Math.max(0, Math.min(255, Math.round(v * 255))).toString(16).padStart(2, "0");
  const base = `#${hex(Number(m[1]))}${hex(Number(m[2]))}${hex(Number(m[3]))}`;
  if (m[4] === undefined) return base;
  const a = m[4].endsWith("%") ? Number(m[4].slice(0, -1)) / 100 : Number(m[4]);
  return a < 1 ? base + hex(a) : base;
}
