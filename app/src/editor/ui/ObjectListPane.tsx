// «Список объектов» слева от слайда, как у Keynote: объекты текущего слайда
// сверху вниз по слоям, щелчок выбирает, перетаскивание меняет порядок слоёв,
// двойной щелчок по имени — переименовать, внизу поле «Поиск».
import { useMemo, useRef, useState, type ReactNode } from "react";

import type { SlideObject } from "../../bindings/SlideObject";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { findObject } from "../logic/arrange";
import { listDropIndex, objectListRows, type ObjectListRow } from "../logic/objectList";
import { promptLayout } from "../logic/placeholderTemplates";
import { useObjectListShown } from "../objectListView";

/** Высота строки и отступ уровня — по снимку Keynote. */
const ROW_HEIGHT = 34;
const LEVEL_INDENT = 16;
const LIST_PAD = 10;

export function ObjectListPane() {
  const shown = useObjectListShown();
  const slide = useDocument((s) => s.presentation?.slides.find((x) => x.id === s.currentSlide));
  const theme = useDocument((s) => s.presentation?.theme);
  const layout = useMemo(() => {
    const own = theme?.layouts.find((l) => l.id === slide?.layout);
    return theme ? promptLayout(theme, own) : own;
  }, [theme, slide?.layout]);
  const selected = useEditor((s) => s.selectedObjects);
  const [expanded, setExpanded] = useState<ReadonlySet<string>>(new Set());
  const [query, setQuery] = useState("");
  const [renaming, setRenaming] = useState<string | null>(null);
  const [drop, setDrop] = useState<number | null>(null);
  const anchor = useRef<string | null>(null);
  const list = useRef<HTMLDivElement>(null);

  const objects = slide?.objects ?? [];
  const rows = useMemo(() => objectListRows(objects, expanded, query, layout), [objects, expanded, query, layout]);

  if (!shown) return null;

  const select = (row: ObjectListRow, e: React.MouseEvent) => {
    const ids = rows.map((r) => r.id);
    if (e.shiftKey && anchor.current && ids.includes(anchor.current)) {
      const [a, b] = [ids.indexOf(anchor.current), ids.indexOf(row.id)].sort((x, y) => x - y);
      useEditor.getState().selectObjects(ids.slice(a, b + 1));
      return;
    }
    anchor.current = row.id;
    if (e.metaKey) {
      useEditor.getState().selectObjects(selected.includes(row.id) ? selected.filter((id) => id !== row.id) : [...selected, row.id]);
      return;
    }
    useEditor.getState().selectObjects([row.id]);
  };

  const toggle = (id: string) => {
    const next = new Set(expanded);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    setExpanded(next);
  };

  const rename = (id: string, name: string) => {
    setRenaming(null);
    const o = slide && findObject(slide.objects, id);
    if (!slide || !o) return;
    const trimmed = name.trim();
    if ((o.name ?? "") === trimmed) return;
    const { name: _old, ...rest } = o;
    void useDocument.getState().execute({ type: "updateObjects", slide: slide.id, objects: [trimmed ? { ...rest, name: trimmed } : (rest as SlideObject)] });
  };

  // Перетаскивание: только объекты верхнего уровня, щель считается по строкам верхнего уровня.
  const topRows = rows.filter((r) => r.depth === 0).map((r) => r.id);
  const gapAt = (clientY: number): number => {
    const box = list.current?.getBoundingClientRect();
    if (!box) return 0;
    const at = Math.round((clientY - box.top - LIST_PAD + (list.current?.scrollTop ?? 0)) / ROW_HEIGHT);
    const rowsAbove = rows.slice(0, Math.max(0, at));
    return rowsAbove.filter((r) => r.depth === 0).length;
  };
  const startDrag = (row: ObjectListRow, e: React.PointerEvent) => {
    if (e.button !== 0 || row.depth !== 0 || renaming || !slide) return;
    const startY = e.clientY;
    const moving = new Set(selected.includes(row.id) ? selected.filter((id) => topRows.includes(id)) : [row.id]);
    let dragging = false;
    let gap: number | null = null;
    const move = (ev: PointerEvent) => {
      if (!dragging && Math.abs(ev.clientY - startY) < 4) return;
      dragging = true;
      gap = gapAt(ev.clientY);
      setDrop(gap);
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      setDrop(null);
      if (!dragging || gap === null) return;
      const toIndex = listDropIndex(topRows, moving, gap);
      const order = slide.objects.map((o) => o.id);
      const rest = order.filter((id) => !moving.has(id));
      const next = [...rest.slice(0, toIndex), ...order.filter((id) => moving.has(id)), ...rest.slice(toIndex)];
      if (next.join() !== order.join()) void useDocument.getState().execute({ type: "moveObjects", slide: slide.id, objects: [...moving], toIndex });
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };

  return (
    <div className="object-list" role="tree" aria-label="Список объектов">
      <div className="object-list__rows" ref={list} onMouseDown={(e) => e.target === e.currentTarget && useEditor.getState().selectObjects([])}>
        {rows.map((row, i) => {
          const topIndex = rows.slice(0, i).filter((r) => r.depth === 0).length;
          return (
            <div
              key={row.id}
              role="treeitem"
              aria-selected={selected.includes(row.id)}
              aria-expanded={row.group ? row.expanded : undefined}
              aria-label={row.name}
              className={`object-list__row ${row.prompt ? "object-list__row--prompt" : ""} ${selected.includes(row.id) ? "object-list__row--selected" : ""} ${drop !== null && row.depth === 0 && drop === topIndex ? "object-list__row--drop" : ""}`}
              style={{ paddingLeft: 8 + row.depth * LEVEL_INDENT }}
              onMouseDown={(e) => select(row, e)}
              onPointerDown={(e) => startDrag(row, e)}
              onDoubleClick={() => setRenaming(row.id)}
            >
              <span
                className={`object-list__disclosure ${row.expanded ? "object-list__disclosure--open" : ""}`}
                onMouseDown={(e) => {
                  if (!row.group) return;
                  e.stopPropagation();
                  toggle(row.id);
                }}
              >
                {row.group ? <Chevron /> : null}
              </span>
              <span className="object-list__icon">{KIND_ICON[row.kind]()}</span>
              {renaming === row.id ? (
                <input
                  className="object-list__rename"
                  defaultValue={row.name}
                  autoFocus
                  onFocus={(e) => e.currentTarget.select()}
                  onMouseDown={(e) => e.stopPropagation()}
                  onPointerDown={(e) => e.stopPropagation()}
                  onKeyDown={(e) => {
                    e.stopPropagation();
                    if (e.key === "Enter") rename(row.id, e.currentTarget.value);
                    if (e.key === "Escape") setRenaming(null);
                  }}
                  onBlur={(e) => rename(row.id, e.currentTarget.value)}
                />
              ) : (
                <span className="object-list__name">{row.name}</span>
              )}
              <span className="object-list__lock" aria-label={row.locked ? "Закреплен" : undefined}>
                <LockIcon locked={row.locked} />
              </span>
            </div>
          );
        })}
        {drop !== null && drop === topRows.length ? <div className="object-list__drop-end" /> : null}
      </div>
      <div className="object-list__filter">
        <svg className="object-list__filter-glass" width="12" height="12" viewBox="0 0 12 12" aria-hidden {...stroke}>
          <circle cx="5" cy="5" r="3.6" />
          <path d="m7.7 7.7 3 3" />
        </svg>
        <input type="search" placeholder="Поиск" aria-label="Фильтр объектов слайдов" value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.stopPropagation()} />
      </div>
    </div>
  );
}

const stroke = { fill: "none", stroke: "currentColor", strokeWidth: 1.2, strokeLinecap: "round", strokeLinejoin: "round" } as const;

function Chevron() {
  return (
    <svg width="8" height="8" viewBox="0 0 8 8" aria-hidden {...stroke}>
      <path d="M2.5 1 5.5 4 2.5 7" />
    </svg>
  );
}

/** Замок у каждой строки, как у Keynote: открытый — объект можно двигать, закрытый — «Закреплен». */
function LockIcon({ locked }: { locked: boolean }): ReactNode {
  return (
    <svg width="11" height="12" viewBox="0 0 11 12" aria-hidden {...stroke}>
      <rect x="1" y="5.5" width="7" height="5.5" rx="1" />
      <path d={locked ? "M2.5 5.5V3.7a2 2 0 0 1 4 0v1.8" : "M6.5 5.5V3.5a2 2 0 0 1 4 0v.8"} />
    </svg>
  );
}

const KIND_ICON: Record<ObjectListRow["kind"], () => ReactNode> = {
  text: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <rect x="1" y="2.5" width="14" height="11" rx="2" fill="none" stroke="currentColor" strokeWidth={1} />
      <text x="8" y="11.2" textAnchor="middle" fontSize="8.5" fill="currentColor" fontFamily="-apple-system, sans-serif">A</text>
    </svg>
  ),
  shape: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="2.5" y="5.5" width="7" height="7" rx="0.5" />
      <circle cx="10.5" cy="5.5" r="3.5" />
    </svg>
  ),
  line: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <path d="M3 13 13 3" />
    </svg>
  ),
  gallery: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="3.5" y="2.5" width="11" height="9" rx="1.5" />
      <path d="M1.5 4.5v8a1.5 1.5 0 0 0 1.5 1.5h9" />
      <path d="m4 10 3-3 2.5 2.5 1.5-1.5 3 3" />
    </svg>
  ),
  image: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="2" y="3" width="12" height="10" rx="1.5" />
      <path d="m2.5 11 3.5-3.5 3 3 2-2 2.5 2.5" />
      <circle cx="10.5" cy="6" r="1" />
    </svg>
  ),
  video: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="2" y="3" width="12" height="10" rx="1.5" />
      <path d="M6.5 6v4l3.5-2z" fill="currentColor" stroke="none" />
    </svg>
  ),
  webVideo: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="2" y="3" width="12" height="10" rx="1.5" />
      <path d="M6.5 6v4l3.5-2z" fill="currentColor" stroke="none" />
    </svg>
  ),
  liveVideo: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="1.5" y="4" width="9" height="8" rx="1.5" />
      <path d="M10.5 7 14 5v6l-3.5-2z" />
    </svg>
  ),
  audio: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <path d="M3 6.5h2.5L8.5 4v8L5.5 9.5H3z" />
      <path d="M10.5 6.2a2.6 2.6 0 0 1 0 3.6M12.3 4.6a5 5 0 0 1 0 6.8" />
    </svg>
  ),
  table: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="2" y="3" width="12" height="10" rx="1" />
      <path d="M2 6.5h12M2 9.8h12M6 3v10M10 3v10" />
    </svg>
  ),
  chart: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <path d="M2 13.5h12M3.5 13.5V8h2.5v5.5M7 13.5V4h2.5v9.5M10.5 13.5V9.5H13v4" />
    </svg>
  ),
  group: () => (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden {...stroke}>
      <rect x="2" y="2" width="8" height="8" rx="1" />
      <rect x="6" y="6" width="8" height="8" rx="1" />
    </svg>
  ),
};
