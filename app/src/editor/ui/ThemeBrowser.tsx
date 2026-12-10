// Выбор темы, как у Keynote 14.5 — общий для окна «Выбрать тему» (⌘N) и листа «Изменить тему…».
// Слева боковая панель: «Все темы», «Недавние», разделы тем в порядке Keynote (mk_themes::theme_catalog),
// внизу всегда «Мои темы». Сверху размер слайда. Во «Всех темах» каждый раздел — ряд с прокруткой
// вбок, в разделе — сетка. Заранее выбрана первая тема «Недавних». Подпись выбранной темы — синей плашкой.
import { invoke } from "@tauri-apps/api/core";
import { type ReactNode, useEffect, useRef, useState } from "react";

import type { Theme } from "../../bindings/Theme";
import type { UserTheme } from "../../bindings/UserTheme";
import { editorApi } from "../editorApi";
import type { Size } from "../../bindings/Size";
import { SlideSvg } from "../../core/SlideSvg";

/** Что окна помнят между запусками (app/src-tauri/src/windows/new_theme.rs): недавние темы и размер. */
export type ThemeMemory = { recent: string[]; wide: boolean };
/** Вид: все темы, недавние, свои или раздел каталога по названию. */
type Shown = "all" | "recent" | "mine" | { category: string };
/** Выбранная плитка: одна тема может стоять и в «Недавних», и в своём разделе. */
type Picked = { group: string; id: string };

const RECENT = "Недавние";

/** Плитка темы: встроенная или своя («Мои темы», id `user:…`). */
export type ThemeTile = { id: string; name: string };

/** Раздел своих тем в окнах выбора темы, как у Keynote. */
export const MY_THEMES = "Мои темы";

/** Сетка миниатюр тем: щелчок выбирает, двойной щелчок — выбрать сразу. Общая для «Изменить тему…» и окна новой презентации. */
export function ThemeGrid({ themes, size, picked, onPick, onChoose }: { themes: ThemeTile[]; size: Size; picked: string; onPick: (id: string) => void; onChoose: (id: string) => void }) {
  const [previews, setPreviews] = useState<Record<string, string>>({});
  useEffect(() => {
    let alive = true;
    void editorApi.themePreviews(size).then((pairs) => alive && setPreviews(Object.fromEntries(pairs)));
    return () => {
      alive = false;
    };
  }, [size]);
  return (
    <div className="theme-chooser__grid" role="listbox" aria-label="Темы">
      {themes.map((t) => (
        <button
          type="button"
          key={t.id}
          role="option"
          aria-selected={t.id === picked}
          className={`theme-chooser__item${t.id === picked ? " theme-chooser__item--selected" : ""}`}
          onClick={() => onPick(t.id)}
          onDoubleClick={() => onChoose(t.id)}
        >
          <span className="theme-chooser__thumb" style={{ aspectRatio: `${size.width} / ${size.height}` }}>
            {previews[t.id] ? <SlideSvg svg={previews[t.id]} className="theme-chooser__svg" /> : null}
          </span>
          <span className="theme-chooser__name">{t.name}</span>
        </button>
      ))}
    </div>
  );
}


/** Размеры — как в инспекторе «Документ»; миниатюры рисуются в выбранном. */
export const SIZES = {
  wide: { label: "Широкие (16:9)", size: { width: 1920, height: 1080 } },
  standard: { label: "Стандартные (4:3)", size: { width: 1024, height: 768 } },
} as const;

function AllIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <rect x="1.5" y="2.5" width="5.5" height="4.5" rx="1" />
      <rect x="1.5" y="9" width="5.5" height="4.5" rx="1" />
      <rect x="9" y="2.5" width="5.5" height="11" rx="1" />
    </svg>
  );
}

function RecentIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <circle cx="8" cy="8" r="6.5" />
      <path d="M8 4.2V8H5.6" />
    </svg>
  );
}

function MyThemesIcon() {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      <path d="M8 14S1.5 10.3 1.5 5.9A3.3 3.3 0 0 1 8 4.4a3.3 3.3 0 0 1 6.5 1.5C14.5 10.3 8 14 8 14Z" />
    </svg>
  );
}

/** Значки разделов каталога: свои тонкие рисунки в духе значков боковой панели macOS. */
const CATEGORY_ICONS: Record<string, ReactNode> = {
  Обычные: <path d="M3 2.5h10a1.5 1.5 0 0 1 1.5 1.5v8a1.5 1.5 0 0 1-1.5 1.5H3A1.5 1.5 0 0 1 1.5 12V4A1.5 1.5 0 0 1 3 2.5zM5 7h6M5 9.2h6" />,
  Динамические: <path d="M7 1.5c.4 2.6 1.9 4.1 4.5 4.5-2.6.4-4.1 1.9-4.5 4.5-.4-2.6-1.9-4.1-4.5-4.5 2.6-.4 4.1-1.9 4.5-4.5zM12.5 9.5c.2 1.3.9 2 2.2 2.2-1.3.2-2 .9-2.2 2.2-.2-1.3-.9-2-2.2-2.2 1.3-.2 2-.9 2.2-2.2zM3.5 11c.1.8.6 1.3 1.4 1.4-.8.1-1.3.6-1.4 1.4-.1-.8-.6-1.3-1.4-1.4.8-.1 1.3-.6 1.4-1.4z" />,
  Минимализм: <path d="M3 3.5h10A1.5 1.5 0 0 1 14.5 5v6a1.5 1.5 0 0 1-1.5 1.5H3A1.5 1.5 0 0 1 1.5 11V5A1.5 1.5 0 0 1 3 3.5zM5.2 8h.1M8 8h.1M10.8 8h.1" />,
  Яркие: <path d="M1.5 6.2h2.8L10 3v10L4.3 9.8H1.5zM4.3 6.2v3.6M5 9.8l.8 3.2h1.6l-.6-2.6M12 5.6l2-1.1M12.4 8h2.1M12 10.4l2 1.1" />,
  "Редакционная статья": <path d="M2.5 3h11A1 1 0 0 1 14.5 4v8a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1V4a1 1 0 0 1 1-1zM1.5 11l3.8-3.6 3 2.8 2-1.8 4.2 3.6M11 6.5a.1.1 0 1 0 .01 0" />,
  Портфолио: <path d="M2.5 4.5h11a1 1 0 0 1 1 1v7a1 1 0 0 1-1 1h-11a1 1 0 0 1-1-1v-7a1 1 0 0 1 1-1zM5.5 4.5V2.5M10.5 4.5V2.5M5.5 2.5h5" />,
  Ремесло: <path d="M6 5.5 14.5 13M6 10.5 14.5 3M4 2a2 2 0 1 1 0 4 2 2 0 0 1 0-4zM4 10a2 2 0 1 1 0 4 2 2 0 0 1 0-4z" />,
  Текстурные: <path d="M1.5 5V2.5H4M12 2.5h2.5V5M14.5 11v2.5H12M4 13.5H1.5V11M3.5 4.5h9v7h-9z" />,
};

function CategoryIcon({ name }: { name: string }) {
  return (
    <svg viewBox="0 0 16 16" aria-hidden="true">
      {CATEGORY_ICONS[name] ?? <rect x="2.5" y="2.5" width="11" height="11" rx="2" />}
    </svg>
  );
}

/** Ряд раздела во «Всех темах», как у Keynote: плитки в одну строку до края листа, прокрутка вбок жестом, без стрелок. */
function ThemeRow({ children }: { children: ReactNode }) {
  return (
    <div className="new-theme__row">
      <div className="new-theme__row-scroll">{children}</div>
    </div>
  );
}

const sameShown = (a: Shown, b: Shown) => (typeof a === "string" || typeof b === "string" ? a === b : a.category === b.category);

type Props = {
  /** `window` — отдельное окно с крупным заголовком раздела; `sheet` — лист над документом. */
  variant: "window" | "sheet";
  className: string;
  wide: boolean;
  onWide: (wide: boolean) => void;
  /** Память загружена — окно новой презентации берёт из неё размер. */
  onMemory?: (memory: ThemeMemory) => void;
  /** Под разделами боковой панели (язык новой презентации). */
  sidebarFooter?: ReactNode;
  /** Слева в нижней полосе («Сохранить изменения стиля»). */
  barStart?: ReactNode;
  submitLabel: string;
  onCancel: () => void;
  onChoose: (theme: string) => void;
};

export function ThemeBrowser({ variant, className, wide, onWide, onMemory, sidebarFooter, barStart, submitLabel, onCancel, onChoose }: Props) {
  const [catalog, setCatalog] = useState<{ title: string; list: ThemeTile[] }[]>([]);
  const [recent, setRecent] = useState<ThemeTile[]>([]);
  const [mine, setMine] = useState<UserTheme[]>([]);
  const [shown, setShown] = useState<Shown>("all");
  const [picked, setPicked] = useState<Picked | null>(null);
  const memoryRef = useRef(onMemory);
  memoryRef.current = onMemory;
  useEffect(() => {
    void Promise.all([editorApi.themes(), editorApi.themeCatalog(), editorApi.userThemes().catch(() => []), invoke<ThemeMemory>("window_new_theme_memory")]).then(([list, sections, own, memory]) => {
      const byId = new Map<string, ThemeTile>(list.map((t: Theme) => [t.id, t]));
      const filled = (sections ?? [])
        .map(([title, ids]) => ({ title, list: ids.map((id) => byId.get(id)).filter((t): t is ThemeTile => !!t) }))
        .filter((c) => c.list.length);
      const all: ThemeTile[] = [...list, ...own];
      const used = (memory?.recent ?? []).map((id) => all.find((t) => t.id === id)).filter((t): t is ThemeTile => !!t);
      setCatalog(filled);
      setMine(own);
      setRecent(used);
      if (memory) memoryRef.current?.(memory);
      setPicked((p) => p ?? (used[0] ? { group: RECENT, id: used[0].id } : filled[0] ? { group: filled[0].title, id: filled[0].list[0].id } : null));
    });
  }, []);
  // Свою тему могли удалить в Finder: окно снова в фокусе — список перечитывается.
  useEffect(() => {
    const reload = () => void editorApi.userThemes().then(setMine, () => {});
    window.addEventListener("focus", reload);
    return () => window.removeEventListener("focus", reload);
  }, []);
  const size = SIZES[wide ? "wide" : "standard"].size;
  const mySection = mine.length ? [{ title: MY_THEMES, list: mine as ThemeTile[] }] : [];
  const recentSection = recent.length ? [{ title: RECENT, list: recent }] : [];
  const category = typeof shown === "string" ? null : catalog.find((c) => c.title === shown.category) ?? null;
  // Раздел, «Недавние» и «Мои темы» — сеткой; «Все темы» — ряды разделов с подзаголовками.
  const single = category ?? (shown === "mine" ? { title: MY_THEMES, list: mine as ThemeTile[] } : shown === "recent" ? { title: RECENT, list: recent } : null);
  const sections = shown === "all" ? [...recentSection, ...catalog, ...mySection] : [];
  const nav: [Shown, string, ReactNode][] = [
    ["all", "Все темы", <AllIcon key="i" />],
    ["recent", RECENT, <RecentIcon key="i" />],
    ...catalog.map((c): [Shown, string, ReactNode] => [{ category: c.title }, c.title, <CategoryIcon key="i" name={c.title} />]),
    ["mine", MY_THEMES, <MyThemesIcon key="i" />],
  ];
  // Как у Keynote: открытый раздел, «Недавние» и «Мои темы» сразу выбирают свою первую тему.
  const show = (key: Shown) => {
    setShown(key);
    const view =
      key === "recent" ? { title: RECENT, list: recent } : key === "mine" ? mySection[0] : typeof key === "string" ? null : catalog.find((c) => c.title === key.category);
    const first = view?.list[0];
    if (view && first) setPicked({ group: view.title, id: first.id });
  };
  const grid = (title: string, list: ThemeTile[]) => (
    <ThemeGrid themes={list} size={size} picked={picked?.group === title ? picked.id : ""} onPick={(id) => setPicked({ group: title, id })} onChoose={onChoose} />
  );
  const drag = variant === "window" ? { "data-tauri-drag-region": true } : {};
  const sizePicker = (
    // Видна подпись выбранного размера со значком вверх-вниз; сам список — прозрачный поверх неё,
    // иначе он шире подписи на длину самого длинного пункта.
    <span className="new-theme__size">
      {SIZES[wide ? "wide" : "standard"].label}
      <select aria-label="Размер слайда" value={wide ? "wide" : "standard"} onChange={(e) => onWide(e.target.value === "wide")}>
        {Object.entries(SIZES).map(([key, s]) => (
          <option key={key} value={key}>
            {s.label}
          </option>
        ))}
      </select>
    </span>
  );
  const singleView = single ? (
    single.list.length || shown === "mine" ? <div className="new-theme__single">{grid(single.title, single.list)}</div> : <p className="new-theme__empty">Недавних тем пока нет</p>
  ) : null;
  return (
    <form
      className={className}
      onSubmit={(e) => {
        e.preventDefault();
        if (picked) onChoose(picked.id);
      }}
    >
      <div className="new-theme__body">
        <nav className="new-theme__sidebar" aria-label="Темы" {...drag}>
          <div className="new-theme__nav-list">
            {nav.map(([key, label, icon]) => (
              <button type="button" key={label} className={`new-theme__nav${sameShown(shown, key) ? " new-theme__nav--current" : ""}`} aria-current={sameShown(shown, key)} onClick={() => show(key)}>
                {icon}
                {label}
              </button>
            ))}
          </div>
          {sidebarFooter}
        </nav>
        <div className="new-theme__main">
          {variant === "sheet" ? (
            // Лист, как у Keynote: полоса с «Выбрать тему» по центру и размером справа над прокруткой.
            <header className="new-theme__header new-theme__header--sheet">
              <h1>Выбрать тему</h1>
              {sizePicker}
            </header>
          ) : null}
          <div className="new-theme__content">
            {variant === "window" ? (
              <header className="new-theme__header" {...drag}>
                <h1>{single ? single.title : "Выбрать тему"}</h1>
                {sizePicker}
              </header>
            ) : null}
            {single && variant === "sheet" ? (
              <section className="new-theme__section">
                <h2>{single.title}</h2>
                {singleView}
              </section>
            ) : (
              singleView ??
              sections.map(({ title, list }) => (
                <section key={title} className={title === RECENT ? "new-theme__section new-theme__section--recent" : "new-theme__section"}>
                  <h2>{title}</h2>
                  <ThemeRow>{grid(title, list)}</ThemeRow>
                </section>
              ))
            )}
          </div>
          <div className="new-theme__bar layout-dialog__buttons">
            {barStart}
            <button type="button" onClick={onCancel}>
              Отменить
            </button>
            <button type="submit" className="layout-dialog__primary" disabled={!picked} autoFocus>
              {submitLabel}
            </button>
          </div>
        </div>
      </div>
    </form>
  );
}
