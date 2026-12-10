// Лента миниатюр слева: выбор (Shift — диапазон, Cmd — по одному),
// перетаскивание для перестановки и вложения в группы (вбок), контекстное меню.
import { Fragment, useEffect, useRef, useState } from "react";

import { SlideSvg } from "../../core/SlideSvg";
import { useDocument } from "../../core/store";
import { askDeleteLayout, addSlide, copySelection, cutSelection, deleteSlides, dropSlides, duplicateSlides, indentSlides, moveSlides, pasteText, setSlideCollapsed, setSlidesSkipped } from "../actions";
import { DRAG_LEVEL_STEP, dragLevel, dropLevels, groupHidden, hasGroup } from "../logic/slideGroups";
import { useEditor } from "../editorState";
import { clickSlide } from "../logic/selection";
import { insertionIndex, moveSlidesTarget, navigatorSlideNumbers } from "../logic/slideOrder";
import { ContextMenu, type MenuEntry } from "./Popover";
import { surfaceLayout } from "../logic/layouts";
import { hasTransitionBadge } from "../../show/navigation";

interface Drag {
  /** Выбранные видимые слайды, которые тянем, в порядке ленты. */
  ids: string[];
  /** Слайд под мышью при нажатии. */
  grabbed: string;
  startX: number;
  startY: number;
  /** Мышь внутри миниатюры при нажатии — так же держится миниатюра-призрак. */
  grabDx: number;
  grabDy: number;
  active: boolean;
  /** Место вставки в видимой ленте. */
  insertAt: number | null;
  /** Уровень вложения на месте вставки (в режиме макетов не используется). */
  level: number;
  /** Строки, что остаются в ленте, — середины в координатах прокрутки без перетаскиваемых строк. */
  rest: { id: string; mid: number }[];
  /** Высота пустого места под бросок — как у взятой строки. */
  slotH: number;
  pointerX: number;
  pointerY: number;
}

// Как Keynote: тянуть начинает любой сдвиг мыши от 3 px, вверх-вниз или вбок.
const DRAG_START = 3;
// Левый край миниатюры в строке: номер 21 + отступ 5; каждый уровень вложения сдвигает его на шаг
// (--indent в CSS, шаг 12 pt — замер Keynote 14.5, тот же, что у перетаскивания).
const THUMB_LEFT = 26;

/** Насколько раньше середины слайда в ленте взятый слайд встаёт после него (Keynote 14.5: от 5 до 10 pt). */
const DROP_LEAD = 8;

export function SlideNavigator() {
  const { presentation, currentSlide, svgs, selectSlide, layoutMode } = useDocument();
  const { selectedSlides, slideAnchor, focus } = useEditor();
  const listRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef(new Map<string, HTMLElement>());
  const [drag, setDrag] = useState<Drag | null>(null);
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  const slides = presentation?.slides ?? [];
  const slideNumbers = navigatorSlideNumbers(slides);
  // Слайды свёрнутых групп в ленте не видны (и не участвуют в выборе диапазона и перетаскивании).
  const folded = layoutMode ? new Set<string>() : groupHidden(slides);
  const order = slides.map((s) => s.id).filter((id) => !folded.has(id));
  // Выделенных слайдов уже нет (например, отменили вставку) — подсвечен текущий, как в Keynote.
  const present = new Set(slides.map((s) => s.id));
  const alive = selectedSlides.filter((id) => present.has(id));
  const selected = new Set(alive.length ? alive : currentSlide ? [currentSlide] : []);

  // Текущий слайд всегда виден в ленте.
  useEffect(() => {
    if (currentSlide) itemRefs.current.get(currentSlide)?.scrollIntoView({ block: "nearest" });
  }, [currentSlide]);

  const select = (id: string, e: { shiftKey: boolean; metaKey: boolean }) => {
    const next = clickSlide({ selected: [...selected], anchor: slideAnchor ?? currentSlide }, id, order, { shift: e.shiftKey, toggle: e.metaKey });
    useEditor.setState({ selectedSlides: next.selected, slideAnchor: next.anchor, focus: "navigator", selectedObjects: [], editing: null, activeCell: null });
    selectSlide(next.selected.includes(id) ? id : next.selected[0]);
  };

  const onPointerDown = (id: string) => (e: React.PointerEvent) => {
    if (e.button !== 0) return;
    if (!(e.shiftKey || e.metaKey) && selected.has(id) && selected.size > 1) {
      // Щелчок по уже выбранному: выбор не сбрасываем — вдруг это перетаскивание.
      selectSlide(id);
      useEditor.setState({ focus: "navigator" });
    } else select(id, e);
    const ids = selected.has(id) && !(e.shiftKey || e.metaKey) ? order.filter((x) => selected.has(x)) : [id];
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const level = layoutMode ? 0 : slides.find((s) => s.id === id)?.indent ?? 0;
    setDrag({ ids, grabbed: id, startX: e.clientX, startY: e.clientY, grabDx: e.clientX - r.left, grabDy: e.clientY - r.top, active: false, insertAt: null, level, rest: [], slotH: r.height, pointerX: e.clientX, pointerY: e.clientY });
  };

  /** Середины оставшихся строк в координатах прокрутки — там, где они стояли до начала перетаскивания:
   *  слот на месте взятой строки той же высоты, и сдвиг вбок оставляет слайд на месте, где его ни возьми. */
  const restRows = (ids: string[]) => {
    const list = listRef.current!;
    const top = list.getBoundingClientRect().top - list.scrollTop;
    return order
      .filter((id) => !ids.includes(id))
      .map((id) => {
        const r = itemRefs.current.get(id)!.closest(".navigator__row")!.getBoundingClientRect();
        return { id, mid: r.top - top + r.height / 2 };
      });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    if (!drag || !listRef.current) return;
    // Кнопку отпустили за лентой до начала перетаскивания — нажатие закончилось.
    if (!drag.active && e.buttons === 0) return setDrag(null);
    if (!drag.active && Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < DRAG_START) return;
    // Захват на всей ленте — только когда перетаскивание началось: строки, которые тянем, прячутся,
    // а щелчок, двойной щелчок и контекстное меню остаются у строки.
    if (!drag.active) listRef.current.setPointerCapture(e.pointerId);
    const rest = drag.active ? drag.rest : restRows(drag.ids);
    const list = listRef.current;
    // Как у Keynote 14.5 (замер 05.12): место решает середина взятого слайда, а не мышь — взятый за верх
    // встаёт после слайда раньше, за низ — позже; черта переходит, когда середина ближе 8 pt к середине слайда.
    const y = e.clientY - drag.grabDy + drag.slotH / 2 + DROP_LEAD - list.getBoundingClientRect().top + list.scrollTop;
    const before = insertionIndex(rest.map((r) => r.mid), y);
    const insertAt = before < rest.length ? order.indexOf(rest[before].id) : order.length;
    let level = 0;
    if (!layoutMode) {
      const start = slides.find((s) => s.id === drag.grabbed)?.indent ?? 0;
      const { min, max } = dropLevels(slides, drag.ids, fullIndex(insertAt));
      level = Math.max(min, Math.min(max, dragLevel(start, e.clientX - drag.startX)));
    }
    setDrag({ ...drag, active: true, rest, insertAt, level, pointerX: e.clientX, pointerY: e.clientY });
    autoScroll(list, e.clientY);
  };

  /** Место вставки в полной ленте (со слайдами свёрнутых групп). */
  const fullIndex = (visibleAt: number) => (visibleAt < order.length ? slides.findIndex((s) => s.id === order[visibleAt]) : slides.length);

  const onPointerUp = (e: React.PointerEvent) => {
    if (!drag) return;
    if (drag.active && drag.insertAt !== null) {
      if (layoutMode) {
        const all = slides.map((s) => s.id);
        const to = moveSlidesTarget(all, drag.ids, fullIndex(drag.insertAt));
        if (to !== null) void moveSlides(drag.ids, to);
      } else void dropSlides(drag.ids, fullIndex(drag.insertAt), drag.level);
    } else if (!e.shiftKey && !e.metaKey && selected.size > 1 && selected.has(drag.grabbed)) {
      select(drag.grabbed, e); // простой щелчок по выбранному — оставить только его
    }
    setDrag(null);
  };

  /** Указатель места: в ленте слайдов — пустое место с вертикальной чертой у края миниатюры на уровне броска, в макетах — линия. */
  const dropMark = (d: Drag) =>
    layoutMode ? (
      <div className="navigator__drop" />
    ) : (
      <div className="navigator__slot" style={{ height: d.slotH, "--indent": d.level } as React.CSSProperties} data-level={d.level}>
        <div className="navigator__slot-line" style={{ left: THUMB_LEFT + d.level * DRAG_LEVEL_STEP }} />
      </div>
    );

  const openMenu = (id: string) => (e: React.MouseEvent) => {
    e.preventDefault();
    if (!selected.has(id)) select(id, { shiftKey: false, metaKey: false });
    useEditor.setState({ focus: "navigator" });
    setMenu({ x: e.clientX, y: e.clientY });
  };

  const layoutName = (id: string) => presentation?.theme.layouts.find((l) => l.id === id)?.name ?? id;
  const menuSlides = slides.filter((s) => selected.has(s.id));
  const allSkipped = menuSlides.length > 0 && menuSlides.every((s) => s.skipped);
  // Порядок пунктов — как в контекстном меню ленты Keynote.
  // В режиме макетов — меню ленты макетов Keynote.
  const rename = () => {
    const layout = surfaceLayout(currentSlide);
    if (layout) useEditor.setState({ layoutDialog: { kind: "rename", layout } });
  };
  const layoutItems: MenuEntry[] = [
    { label: "Новый макет слайда", onSelect: () => void addSlide() },
    "separator",
    { label: "Удалить", onSelect: () => askDeleteLayout() },
    { label: "Дублировать", onSelect: () => void duplicateSlides() },
    "separator",
    { label: "Переименовать", onSelect: rename },
  ];
  const slideItems: MenuEntry[] = [
    { label: "Новый слайд", onSelect: () => void addSlide() },
    { label: allSkipped ? "Не пропускать" : "Пропустить", onSelect: () => void setSlidesSkipped(!allSkipped) },
    "separator",
    { label: "Вырезать", onSelect: () => void cutSelection() },
    { label: "Скопировать", onSelect: () => void copySelection() },
    { label: "Вставить", onSelect: () => void pasteText(null) },
    { label: "Удалить", onSelect: () => void deleteSlides() },
    { label: "Дублировать", onSelect: () => void duplicateSlides() },
    "separator",
    { label: "Сдвинуть вправо", onSelect: () => void indentSlides(1) },
    { label: "Сдвинуть влево", disabled: menuSlides.every((s) => s.indent === 0), onSelect: () => void indentSlides(-1) },
  ];

  return (
    <nav
      className={`navigator ${focus === "navigator" ? "navigator--focused" : ""} ${layoutMode ? "navigator--layouts" : ""}`}
      aria-label={layoutMode ? "Макеты слайдов" : "Слайды"}
      ref={listRef}
      onPointerDown={() => useEditor.setState({ focus: "navigator" })}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={() => setDrag(null)}
      onContextMenu={(e) => {
        if (e.target === e.currentTarget) {
          e.preventDefault();
          setMenu({ x: e.clientX, y: e.clientY });
        }
      }}
    >
      <div className="navigator__titlebar" data-tauri-drag-region />
      {slides.map((slide, i) => {
        if (folded.has(slide.id)) return null;
        const isSelected = selected.has(slide.id);
        const showLineBefore = drag?.active && drag.insertAt === order.indexOf(slide.id);
        const indent = layoutMode ? 0 : slide.indent;
        const slideNo = slideNumbers[i];
        // Слайды, которые тянем, на время уходят из ленты — как в Keynote.
        const lifted = !layoutMode && drag?.active && drag.ids.includes(slide.id);
        return (
          <Fragment key={slide.id}>
          {showLineBefore && drag ? dropMark(drag) : null}
          <div className={`navigator__row ${lifted ? "navigator__row--lifted" : ""}`} style={indent ? ({ "--indent": indent } as React.CSSProperties) : undefined}>
            <div
              ref={(el) => {
                if (el) itemRefs.current.set(slide.id, el);
                else itemRefs.current.delete(slide.id);
              }}
              role="option"
              aria-selected={isSelected}
              aria-label={layoutMode ? `Макет ${layoutName(slide.layout)}` : slideNo !== null ? `Слайд ${slideNo}` : "Пропущенный слайд"}
              className={[
                "navigator__item",
                isSelected ? "navigator__item--selected" : "",
                slide.id === currentSlide ? "navigator__item--current" : "",
                slide.skipped ? "navigator__item--skipped" : "",
                drag?.active && drag.ids.includes(slide.id) ? "navigator__item--dragging" : "",
              ].join(" ")}
              onPointerDown={onPointerDown(slide.id)}
              onContextMenu={openMenu(slide.id)}
            >
              {layoutMode ? (
                <>
                  <SlideSvg svg={svgs[slide.id]} className="navigator__thumb" />
                  <span className="navigator__name" onDoubleClick={rename}>
                    {layoutName(slide.layout)}
                  </span>
                </>
              ) : (
                <>
                  <span className="navigator__number">{slideNo ?? ""}</span>
                  {hasGroup(slides, i) ? (
                    <button
                      type="button"
                      className={`navigator__fold ${slide.collapsed ? "navigator__fold--collapsed" : ""}`}
                      aria-label={slide.collapsed ? "Развернуть группу" : "Свернуть группу"}
                      aria-expanded={!slide.collapsed}
                      onPointerDown={(e) => e.stopPropagation()}
                      onClick={(e) => {
                        e.stopPropagation();
                        void setSlideCollapsed(slide.id, !slide.collapsed);
                      }}
                    >
                      <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                        <path d="M3.25 1.75 6.5 5 3.25 8.25" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
                      </svg>
                    </button>
                  ) : null}
                  {slide.skipped ? <div className="navigator__skipped-bar" /> : <SlideSvg svg={svgs[slide.id]} className="navigator__thumb" />}
                  {hasTransitionBadge(slides, i) ? <span className="navigator__transition-badge" aria-label="Есть переход" /> : null}
                </>
              )}
            </div>
          </div>
          </Fragment>
        );
      })}
      {drag?.active && drag.insertAt === order.length ? dropMark(drag) : null}
      {drag?.active && !layoutMode ? (
        <div className="navigator__ghost" style={{ left: drag.pointerX - drag.grabDx, top: drag.pointerY - drag.grabDy }} aria-hidden="true">
          <SlideSvg svg={svgs[drag.grabbed]} className="navigator__thumb" />
        </div>
      ) : null}
      {menu ? <ContextMenu x={menu.x} y={menu.y} items={layoutMode ? layoutItems : slideItems} onClose={() => setMenu(null)} /> : null}
    </nav>
  );
}

function autoScroll(el: HTMLElement | null, y: number) {
  if (!el) return;
  const r = el.getBoundingClientRect();
  if (y < r.top + 30) el.scrollTop -= 12;
  else if (y > r.bottom - 30) el.scrollTop += 12;
}
