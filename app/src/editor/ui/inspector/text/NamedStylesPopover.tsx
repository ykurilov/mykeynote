// Всплывающее окно «Стили абзацев» / «Стили символов», как у Keynote: шапка с «+» («Новый стиль»),
// строки — имя своим начертанием (длинное сокращается в середине), галочка у текущего (бледная при своих
// правках, «Обновить» в строке у Keynote нет), «>» с меню стиля. Лист удаления — как у «Стилей списков».
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties } from "react";

import { truncateMiddle } from "../../../logic/styleCard";
import { disabledStyleShortcutMenu } from "../../../logic/styleShortcuts";
import { InspIcon } from "../../Icons";
import { textEditing } from "../../textEditing";
import { Popover, popupMenu, type MenuEntry } from "../../Popover";
import { ListStyleDeleteSheet } from "./ListStyleDeleteSheet";

/** `height` — своя высота строки (у стилей абзацев растёт с кеглем, как у Keynote). */
export type StyleRow = { name: string; look: CSSProperties; dim?: boolean; height?: number };
export type StyleShown = { name: string; modified: boolean } | null;

export interface NamedStylesPopoverProps {
  title: string;
  rows: StyleRow[];
  /** Строка «Нет» без стиля (у стилей символов): её не переименовать и не удалить. */
  noneRow?: StyleRow;
  current: StyleShown;
  canAdd: boolean;
  /** Первый пункт меню, если есть чем заново определять (есть выбранный текст). */
  hasSelection: boolean;
  className?: string;
  /** Место окна по кнопке; пересчитывается, пока окно открыто, при прокрутке и смене размера окна —
   *  окно держится у своей кнопки, как у Keynote. */
  place?: () => CSSProperties | undefined;
  /** Окно открыто. Компонент живёт и закрытым: системное меню «>» уводит фокус, окно закрывается,
   *  а «Переименовать стиль» открывает его снова с полем имени. */
  open: boolean;
  setOpen: (open: boolean) => void;
  onChoose: (name: string | null) => void;
  /** «+»: создаёт стиль из выбранного и возвращает его имя (сразу открывается поле имени). */
  onAdd: () => string | undefined;
  onRedefine: (name: string) => void;
  onClear: () => void;
  onRename: (from: string, to: string) => void;
  /** Пользуется ли стилем документ: тогда удаление спрашивает замену. */
  inUse: (name: string) => boolean;
  onDelete: (name: string, replaceWith: string | null) => void;
  /** Можно ли удалить без замены стиль, которым пользуется документ (у символов — «Нет»). */
  noneReplacement?: string;
  /** Как у стилей символов Keynote: «Заново определить из выбранного» только когда у выделенного текста есть свой стиль. */
  redefineNeedsStyle?: boolean;
  /** Конец меню «>»: «Сочетание клавиш» стиля. */
  shortcutMenu?: (name: string) => MenuEntry[];
}

type Mode = { kind: "list" } | { kind: "rename"; name: string; draft: string };

/** Замер Keynote по сокращённым именам («Заголо…мелкий», «Подзаго…(вариант)», «Инфо…ение»): места под имя на 13 px
 *  меньше строки, а начало режется так, будто «…» шириной 18 px при любом размере имени. */
const ROW_NAME_RESERVE = 13;
const ROW_HEAD_ELLIPSIS = 18;

/** Имя, сокращённое в середине до ширины строки, как у Keynote («Заголо…мелкий»). */
function FittedName({ text, look }: { text: string; look: CSSProperties }) {
  const box = useRef<HTMLSpanElement>(null);
  const [shown, setShown] = useState(text);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const ctx = document.createElement("canvas").getContext("2d");
    if (!ctx) return setShown(text);
    ctx.font = getComputedStyle(el).font;
    setShown(truncateMiddle(text, el.clientWidth - ROW_NAME_RESERVE, (t) => ctx.measureText(t).width, ROW_HEAD_ELLIPSIS));
  }, [text, look.fontSize, look.fontFamily, look.fontWeight]);
  return (
    <span className="named-styles__label" ref={box} style={look}>
      {shown}
    </span>
  );
}

/** Пока окно открыто, перерисовывать его при прокрутке (любой) и смене размера окна: место считается заново. */
function useFollowAnchor(open: boolean) {
  const [, setTick] = useState(0);
  useEffect(() => {
    if (!open) return;
    const again = () => setTick((n) => n + 1);
    window.addEventListener("scroll", again, true);
    window.addEventListener("resize", again);
    return () => {
      window.removeEventListener("scroll", again, true);
      window.removeEventListener("resize", again);
    };
  }, [open]);
}

export function NamedStylesPopover(p: NamedStylesPopoverProps) {
  const [mode, setMode] = useState<Mode>({ kind: "list" });
  const [deleting, setDeleting] = useState<string | null>(null);
  const names = p.rows.map((r) => r.name);
  useFollowAnchor(p.open);
  const close = () => {
    p.setOpen(false);
    setMode({ kind: "list" });
    // Поле имени забирало фокус у правки текста: вернуть его, иначе следующий Esc снимет выбор, а правка останется.
    queueMicrotask(() => textEditing.refocus());
  };
  const reopen = (m: Mode) => {
    setMode(m);
    p.setOpen(true);
  };

  const commitRename = () => {
    if (mode.kind !== "rename") return;
    if (mode.draft.trim() === mode.name) return setMode({ kind: "list" });
    try {
      p.onRename(mode.name, mode.draft);
      setMode({ kind: "list" });
    } catch {
      // Пустое или занятое имя: поле остаётся открытым, как у Keynote.
    }
  };

  const askDelete = (name: string) => {
    // Как у Keynote: лист с заменой встаёт вместо окна стилей.
    if (p.inUse(name)) return close(), setDeleting(name);
    p.onDelete(name, null);
  };

  const openMenu = (name: string | null, at: HTMLElement) => {
    const r = at.getBoundingClientRect();
    const isCurrent = (p.current?.name ?? null) === name || (name === null && p.current?.name === "");
    const fixed = name === null;
    const others = names.filter((n) => n !== name);
    // Как у Keynote: «Заново определить» серый у текущего без «*» и без выбранного текста, «Очистить замену» —
    // только у текущего с «*»; «Нет» не переименовать и не удалить.
    const items: MenuEntry[] = [
      { label: "Заново определить из выбранного", disabled: fixed || !p.hasSelection || (p.redefineNeedsStyle && !p.current?.name) || (isCurrent && !p.current?.modified), onSelect: () => name && p.onRedefine(name) },
      { label: "Очистить замену", disabled: !isCurrent || !p.current?.modified, onSelect: p.onClear },
      "separator",
      { label: "Переименовать стиль", disabled: fixed, onSelect: () => name && reopen({ kind: "rename", name, draft: name }) },
      { label: "Удалить стиль…", disabled: fixed || (others.length === 0 && !p.noneReplacement), onSelect: () => name && askDelete(name) },
      ...(p.shortcutMenu ? (name === null ? disabledStyleShortcutMenu() : p.shortcutMenu(name)) : []),
    ];
    void popupMenu(items, r.right, r.top, at);
  };

  const row = (r: StyleRow, name: string | null) => {
    const isCurrent = p.current != null && (p.current.name === (name ?? ""));
    const renaming = mode.kind === "rename" && mode.name === name;
    return (
      <div key={name ?? ""} className={`named-styles__row ${isCurrent ? "named-styles__row--current" : ""}`} style={r.height ? { minHeight: r.height } : undefined}>
        <span className={`named-styles__check ${isCurrent && p.current?.modified ? "named-styles__check--dim" : ""}`}>{isCurrent && !renaming ? "✓" : ""}</span>
        {renaming ? (
          <input
            className="named-styles__rename"
            style={{ fontFamily: r.look.fontFamily, fontSize: r.look.fontSize, fontWeight: r.look.fontWeight, fontStyle: r.look.fontStyle }}
            aria-label="Имя стиля"
            autoFocus
            onFocus={(e) => e.currentTarget.select()}
            value={mode.draft}
            onChange={(e) => setMode({ ...mode, draft: e.target.value })}
            onBlur={commitRename}
            onKeyDown={(e) => {
              e.stopPropagation();
              if (e.key === "Enter") commitRename();
              if (e.key === "Escape") setMode({ kind: "list" });
            }}
          />
        ) : (
          <button
            className={`named-styles__name ${r.dim ? "named-styles__name--dim" : ""}`}
            aria-label={name ?? "Нет"}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => {
              p.onChoose(name);
              close();
            }}
          >
            <FittedName text={r.name} look={r.look} />
          </button>
        )}
        <button className="named-styles__more" aria-label={`Меню стиля ${name ?? "Нет"}`} onMouseDown={(e) => e.preventDefault()} onClick={(e) => openMenu(name, e.currentTarget)}>
          {InspIcon.chevronRight()}
        </button>
      </div>
    );
  };

  return (
    <>
      {p.open ? (
      <Popover onClose={close} className={`named-styles ${p.className ?? ""}`} style={p.open ? p.place?.() : undefined}>
        <div className="named-styles__head">
          <span className="popover__title">{p.title}</span>
          <button
            className="named-styles__add"
            aria-label="Новый стиль"
            disabled={!p.canAdd}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => {
              const name = p.onAdd();
              if (name) setMode({ kind: "rename", name, draft: name });
            }}
          >
            +
          </button>
        </div>
        <div className="named-styles__rows">
          {p.noneRow ? row(p.noneRow, null) : null}
          {p.rows.map((r) => row(r, r.name))}
        </div>
      </Popover>
      ) : null}
      {deleting ? (
        <ListStyleDeleteSheet
          others={[...(p.noneReplacement ? [p.noneReplacement] : []), ...names.filter((n) => n !== deleting)]}
          onClose={() => setDeleting(null)}
          onDelete={(replaceWith) => {
            p.onDelete(deleting, replaceWith === p.noneReplacement ? null : replaceWith);
            setDeleting(null);
          }}
        />
      ) : null}
    </>
  );
}
