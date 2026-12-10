// Слово вокруг места в тексте — для двойного щелчка, как в Keynote.

const words = new Intl.Segmenter(undefined, { granularity: "word" });

/** Начало и конец слова, в котором (или сразу за которым) стоит `offset`; вне слов — пустой отрезок в точке. */
export function wordAt(text: string, offset: number): [number, number] {
  let before: [number, number] | null = null;
  for (const s of words.segment(text)) {
    if (!s.isWordLike) continue;
    const end = s.index + s.segment.length;
    if (s.index <= offset && offset < end) return [s.index, end];
    if (end === offset) before = [s.index, end];
  }
  return before ?? [offset, offset];
}
