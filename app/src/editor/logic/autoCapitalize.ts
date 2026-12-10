// Заглавная в начале предложения, как у Keynote при включённой настройке macOS
// «Автоматически писать с заглавной»: когда слово закончено (пробел или знак
// препинания), первое слово абзаца или предложения получает заглавную букву.
// Слова не исправляются — только регистр первой буквы.

/** Знак, которым кончается слово. */
const WORD_END = /[\s.,!?;:…)»"”]$/u;
/** Конец предложения перед пробелом. */
const SENTENCE_END = /[.!?…]["»”)]*\s+$/u;
/** Открывающие кавычки и скобки перед первым словом. */
const OPENERS = /["«“(]*$/u;

/**
 * `before` — текст абзаца до курсора, вместе с только что набранным знаком.
 * Возвращает место буквы, которую сделать заглавной, или `null`.
 */
export function capitalizeIndex(before: string): number | null {
  if (!WORD_END.test(before)) return null;
  const body = before.slice(0, -1).replace(/["»”)]+$/u, "");
  const m = /[\p{L}\p{N}'’.-]+$/u.exec(body);
  if (!m) return null;
  const word = m[0];
  const start = m.index;
  const lead = body.slice(0, start).replace(OPENERS, "");
  const sentenceStart = lead.trim() === "" || SENTENCE_END.test(lead);
  if (!sentenceStart) return null;
  // Слово с точкой внутри — адрес или имя файла, его не трогаем.
  if (/\.\p{L}/u.test(word)) return null;
  const first = word[0];
  if (!/\p{Ll}/u.test(first) || first.toUpperCase() === first) return null;
  return start;
}
