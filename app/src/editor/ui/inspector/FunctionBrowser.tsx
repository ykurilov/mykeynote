// Обзор функций, как у Keynote: пока правят формулу ячейки, инспектор показывает
// разделы функций, функции раздела, под ними ‹ › по просмотренным и «Вставить функцию»,
// ниже — описание выбранной: синтаксис, аргументы, примечания и примеры. Двойной щелчок — тоже вставка
// «ИМЯ()» в формулу, в место курсора.
import { useState } from "react";

import { useFormulaInsert } from "../../formulaInsert";
import { FUNCTION_CATEGORIES, functionsIn, rememberFunction, syntaxParams, type FormulaFunction } from "../../logic/formulaFunctions";
import { Body, Heading } from "./common";
import "./function-browser.css";

/** Просмотренные функции и место в этом списке — для кнопок ‹ ›. */
interface Seen {
  names: string[];
  at: number;
}

export function FunctionBrowser() {
  const insert = useFormulaInsert((s) => s.insert);
  const [category, setCategory] = useState(FUNCTION_CATEGORIES[0]);
  const [query, setQuery] = useState("");
  const [seen, setSeen] = useState<Seen>({ names: [], at: -1 });
  const list = functionsIn(category, query);
  const picked = seen.names[seen.at] ?? null;
  const all = functionsIn(FUNCTION_CATEGORIES[0]);
  const fn: FormulaFunction | undefined = all.find((f) => f.name === picked) ?? list[0];
  // Как у Keynote: синим — то, что выбрали последним. Выбрана функция из списка
  // (или открыт «Все») — раздел серый.
  const sectionDim = category === FUNCTION_CATEGORIES[0] || list.some((f) => f.name === picked);
  const pick = (name: string) =>
    setSeen((s) => (s.names[s.at] === name ? s : { names: [...s.names.slice(0, s.at + 1), name], at: s.at + 1 }));
  const put = (name: string) => {
    if (!insert) return;
    rememberFunction(name);
    insert(name);
  };
  // Щелчки по спискам не уводят фокус из поля формулы — курсор остаётся на месте.
  const keepFocus = (e: React.MouseEvent) => e.preventDefault();

  return (
    <>
      <Heading>Функции</Heading>
      <Body>
        <div className="fn-browser">
          <div className="fn-browser__find">
            <svg className="fn-browser__search-icon" viewBox="0 0 12 12" aria-hidden>
              <circle cx="5" cy="5" r="3.6" />
              <path d="M7.7 7.7 11 11" />
            </svg>
            <input
              className="fn-browser__search"
              type="search"
              placeholder="Поиск"
              aria-label="Поиск функции"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              onKeyDown={(e) => e.stopPropagation()}
            />
          </div>
          <div className="fn-browser__lists">
            <ul className="fn-browser__list fn-browser__list--sections" role="listbox" aria-label="Разделы">
              {FUNCTION_CATEGORIES.map((c, i) => [
                // Под «Недавними» — пустая строка-разделитель, как у Keynote.
                i === 2 && <li key="gap" role="separator" className="fn-browser__gap" />,
                <li
                  key={c}
                  role="option"
                  aria-selected={c === category}
                  className={c !== category ? undefined : sectionDim ? "fn-browser__item--dim" : "fn-browser__item--on"}
                  onMouseDown={keepFocus}
                  onClick={() => setCategory(c)}
                >
                  <span className="fn-browser__name">{c}</span>
                </li>,
              ])}
            </ul>
            <ul className="fn-browser__list" role="listbox" aria-label="Функции">
              {list.map((f) => (
                <li
                  key={f.name}
                  role="option"
                  aria-selected={f.name === picked}
                  className={f.name === picked ? "fn-browser__item--on" : undefined}
                  onMouseDown={keepFocus}
                  onClick={() => pick(f.name)}
                  onDoubleClick={() => put(f.name)}
                >
                  {f.name}
                </li>
              ))}
            </ul>
          </div>
          <div className="fn-browser__bar">
            <div className="fn-browser__history">
              <button aria-label="Назад" disabled={seen.at <= 0} onMouseDown={keepFocus} onClick={() => setSeen((s) => ({ ...s, at: s.at - 1 }))}>
                ‹
              </button>
              <button
                aria-label="Вперёд"
                disabled={seen.at >= seen.names.length - 1}
                onMouseDown={keepFocus}
                onClick={() => setSeen((s) => ({ ...s, at: s.at + 1 }))}
              >
                ›
              </button>
            </div>
            <button className="fn-browser__insert" disabled={!fn || !insert} onMouseDown={keepFocus} onClick={() => fn && put(fn.name)}>
              Вставить функцию
            </button>
          </div>
          {fn && <FunctionAbout fn={fn} />}
        </div>
      </Body>
    </>
  );
}

/** Описание как у Keynote: «fx ИМЯ», абзац, синтаксис (имя жирным, аргументы курсивом), список аргументов. */
function FunctionAbout({ fn }: { fn: FormulaFunction }) {
  const open = fn.syntax.indexOf("(");
  const params = syntaxParams(fn.syntax);
  return (
    <div className="fn-browser__about">
      <div className="fn-browser__title">
        <span className="fn-browser__fx" aria-hidden>
          fx
        </span>
        {fn.name}
      </div>
      <p>{fn.about}</p>
      <p className="fn-browser__syntax">
        <b>{fn.syntax.slice(0, open)}</b>(
        {params.map((a, i) => (
          <span key={i}>
            {i > 0 && "; "}
            <i>{a}</i>
          </span>
        ))}
        )
      </p>
      <ul className="fn-browser__args">
        {fn.args.map((a) => (
          <li key={a.name}>
            <i>{a.name}:</i> {a.about}
          </li>
        ))}
      </ul>
      {fn.notes.length > 0 && (
        <>
          <h4 className="fn-browser__head">Примечания</h4>
          <ul className="fn-browser__notes">
            {fn.notes.map((n) => (
              <li key={n}>{n}</li>
            ))}
          </ul>
        </>
      )}
      <h4 className="fn-browser__head">Примеры</h4>
      <ul className="fn-browser__examples">
        {fn.examples.map(([formula, result, why]) => (
          <li key={formula}>
            <code>{formula}</code> возвращает {result}.{why && ` ${why}`}
          </li>
        ))}
      </ul>
    </div>
  );
}
