// Направление письма абзаца без своего направления — у ядра (TextDirection::of_text в mk-model,
// по первой букве с направлением): своей формулы у поля нет, слайд и поле не разойдутся.
import type { TextContent } from "../../bindings/TextContent";
import type { TextDirection } from "../../bindings/TextDirection";
import type { Theme } from "../../bindings/Theme";
import { coreAnswers } from "./coreAnswers";
import { resolveParagraphStyle } from "./textStyle";

/** Предел памяти: столько разных текстов абзацев поле не держит. */
export const TEXT_DIRECTION_CACHE_LIMIT = 2000;

/** Ответ ядра: направление и длина начала текста (в знаках UTF-16), которое его решило; null — буквы с направлением нет. */
export interface TextDirectionAnswer {
  direction: TextDirection;
  decidedBy: number | null;
}

// Направление решает начало абзаца до первой буквы с направлением: ответ хранится под этим
// началом, и набор дальше в абзаце берёт его из памяти, без нового вопроса ядру.
const decidingLengths = new Set<number>();
const answers = coreAnswers<string, TextDirectionAnswer>(
  async (texts) => (await import("../editorApi")).editorApi.textDirections(texts),
  TEXT_DIRECTION_CACHE_LIMIT,
  (text) => text,
  {
    rememberAs(text, a) {
      if (a.decidedBy === null) return `=${text}`;
      decidingLengths.add(a.decidedBy);
      return `^${text.slice(0, a.decidedBy)}`;
    },
    lookupKeys: (text) => [`=${text}`, ...[...decidingLengths].filter((n) => n <= text.length).map((n) => `^${text.slice(0, n)}`)],
  },
);

/** Откуда брать направления (тесты подставляют свой ответ). */
export const setTextDirectionSource = (next: (texts: string[]) => Promise<TextDirectionAnswer[]>) => answers.setSource(next);
/** Направление текста из памяти; нет — вопрос уходит ядру, по ответу поле раскладывается заново. */
export const cachedTextDirection = (text: string): TextDirection | null => answers.cached(text)?.direction ?? null;
/** Получить направления всех текстов (вход в поле и команда направления ждут их). */
export const loadTextDirections = (texts: string[]) => answers.load(texts);
/** Подписка на новые ответы ядра; возвращает отписку. */
export const onTextDirections = (listener: () => void) => answers.subscribe(listener);
/** Номер последнего ответа ядра. */
export const useTextDirectionsVersion = () => answers.useVersion();

/** Тексты абзацев без своего направления: их направление решает ядро. */
export function textsWithoutDirection(content: TextContent, theme: Theme): string[] {
  return content.body.paragraphs
    .filter((p) => !resolveParagraphStyle(theme, content, p.style).direction)
    .map((p) => p.runs.map((r) => r.text).join(""));
}
