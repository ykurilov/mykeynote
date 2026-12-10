// Функции формул для обзора в инспекторе, как у Keynote: разделы, описание, синтаксис.
// Тот же список проверяет ядро — каждый пример считается (crates/model/tests/formula.rs).
import catalog from "./fixtures/formulaFunctions.json";
import help from "./fixtures/formulaFunctionHelp.json";

export interface FormulaFunction {
  name: string;
  category: string;
  syntax: string;
  about: string;
  /** Аргументы по порядку синтаксиса: имя и что в него подставить. */
  args: { name: string; about: string }[];
  /** Подробная справка: примечания и примеры [формула, результат, пояснение]. */
  notes: string[];
  examples: [string, string, string][];
}

const ALL = "Все";
const RECENT = "Недавние";
const byName = (a: FormulaFunction, b: FormulaFunction) => a.name.localeCompare(b.name, "ru");
const HELP = new Map(help.functions.map((h) => [h.name, h]));
const FUNCTIONS: FormulaFunction[] = catalog.functions
  .map(({ name, category, syntax, about, args, example }) => {
    const h = HELP.get(name);
    const examples = (h?.examples ?? []) as [string, string, string][];
    return { name, category, syntax, about, args, notes: h?.notes ?? [], examples: [[example[0], example[1], ""] as [string, string, string], ...examples] };
  })
  .sort(byName);

export const FUNCTION_CATEGORIES = [ALL, RECENT, ...[...new Set(FUNCTIONS.map((f) => f.category))].sort((a, b) => a.localeCompare(b, "ru"))];

// «счет» находит «СЧЁТ»: ё и е при поиске одно и то же.
const plain = (s: string) => s.trim().toLocaleUpperCase("ru").replaceAll("Ё", "Е");

/** Вставленные за сеанс функции, последняя первой. */
let recent: string[] = [];
const RECENT_LIMIT = 10;

export function rememberFunction(name: string) {
  recent = [name, ...recent.filter((n) => n !== name)].slice(0, RECENT_LIMIT);
}

/** Функции раздела, имя которых содержит `query`. */
export function functionsIn(category: string, query = ""): FormulaFunction[] {
  const q = plain(query);
  const pool =
    category === RECENT
      ? recent.flatMap((n) => FUNCTIONS.filter((f) => f.name === n))
      : FUNCTIONS.filter((f) => category === ALL || f.category === category);
  return pool.filter((f) => plain(f.name).includes(q));
}

/** Аргументы из синтаксиса «ИМЯ(а; [б])» по порядку; у функции без аргументов — пусто. */
export function syntaxParams(syntax: string): string[] {
  const inside = syntax.slice(syntax.indexOf("(") + 1, -1).trim();
  return inside ? inside.split(";").map((a) => a.trim()) : [];
}
