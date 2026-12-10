// Окно «Найти и заменить», как панель Keynote: шестерёнка с настройками поиска,
// поле «Найти», стрелки «‹ ›», в режиме замены — поле «Заменить» и кнопка замены.
// Ищет ядро (doc_find) в последнем окне презентации; найденное показывает то окно.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useEffect, useRef, useState } from "react";

import type { SearchQuery } from "../bindings/SearchQuery";
import type { TextMatch } from "../bindings/TextMatch";
import { core } from "../core/api";
import { onWorkspaceEvent } from "../core/events";
import { popupMenu } from "../editor/ui/Popover";
import { keepCurrent, stepIndex } from "./logic";
import type { FindShow } from "../editor/findSync";

import "./find.css";

// Размеры панели Keynote в точках (под строкой заголовка).
const WIDTH = 520;
/** Строка заголовка служебной панели, как у Keynote; рисуется здесь (см. `find_panel.rs`). */
const TITLEBAR = 19;
const HEIGHT = { find: TITLEBAR + 61.5, replace: TITLEBAR + 131.5 };

interface FindUse {
  text: string;
  replace: boolean;
}

export function FindPanel() {
  const [text, setText] = useState("");
  const [withText, setWithText] = useState("");
  const [replaceMode, setReplaceMode] = useState(false);
  // Окно не в фокусе — заголовок бледнее, как у панелей macOS.
  const [active, setActive] = useState(() => document.hasFocus());
  useEffect(() => {
    const on = () => setActive(true);
    const off = () => setActive(false);
    window.addEventListener("focus", on);
    window.addEventListener("blur", off);
    return () => {
      window.removeEventListener("focus", on);
      window.removeEventListener("blur", off);
    };
  }, []);
  const [options, setOptions] = useState({
    matchCase: false,
    wholeWords: false,
  });
  const [matches, setMatches] = useState<TextMatch[]>([]);
  const [current, setCurrent] = useState<number | null>(null);
  const field = useRef<HTMLInputElement>(null);
  const withField = useRef<HTMLInputElement>(null);
  const state = useRef({ text, options, matches, current });
  state.current = { text, options, matches, current };

  const query = (): SearchQuery => ({
    text: state.current.text,
    ...state.current.options,
  });
  const target = () => invoke<string | null>("window_find_target");

  // Новый поиск: при вводе, смене настроек и правке документа.
  const search = useCallback(async (keep: boolean) => {
    const doc = await target();
    const found =
      doc && state.current.text ? await core.find(doc, query()) : [];
    const was =
      state.current.current === null
        ? null
        : (state.current.matches[state.current.current] ?? null);
    // Как у Keynote: сразу текущее — первое найденное.
    const at = found.length
      ? ((keep ? keepCurrent(found, was) : null) ?? 0)
      : null;
    await show(at, found);
  }, []);

  /** Текущее найденное — окну документа: плашки и переход на слайд. */
  const show = async (index: number | null, list = state.current.matches) => {
    setMatches(list);
    setCurrent(index);
    state.current = { ...state.current, matches: list, current: index };
    const doc = await target();
    const found: FindShow = { matches: list, current: index };
    if (doc) await invoke("window_find_show", { doc, found });
  };

  const step = (by: 1 | -1) =>
    void show(
      stepIndex(state.current.matches.length, state.current.current, by),
    );

  const replace = async (how: "all" | "one" | "oneAndFind") => {
    const doc = await target();
    const { matches: list, current: at } = state.current;
    if (!doc || !state.current.text) return;
    if (how === "all") {
      await core.replace(doc, query(), withText);
      return;
    }
    const one = at === null ? null : list[at];
    if (!one) return;
    await core.replace(doc, query(), withText, one);
    if (how === "oneAndFind") {
      const found = await core.find(doc, query());
      await show(found.length ? Math.min(at!, found.length - 1) : null, found);
    }
  };

  useEffect(() => {
    void search(false);
  }, [text, options, search]);

  useEffect(() => {
    void getCurrentWindow().setSize(
      new LogicalSize(WIDTH, replaceMode ? HEIGHT.replace : HEIGHT.find),
    );
    // Как у Keynote: в режиме замены курсор — в поле «Заменить».
    if (replaceMode) withField.current?.focus();
  }, [replaceMode]);

  useEffect(() => {
    const take = (u: FindUse) => {
      if (u.replace) {
        setReplaceMode(true);
        setWithText(u.text);
      } else setText(u.text);
    };
    const offs = [
      listen<number>("find-step", (e) => step(e.payload < 0 ? -1 : 1)),
      listen<FindUse>("find-use", (e) => take(e.payload)),
      onWorkspaceEvent(() => void search(true)),
      // Панель показана снова, не успев закрыться: вернуть плашки окну документа.
      listen<boolean>("find-panel-open", (e) => e.payload && void search(true)),
    ];
    void invoke<FindUse | null>("window_find_pending").then(
      (u) => u && take(u),
    );
    field.current?.focus();
    return () => offs.forEach((p) => void p.then((off) => off()));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const gear = (e: React.MouseEvent<HTMLButtonElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    void popupMenu(
      [
        {
          label: "Найти",
          checked: !replaceMode,
          onSelect: () => setReplaceMode(false),
        },
        {
          label: "Найти и заменить",
          checked: replaceMode,
          onSelect: () => setReplaceMode(true),
        },
        "separator",
        {
          label: "Целые слова",
          checked: options.wholeWords,
          onSelect: () =>
            setOptions((o) => ({ ...o, wholeWords: !o.wholeWords })),
        },
        {
          label: "Учитывать регистр",
          checked: options.matchCase,
          onSelect: () =>
            setOptions((o) => ({ ...o, matchCase: !o.matchCase })),
        },
      ],
      r.left,
      r.bottom + 4,
    );
  };

  const keys = (e: React.KeyboardEvent) => {
    if (e.key === "Enter") {
      e.preventDefault();
      step(e.shiftKey ? -1 : 1);
    } else if (e.key === "Escape") {
      e.preventDefault();
      void getCurrentWindow().close();
    }
  };

  const none = matches.length === 0;
  const count = text ? (none ? "Не найдено" : `${matches.length} найдено`) : "";

  const arrowsBlock = (
    <div className="find__arrows" role="group">
      <button
        type="button"
        disabled={none}
        aria-label="Найти предыдущее"
        onClick={() => step(-1)}
      >
        <svg viewBox="0 0 8 14" width="8" height="14" aria-hidden>
          <path
            d="M6.5 1.5 1.5 7l5 5.5"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </button>
      <button
        type="button"
        disabled={none}
        aria-label="Найти следующее"
        onClick={() => step(1)}
      >
        <svg viewBox="0 0 8 14" width="8" height="14" aria-hidden>
          <path
            d="m1.5 1.5 5 5.5-5 5.5"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </svg>
      </button>
    </div>
  );

  return (
    <>
      <div
        className={`find__titlebar${active ? "" : " find__titlebar--inactive"}`}
        data-tauri-drag-region
      >
        <span>Найти и заменить</span>
      </div>
      <div
        className={`find${replaceMode ? " find--replace" : ""}`}
        onKeyDown={keys}
      >
        <div className="find__row">
          <button
            type="button"
            className="find__gear"
            aria-label="Настройки поиска"
            onMouseDown={(e) => e.preventDefault()}
            onClick={gear}
          >
            <svg viewBox="0 0 16 16" width="14" height="14" aria-hidden>
              <path d="M8 5.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6zm6.4 3.9-1.4.3a5 5 0 0 1-.5 1.2l.8 1.2-1.1 1.1-1.2-.8a5 5 0 0 1-1.2.5l-.3 1.4H7.1l-.3-1.4a5 5 0 0 1-1.2-.5l-1.2.8-1.1-1.1.8-1.2a5 5 0 0 1-.5-1.2l-1.4-.3V6.9l1.4-.3a5 5 0 0 1 .5-1.2l-.8-1.2 1.1-1.1 1.2.8a5 5 0 0 1 1.2-.5l.3-1.4h1.8l.3 1.4a5 5 0 0 1 1.2.5l1.2-.8 1.1 1.1-.8 1.2a5 5 0 0 1 .5 1.2l1.4.3z" />
            </svg>
            <span className="find__chevron" aria-hidden>
              <svg viewBox="0 0 8 8" width="8" height="8">
                <path
                  d="M1.5 3 4 5.5 6.5 3"
                  fill="none"
                  stroke="currentColor"
                  strokeWidth="1.4"
                  strokeLinecap="round"
                  strokeLinejoin="round"
                />
              </svg>
            </span>
          </button>
          <label className="find__field">
            <svg
              className="find__glass"
              viewBox="0 0 20 14"
              width="20"
              height="14"
              aria-hidden
            >
              <circle
                cx="5.8"
                cy="5.8"
                r="4.6"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.3"
              />
              <path
                d="m9.2 9.2 3.6 3.6"
                stroke="currentColor"
                strokeWidth="1.4"
                strokeLinecap="round"
              />
              <path
                d="m14 6.5 2.2 2.2 2.2-2.2"
                fill="none"
                stroke="currentColor"
                strokeWidth="1.2"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            </svg>
            <input
              ref={field}
              value={text}
              placeholder="Найти"
              spellCheck={false}
              onChange={(e) => setText(e.target.value)}
              aria-label="Найти"
            />
            {count ? <span className="find__count">{count}</span> : null}
            {text ? (
              <button
                type="button"
                className="find__clear"
                aria-label="Очистить"
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => setText("")}
              >
                <svg viewBox="0 0 14 14" width="13" height="13" aria-hidden>
                  <circle cx="7" cy="7" r="7" fill="currentColor" />
                  <path
                    d="m4.6 4.6 4.8 4.8m0-4.8-4.8 4.8"
                    stroke="#fff"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                  />
                </svg>
              </button>
            ) : null}
          </label>
          {replaceMode ? null : arrowsBlock}
        </div>
        {replaceMode ? (
          <>
            <div className="find__row">
              <span className="find__spacer" />
              <label className="find__field">
                <svg
                  className="find__pencil"
                  viewBox="0 0 14 14"
                  width="13"
                  height="13"
                  aria-hidden
                >
                  {/* Залитый толстый карандаш с отдельным колпачком, как у Keynote. */}
                  <path d="M1.8 12.2 2.5 10.2 8.9 3.8 10.2 5.1 3.8 11.5z" fill="currentColor" />
                  <path d="M10 2.7 11.3 1.4 12.6 2.7 11.3 4z" fill="currentColor" />
                </svg>
                <input
                  ref={withField}
                  value={withText}
                  placeholder="Заменить"
                  spellCheck={false}
                  onChange={(e) => setWithText(e.target.value)}
                  aria-label="Заменить"
                />
              </label>
            </div>
            <div className="find__row find__row--buttons">
              <span className="find__spacer" />
              <button
                type="button"
                className="find__button"
                disabled={none}
                onClick={() => void replace("all")}
              >
                Заменить все
              </button>
              <button
                type="button"
                className="find__button"
                disabled={none}
                onClick={() => void replace("oneAndFind")}
              >
                Заменить и найти
              </button>
              <button
                type="button"
                className="find__button"
                disabled={none}
                onClick={() => void replace("one")}
              >
                Заменить
              </button>
              {arrowsBlock}
            </div>
          </>
        ) : null}
      </div>
    </>
  );
}
