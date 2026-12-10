// Кнопка стиля списка справа от «Пункты и списки» и всплывающее окно «Стили списков», как у Keynote:
// «+» сверху, у стиля образец маркера и имя, у выбранного галочка, при своих правках — «*»
// и синяя «Обновить», «>» открывает меню стиля.
import { useRef, useState, type CSSProperties, type ReactNode } from "react";

import type { Bullet } from "../../../../bindings/Bullet";
import type { Theme } from "../../../../bindings/Theme";
import {
  chooseListStyle,
  clearListStyleOverride,
  deleteListStyleReplacing,
  newListStyleFromSelection,
  redefineListStyleFromSelection,
  renameListStyleTo,
} from "../../../listStyleActions";
import { styleShortcutMenuFor } from "../../../styleShortcutActions";
import { bulletPictureUrl } from "../../../logic/bulletPictures";
import { numberLabel } from "../../../logic/listNumbering";
import { listStylesOf, type ListStyleShown } from "../../../logic/listStyles";
import { useDocument } from "../../../../core/store";
import { FIXED_LIST_STYLE, freeListStyleName, listStyleInUse } from "../../../logic/listStyleEdits";
import { InspIcon } from "../../Icons";
import { Popover, popupMenu } from "../../Popover";
import { popoverArea } from "../../popoverWindow";
import { ListStyleDeleteSheet } from "./ListStyleDeleteSheet";

function markerSample(b: Bullet | undefined, doc: string | null): ReactNode {
  if (!b || b.type === "none") return "";
  if (b.type === "image") return <img src={bulletPictureUrl(b.picture, doc)} alt="" />;
  return b.type === "char" ? b.char : numberLabel(b.format, 1);
}

const POPOVER_WIDTH = 246;
const WINDOW_MARGIN = 8;

/** Левый край окна по центру над `target`, у края экрана (вне программы — окна) — внутрь. */
function fittedLeft(target: number, width: number): number {
  const area = popoverArea();
  return Math.max(area.left + WINDOW_MARGIN, Math.min(target - width / 2, area.right - WINDOW_MARGIN - width));
}

/** Окно по центру под кнопкой, как у Keynote; у края окна программы сдвигается внутрь, стрелка остаётся над кнопкой.
 *  `arrowAt` — над чем стрелка (у «Стилей абзацев» — над кнопкой имени). */
export function insideWindow(button: HTMLElement | null, width = POPOVER_WIDTH, arrowAt?: HTMLElement | null): CSSProperties | undefined {
  if (!button) return undefined;
  const r = button.getBoundingClientRect();
  const base = r.left + r.width / 2 - width / 2;
  const a = arrowAt?.getBoundingClientRect();
  const target = a ? a.left + a.width / 2 : r.left + r.width / 2;
  const fitted = fittedLeft(target, width);
  const shift = fitted - base;
  const arrow = target - fitted;
  if (shift === 0 && arrow === width / 2) return undefined;
  return { transform: `translateX(calc(-50% + ${shift}px))`, ["--arrow-x" as string]: `${arrow}px` };
}

/** Как `insideWindow`, но окно поверх всего окна программы: край панели его не обрезает,
 *  как у Keynote, где окно стилей заходит на холст. `top` — отступ вниз от верха `anchor`;
 *  `minTop` — выше этого окно не поднимается, даже если кнопка ушла под закреплённую шапку. */
export function overWindow(anchor: HTMLElement | null, width: number, top: number, arrowAt?: HTMLElement | null, minTop = -Infinity): CSSProperties | undefined {
  if (!anchor) return undefined;
  const r = anchor.getBoundingClientRect();
  const a = arrowAt?.getBoundingClientRect();
  const target = a ? a.left + a.width / 2 : r.left + r.width / 2;
  const left = fittedLeft(target, width);
  return { position: "fixed", left, top: Math.max(r.top + top, minTop), transform: "none", ["--arrow-x" as string]: `${target - left}px` };
}

type Mode = { kind: "list" } | { kind: "rename"; name: string; draft: string };

export function ListStylePicker({ theme, shown }: { theme: Theme; shown: ListStyleShown | "mixed" | null }) {
  const [open, setOpen] = useState(false);
  const [mode, setMode] = useState<Mode>({ kind: "list" });
  const [deleting, setDeleting] = useState<string | null>(null);
  const anchor = useRef<HTMLSpanElement>(null);
  const styles = listStylesOf(theme);
  const doc = useDocument((st) => st.doc);
  const current = shown === "mixed" ? null : shown;
  const close = () => {
    setOpen(false);
    setMode({ kind: "list" });
  };
  const face = shown === "mixed" ? "Несколько" : current ? current.name + (current.modified ? "*" : "") : "";

  // Системное меню «>» уводит фокус окна, и всплывающее окно закрывается: его пункты открывают окно снова.
  const reopen = (m: Mode) => {
    setMode(m);
    setOpen(true);
  };

  const commitRename = () => {
    if (mode.kind !== "rename") return;
    if (mode.draft.trim() === mode.name) return setMode({ kind: "list" });
    try {
      renameListStyleTo(mode.name, mode.draft);
      setMode({ kind: "list" });
    } catch {
      // Пустое или занятое имя: поле остаётся открытым, как у Keynote.
    }
  };

  // Стилем никто не пользуется — удаляется сразу; иначе лист с выбором замены поверх окна, как у Keynote.
  const askDelete = (name: string) => {
    const s = useDocument.getState();
    if (listStyleInUse(s.documentPresentation ?? s.presentation, name)) return setDeleting(name);
    const fallback = styles.find((x) => x.name !== name);
    if (fallback) deleteListStyleReplacing(name, fallback.name);
  };

  const openMenu = (name: string, at: HTMLElement) => {
    const r = at.getBoundingClientRect();
    const isCurrent = current?.name === name;
    const others = styles.filter((s) => s.name !== name);
    const fixed = name === FIXED_LIST_STYLE;
    // Как у Keynote (замер): «Заново определить» серый только у текущего без «*», «Очистить замену» есть
    // только у текущего с «*», «Нет» не переименовать и не удалить.
    void popupMenu(
      [
        { label: "Заново определить из выбранного", disabled: !current || (isCurrent && !current.modified), onSelect: () => redefineListStyleFromSelection(name) },
        { label: "Очистить замену", disabled: !isCurrent || !current?.modified, onSelect: clearListStyleOverride },
        "separator",
        { label: "Переименовать стиль", disabled: fixed, onSelect: () => reopen({ kind: "rename", name, draft: name }) },
        { label: "Удалить стиль…", disabled: fixed || others.length === 0, onSelect: () => askDelete(name) },
        ...styleShortcutMenuFor(theme, "list", name),
      ],
      r.right,
      r.top,
      at,
    );
  };

  return (
    <span className="list-style-anchor" ref={anchor}>
      <button
        className="popup popup--plain list-style-face"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-label={`Стиль списка: ${face}`}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => (open ? close() : setOpen(true))}
      >
        <span className="list-style-face__name">{face}</span>
        {/* Как у Keynote: галочка мелкая (7×4 pt) и цвета текста, а не серая, как у карточек. */}
        <span className="list-style-face__chevron">
          <svg width={9} height={6} viewBox="0 0 9 6" fill="none" stroke="currentColor" strokeWidth={1.2} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
            <path d="M1 1.5l3.5 2.75 3.5-2.75" />
          </svg>
        </span>
      </button>
      {open ? (
        <Popover onClose={close} className="list-styles" style={insideWindow(anchor.current)}>
          <div className="list-styles__head">
            <span className="popover__title">Стили списков</span>
            <button
              className="list-styles__add"
              aria-label="Новый стиль списка"
              onMouseDown={(e) => e.preventDefault()}
              onClick={() => {
                const base = current?.name ?? styles[0]?.name ?? "Стиль списка";
                const name = freeListStyleName(theme, base);
                newListStyleFromSelection(base);
                setMode({ kind: "rename", name, draft: name });
              }}
            >
              +
            </button>
          </div>
          {styles.map((s) => {
              const isCurrent = current?.name === s.name;
              const renaming = mode.kind === "rename" && mode.name === s.name;
              return (
                <div key={s.name} className={`list-styles__row ${isCurrent ? "list-styles__row--current" : ""}`}>
                  <span className={`list-styles__check ${isCurrent && current?.modified ? "list-styles__check--dim" : ""}`}>{isCurrent ? "✓" : ""}</span>
                  <span className="list-styles__marker" aria-hidden>
                    {markerSample(s.style.bullet, doc)}
                  </span>
                  {renaming ? (
                    <input
                      className="list-styles__rename"
                      aria-label="Имя стиля"
                      autoFocus
                      value={mode.draft}
                      onChange={(e) => setMode({ ...mode, draft: e.target.value })}
                      onBlur={commitRename}
                      onKeyDown={(e) => {
                        if (e.key === "Enter") commitRename();
                      }}
                    />
                  ) : (
                    <button
                      className="list-styles__name"
                      onMouseDown={(e) => e.preventDefault()}
                      onClick={() => {
                        chooseListStyle(s.name);
                        close();
                      }}
                    >
                      {s.name}
                    </button>
                  )}
                  {isCurrent && current?.modified && !renaming ? (
                    <button className="list-styles__update" onMouseDown={(e) => e.preventDefault()} onClick={() => redefineListStyleFromSelection(s.name)}>
                      Обновить
                    </button>
                  ) : null}
                  <button
                    className="list-styles__more"
                    aria-label={`Меню стиля ${s.name}`}
                    onMouseDown={(e) => e.preventDefault()}
                    onClick={(e) => openMenu(s.name, e.currentTarget)}
                  >
                    {InspIcon.chevronRight()}
                  </button>
                </div>
              );
            })}
        </Popover>
      ) : null}
      {deleting ? (
        <ListStyleDeleteSheet
          others={styles.filter((s) => s.name !== deleting).map((s) => s.name)}
          onClose={() => setDeleting(null)}
          onDelete={(replaceWith) => {
            deleteListStyleReplacing(deleting, replaceWith);
            setDeleting(null);
          }}
        />
      ) : null}
    </span>
  );
}
