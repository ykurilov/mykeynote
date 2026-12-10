// Окно кнопки «Фигура», как у Keynote: сверху поиск и перо, слева разделы, справа фигуры раздела или найденные.
import { type MouseEvent, useEffect, useState } from "react";
import type { UserShape } from "../../bindings/UserShape";
import { docColorCss } from "../logic/docColor";
import { shapeSvgPath } from "../logic/shapePath";
import { type LibraryShape, SHAPE_CATEGORIES, searchShapes, shapesIn } from "../logic/shapeLibrary";
import { popupMenu } from "./Popover";
import { ShapePreview } from "./ShapePreview";

const PREVIEW = 40;
const COLOR = "#3c3c3c";

/** Образец фигуры: у «Основных» с готовым рисунком — он, у остальных — контур фигуры в пропорциях рисунка. */
function LibraryPreview({ shape }: { shape: LibraryShape }) {
  if (shape.kind && ShapePreview.kinds.has(shape.kind)) return <ShapePreview kind={shape.kind} color={COLOR} />;
  const [aw, ah] = shape.aspect ?? [1, 1];
  // Поле 3 пт, как у рисунков ShapePreview; окно увеличивает оба до 40 пт.
  const k = (PREVIEW - 6) / Math.max(aw, ah);
  const [w, h] = [aw * k, ah * k];
  return (
    <svg width={PREVIEW} height={PREVIEW} viewBox={`0 0 ${PREVIEW} ${PREVIEW}`} aria-hidden>
      <path transform={`translate(${(PREVIEW - w) / 2} ${(PREVIEW - h) / 2})`} d={shapeSvgPath(shape.geometry, w, h)} fill={COLOR} />
    </svg>
  );
}

/** Образец своей фигуры: её контур в её пропорциях и цвете заливки. */
function MinePreview({ shape }: { shape: UserShape }) {
  const { content, frame } = shape.object;
  if (content.type !== "shape") return null;
  const k = (PREVIEW - 6) / Math.max(frame.width, frame.height, 1);
  const [w, h] = [frame.width * k, frame.height * k];
  const color = content.fill.type === "solid" ? docColorCss(content.fill.color) : COLOR;
  return (
    <svg width={PREVIEW} height={PREVIEW} viewBox={`0 0 ${PREVIEW} ${PREVIEW}`} aria-hidden>
      <path transform={`translate(${(PREVIEW - w) / 2} ${(PREVIEW - h) / 2})`} d={shapeSvgPath(content.geometry, w, h)} fill={color} />
    </svg>
  );
}

/** «Мои фигуры» — личная библиотека программы: список, вставка, имя, удаление. */
export type MyShapesApi = {
  list: () => Promise<UserShape[]>;
  insert: (id: string) => void;
  rename: (id: string, name: string) => Promise<unknown>;
  remove: (id: string) => Promise<unknown>;
};

const MINE = "mine";
const MINE_NAME = "Мои фигуры";
type Shown = { library: LibraryShape } | { mine: UserShape };

export function ShapePicker({ onPick, onPen, mine }: { onPick: (shape: LibraryShape) => void; onPen: () => void; mine?: MyShapesApi }) {
  const [category, setCategory] = useState("basic");
  const [query, setQuery] = useState("");
  const [myShapes, setMyShapes] = useState<UserShape[]>([]);
  const [renaming, setRenaming] = useState<string | null>(null);
  const reload = () => void mine?.list().then(setMyShapes, () => setMyShapes([]));
  // eslint-disable-next-line react-hooks/exhaustive-deps
  useEffect(reload, []);
  const searching = query.trim() !== "";
  const needle = query.trim().toLocaleLowerCase("ru");
  const shown: Shown[] = searching
    ? [...searchShapes(query).map((library) => ({ library })), ...myShapes.filter((m) => m.name.toLocaleLowerCase("ru").includes(needle)).map((m) => ({ mine: m }))]
    : category === MINE
      ? myShapes.map((m) => ({ mine: m }))
      : shapesIn(category).map((library) => ({ library }));
  // Пустой раздел Keynote не показывает; удалили последнюю — назад к «Основным».
  const categories = myShapes.length > 0 ? [...SHAPE_CATEGORIES, { id: MINE, name: MINE_NAME }] : SHAPE_CATEGORIES;
  if (category === MINE && myShapes.length === 0 && !searching && mine) {
    queueMicrotask(() => setCategory("basic"));
  }
  const mineMenu = (m: UserShape) => (e: MouseEvent<HTMLButtonElement>) => {
    e.preventDefault();
    void popupMenu(
      [
        { label: "Переименовать", onSelect: () => setRenaming(m.id) },
        { label: "Удалить", onSelect: () => void mine?.remove(m.id).then(reload) },
      ],
      e.clientX,
      e.clientY,
      e.currentTarget,
    );
  };
  return (
    <div className="shape-picker__body">
      <div className="shape-picker__top">
        <label className="shape-picker__find">
          <svg className="shape-picker__search-icon" viewBox="0 0 12 12" aria-hidden>
            <circle cx="5" cy="5" r="3.6" />
            <path d="M7.7 7.7 11 11" />
          </svg>
          <input
            className="shape-picker__search"
            type="search"
            placeholder="Поиск"
            aria-label="Поиск фигуры"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => e.key !== "Escape" && e.stopPropagation()}
          />
          {query !== "" ? (
            <button
              type="button"
              className="shape-picker__clear"
              aria-label="Очистить поиск"
              onMouseDown={(e) => e.preventDefault()}
              onClick={(e) => (setQuery(""), (e.currentTarget.previousElementSibling as HTMLInputElement | null)?.focus())}
            >
              <svg viewBox="0 0 14 14" aria-hidden>
                <circle cx="7" cy="7" r="7" />
                <path d="M4.6 4.6 9.4 9.4M9.4 4.6 4.6 9.4" />
              </svg>
            </button>
          ) : null}
        </label>
        {/* Перо, как в окне фигур Keynote: щелчок — острая точка, протяжка — гладкая. */}
        <button className="shape-picker__pen" title="Инструмент «Перо»" aria-label="Инструмент «Перо»" onClick={onPen}>
          {/* Свой рисунок по виду значка Keynote: перо остриём вниз влево, сверху сплошной колпачок. */}
          <svg width="20" height="20" viewBox="-2 -2 28 28" aria-hidden>
            <g transform="rotate(45 12 12)">
              <rect x="8.2" y="2.6" width="7.6" height="5.2" rx="0.8" fill={COLOR} />
              <path d="M7.6 8.6H16.4C17.4 11.8 16.2 16.2 12 21.4C7.8 16.2 6.6 11.8 7.6 8.6Z" fill="none" stroke={COLOR} strokeWidth="1.5" strokeLinejoin="round" />
              <path d="M12 20.4V15.2" stroke={COLOR} strokeWidth="1.4" strokeLinecap="round" />
              <circle cx="12" cy="12.8" r="1.15" fill={COLOR} />
            </g>
          </svg>
        </button>
      </div>
      <div className="shape-picker__main">
        <div className="shape-picker__categories" role="listbox" aria-label="Разделы фигур">
          {categories.map((c) => (
            <div
              key={c.id}
              role="option"
              aria-selected={!searching && c.id === category}
              className={`shape-picker__category${!searching && c.id === category ? " shape-picker__category--on" : ""}`}
              onClick={() => (setQuery(""), setCategory(c.id))}
            >
              {c.name}
            </div>
          ))}
        </div>
        <div className={`shape-picker__grid${searching ? " shape-picker__grid--found" : ""}`}>
          {/* Ключ по месту в списке: в разделах Keynote есть одинаковые имена («Муравей» дважды). */}
          {shown.map((s, i) =>
            "library" in s ? (
              <button key={`${searching ? "q" : category}/${i}`} className="shape-picker__item" title={s.library.name} aria-label={s.library.name} onClick={() => onPick(s.library)}>
                <LibraryPreview shape={s.library} />
                {"caption" in s.library ? <span className="shape-picker__caption">{s.library.caption as string}</span> : null}
              </button>
            ) : renaming === s.mine.id ? (
              <input
                key={`mine/${s.mine.id}`}
                className="shape-picker__rename"
                aria-label="Имя фигуры"
                autoFocus
                defaultValue={s.mine.name}
                onKeyDown={(e) => {
                  e.stopPropagation();
                  if (e.key === "Escape") setRenaming(null);
                  if (e.key === "Enter") e.currentTarget.blur();
                }}
                onBlur={(e) => {
                  const name = e.currentTarget.value.trim();
                  setRenaming(null);
                  if (name && name !== (s as { mine: UserShape }).mine.name) void mine?.rename((s as { mine: UserShape }).mine.id, name).then(reload);
                }}
              />
            ) : (
              <button key={`mine/${s.mine.id}`} className="shape-picker__item" title={s.mine.name} aria-label={s.mine.name} onClick={() => mine?.insert(s.mine.id)} onContextMenu={mineMenu(s.mine)}>
                <MinePreview shape={s.mine} />
                {searching ? <span className="shape-picker__caption">{MINE_NAME}</span> : null}
              </button>
            ),
          )}
        </div>
      </div>
    </div>
  );
}
