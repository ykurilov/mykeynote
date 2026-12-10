/** Кусок текста поля: начало и длина в единицах UTF-16, абзацы — через `\n` (как совпадения поиска в ядре). */
export interface TextRange {
  start: number;
  len: number;
}

/** Выделение куска `range` в поле с абзацами `div[data-p]`; `null`, если текста столько нет. */
export function rangeOfText(field: HTMLElement, range: TextRange): Range | null {
  const paragraphs = Array.from(field.querySelectorAll<HTMLElement>(":scope > [data-p]"));
  const end = range.start + range.len;
  let base = 0;
  let from: [Node, number] | null = null;
  let to: [Node, number] | null = null;
  for (const p of paragraphs) {
    const walker = document.createTreeWalker(p, NodeFilter.SHOW_TEXT);
    let pos = base;
    let last: [Node, number] = [p, 0];
    for (let node = walker.nextNode() as Text | null; node; node = walker.nextNode() as Text | null) {
      const len = node.data.length;
      if (!from && range.start <= pos + len) from = [node, range.start - pos];
      if (from && !to && end <= pos + len) to = [node, end - pos];
      pos += len;
      last = [node, len];
    }
    // Пустой абзац или начало/конец ровно на его границе.
    if (!from && range.start === pos) from = last;
    if (from && !to && end === pos) to = last;
    if (to) break;
    base = pos + 1;
  }
  if (!from || !to) return null;
  const r = document.createRange();
  r.setStart(from[0], from[1]);
  r.setEnd(to[0], to[1]);
  return r;
}
