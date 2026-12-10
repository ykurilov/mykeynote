// Имя стиля в карточке вкладки «Текст», как у Keynote: размер следует за
// кеглем текста, длинное имя сокращается в середине.

/** Размер имени в пикселях по кеглю текста в пунктах (замер Keynote 14.5). */
export function styleCardFontPx(sizePt: number): number {
  return Math.min(10 + sizePt / 6, 28);
}

/** Имя темы чужого PPTX после импорта, как у Keynote 14 (ядро: `FOREIGN_THEME_NAME`). */
export const FOREIGN_THEME_NAME = "Пользовательская тема";

/** Замер Keynote 14.5 на чужом PPTX («Caption*» Arial): кегль текста (пт) — размер имени (px) и сближение букв (px). */
const PPTX_CARD_LOOK_BY_PT: readonly [number, number, number][] = [[12, 16, -1.5], [24, 17, -1.3], [30, 17.625, -0.375], [48, 19.5, 0], [96, 26, 0]];
/** Keynote пишет имя мелкого текста чужого PPTX жирным: 12 и 24 пт — жирное, с 30 пт — обычное. */
const PPTX_CARD_BOLD_BELOW_PT = 27;

export type StyleCardNameLook = { fontPx: number; letterSpacingPx: number; bold: boolean };

/**
 * Вид имени в карточке стиля, как у Keynote. В родной теме — по формуле `styleCardFontPx`.
 * В теме чужого PPTX Keynote пишет имя мелкого текста крупнее, плотнее и жирным: между замерами — по прямой,
 * мельче 12 пт — как 12, с 96 пт — как в родной теме.
 */
export function styleCardNameLook(sizePt: number, themeName: string | undefined): StyleCardNameLook {
  const t = PPTX_CARD_LOOK_BY_PT;
  if (themeName !== FOREIGN_THEME_NAME || sizePt >= t[t.length - 1][0]) return { fontPx: styleCardFontPx(sizePt), letterSpacingPx: 0, bold: false };
  const bold = sizePt < PPTX_CARD_BOLD_BELOW_PT;
  if (sizePt <= t[0][0]) return { fontPx: t[0][1], letterSpacingPx: t[0][2], bold };
  let i = 1;
  while (sizePt > t[i][0]) i++;
  const [[p0, f0, s0], [p1, f1, s1]] = [t[i - 1], t[i]];
  const k = (sizePt - p0) / (p1 - p0);
  return { fontPx: f0 + k * (f1 - f0), letterSpacingPx: s0 + k * (s1 - s0), bold };
}

/**
 * Имя, сокращённое в середине до ширины `avail`, как у Keynote («Осн…текст*»):
 * начало — не шире половины места без «…», конец — сколько осталось;
 * пробелы и знаки препинания у «…» убираются. `headEllipsis` — ширина «…», которую вычитают из места для
 * начала, если она не своя (строки окна «Стили абзацев»).
 */
export function truncateMiddle(text: string, avail: number, measure: (s: string) => number, headEllipsis?: number): string {
  if (measure(text) <= avail) return text;
  const chars = Array.from(text);
  const room = avail - measure("…");
  const headRoom = headEllipsis === undefined ? room : avail - headEllipsis;
  let head = 0;
  while (head < chars.length && measure(chars.slice(0, head + 1).join("")) <= headRoom / 2) head++;
  const headText = chars.slice(0, head).join("");
  const rest = room - measure(headText);
  let tail = 0;
  while (head + tail < chars.length && measure(chars.slice(chars.length - tail - 1).join("")) <= rest) tail++;
  return `${headText.replace(/[\s,.;:]+$/u, "")}…${chars.slice(chars.length - tail).join("").replace(/^[\s,.;:]+/u, "")}`;
}

/** Замер Keynote: кегль стиля (пт) — размер имени в строке окна «Стили абзацев» (px). */
const ROW_FONT_BY_PT: readonly [number, number][] = [[24, 14], [36, 16], [48, 18], [55, 19.2], [85, 26], [116, 31.5], [250, 46]];

/** Размер имени в строке окна «Стили абзацев» по кеглю стиля, как у Keynote: между замерами — по прямой, не меньше 13 и не больше 48. */
export function styleRowFontPx(sizePt: number): number {
  const t = ROW_FONT_BY_PT;
  let i = 1;
  while (i < t.length - 1 && sizePt > t[i][0]) i++;
  const [[p0, f0], [p1, f1]] = [t[i - 1], t[i]];
  const px = f0 + ((sizePt - p0) * (f1 - f0)) / (p1 - p0);
  return Math.min(48, Math.max(13, px));
}

/** Замер Keynote по линиям между строками окна «Стили абзацев»: размер имени (px) — высота строки (px). */
const ROW_HEIGHT_BY_FONT: readonly [number, number][] = [[14, 24], [16, 26], [18, 29.5], [19.2, 30], [22.6, 36], [27.95, 41.5], [41.35, 59.5]];

/** Высота строки окна «Стили абзацев» по кеглю стиля, как у Keynote: следует за размером имени, с шагом в полпикселя. */
export function styleRowHeightPx(sizePt: number): number {
  const f = styleRowFontPx(sizePt);
  const t = ROW_HEIGHT_BY_FONT;
  let i = 1;
  while (i < t.length - 1 && f > t[i][0]) i++;
  const [[f0, h0], [f1, h1]] = [t[i - 1], t[i]];
  return Math.round((h0 + ((f - f0) * (h1 - h0)) / (f1 - f0)) * 2) / 2;
}

/** Цвет имени стиля: свой цвет стиля, а почти чёрный и почти белый — цветом текста окна (иначе пропадёт на фоне). */
export function styleNameColor(color: string | undefined): string | undefined {
  const m = color ? /^#?([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})/i.exec(color) : null;
  if (!m) return undefined;
  const [r, g, b] = [m[1], m[2], m[3]].map((h) => parseInt(h, 16) / 255);
  const lum = 0.2126 * r + 0.7152 * g + 0.0722 * b;
  return lum < 0.12 || lum > 0.88 ? undefined : `#${m[1]}${m[2]}${m[3]}`;
}
