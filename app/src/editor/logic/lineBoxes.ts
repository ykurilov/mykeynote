// Строки абзацев поля ввода (высота и база) — у ядра, по той же формуле, что вёрстка слайда
// (crates/render/src/line_box.rs). Своей копии формулы и метрик шрифта у поля нет.
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { LineSpacingRule } from "../../bindings/LineSpacingRule";
import type { ParagraphLineBoxes } from "../../bindings/ParagraphLineBoxes";
import { coreAnswers } from "./coreAnswers";
import type { ResolvedCharStyle } from "./textStyle";

/** Предел памяти: столько разных стилей поле не держит; старые ответы вытесняются первыми. */
export const LINE_BOX_CACHE_LIMIT = 2000;

const answers = coreAnswers<LineBoxQuery, ParagraphLineBoxes>(
  async (queries) => (await import("../editorApi")).editorApi.lineBoxes(queries),
  LINE_BOX_CACHE_LIMIT,
);

/**
 * Запрос строк куска `style` по правилу абзаца. Кегль — как его показывает поле (с автоподбором
 * и уменьшением индекса), точки интервала — с автоподбором. Кегль до сотых и начертание — как
 * поле их задаёт в CSS: запрос по стилю модели и по элементу поля (fieldLines) совпадают.
 */
export function lineBoxQuery(style: ResolvedCharStyle, rule: LineSpacingRule, value: number): LineBoxQuery {
  const weight = style.bold && style.fontWeight < 600 ? 700 : style.fontWeight;
  return {
    style: { fontFamily: style.fontFamily, fontSize: Math.round(style.fontSize * 100) / 100, fontWeight: weight, bold: weight >= 600, italic: style.italic, script: style.script },
    rule,
    value,
  };
}

/** Откуда брать строки (тесты подставляют свой расчёт). */
export const setLineBoxSource = (next: (queries: LineBoxQuery[]) => Promise<ParagraphLineBoxes[]>) => answers.setSource(next);
/** Строки из памяти; нет — запрос уходит ядру, по ответу подписчики раскладывают поле заново. */
export const cachedLineBoxes = (q: LineBoxQuery) => answers.cached(q);
/** Получить строки всех запросов (вход в поле ждёт их, чтобы текст не прыгнул). */
export const loadLineBoxes = (queries: LineBoxQuery[]) => answers.load(queries);
/** Подписка на новые ответы ядра; возвращает отписку. */
export const onLineBoxes = (listener: () => void) => answers.subscribe(listener);
/** Номер последнего ответа ядра: компонент перерисовывается, когда строки пришли. */
export const useLineBoxesVersion = () => answers.useVersion();
