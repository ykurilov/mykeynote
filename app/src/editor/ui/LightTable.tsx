// «Вид › Световой стол» Keynote 14.5: сетка миниатюр вместо ленты и слайда.
// Выбор (Shift — диапазон, Cmd — по одному), перетаскивание с раздвиганием
// соседей, двойной щелчок — назад в прежний вид; внизу — «Скрыть пропущенные
// слайды» и ползунок размера миниатюр.
import { Fragment, useEffect, useLayoutEffect, useRef, useState } from "react";

import { SlideSvg } from "../../core/SlideSvg";
import { useDocument } from "../../core/store";
import { moveSlides } from "../actions";
import { useEditor } from "../editorState";
import { lightTableDropIndex, lightTableGrid, lightTableScaleAt, lightTableScaleOf, lightTableSliderPosition, skippedHiddenOf } from "../logic/lightTable";
import { clickSlide } from "../logic/selection";
import { moveSlidesTarget, navigatorSlideNumbers } from "../logic/slideOrder";
import { leaveLightTable, saveLightTable, setLightTableColumns } from "../lightTableView";

interface Drag {
  ids: string[];
  grabbed: string;
  startX: number;
  startY: number;
  grabDx: number;
  grabDy: number;
  active: boolean;
  /** Место броска среди оставшихся миниатюр. */
  dropAt: number;
  pointerX: number;
  pointerY: number;
}

// Как в ленте: тянуть начинает сдвиг мыши от 3 px.
const DRAG_START = 3;

export function LightTable() {
  const { presentation, currentSlide, svgs, selectSlide } = useDocument();
  const view = useDocument((s) => s.documentPresentation?.view);
  const { selectedSlides, slideAnchor, focus } = useEditor();
  const scrollRef = useRef<HTMLDivElement>(null);
  const itemRefs = useRef(new Map<string, HTMLElement>());
  const [areaWidth, setAreaWidth] = useState(0);
  const [drag, setDrag] = useState<Drag | null>(null);
  const scale = lightTableScaleOf(view);
  const skippedHidden = skippedHiddenOf(view);
  const slides = presentation?.slides ?? [];
  const numbers = navigatorSlideNumbers(slides);
  const shown = slides.map((s, i) => ({ slide: s, number: numbers[i] })).filter(({ slide }) => !(skippedHidden && slide.skipped));
  const order = shown.map(({ slide }) => slide.id);
  const selected = new Set(selectedSlides.length ? selectedSlides : currentSlide ? [currentSlide] : []);
  const size = presentation?.slideSize;
  const aspect = size && size.height > 0 ? size.width / size.height : 16 / 9;
  const grid = lightTableGrid(areaWidth, scale, aspect);

  useLayoutEffect(() => {
    const el = scrollRef.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setAreaWidth(el.clientWidth));
    ro.observe(el);
    setAreaWidth(el.clientWidth);
    return () => ro.disconnect();
  }, []);

  useEffect(() => setLightTableColumns(grid.cols), [grid.cols]);

  // Текущий слайд виден на столе.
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
    e.stopPropagation();
    if (!(e.shiftKey || e.metaKey) && selected.has(id) && selected.size > 1) {
      selectSlide(id);
      useEditor.setState({ focus: "navigator" });
    } else select(id, e);
    const ids = selected.has(id) && !(e.shiftKey || e.metaKey) ? order.filter((x) => selected.has(x)) : [id];
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    setDrag({ ids, grabbed: id, startX: e.clientX, startY: e.clientY, grabDx: e.clientX - r.left, grabDy: e.clientY - r.top, active: false, dropAt: 0, pointerX: e.clientX, pointerY: e.clientY });
  };

  const onPointerMove = (e: React.PointerEvent) => {
    const el = scrollRef.current;
    if (!drag || !el) return;
    if (!drag.active && e.buttons === 0) return setDrag(null);
    if (!drag.active && Math.hypot(e.clientX - drag.startX, e.clientY - drag.startY) < DRAG_START) return;
    if (!drag.active) el.setPointerCapture(e.pointerId);
    const box = el.getBoundingClientRect();
    const rest = order.length - drag.ids.length;
    const dropAt = lightTableDropIndex(grid, e.clientX - box.left + el.scrollLeft, e.clientY - box.top + el.scrollTop, rest);
    setDrag({ ...drag, active: true, dropAt, pointerX: e.clientX, pointerY: e.clientY });
    if (e.clientY < box.top + 30) el.scrollTop -= 12;
    else if (e.clientY > box.bottom - 30) el.scrollTop += 12;
  };

  const onPointerUp = (e: React.PointerEvent) => {
    if (!drag) return;
    if (drag.active) {
      // Место среди оставшихся видимых → место в полной ленте.
      const rest = order.filter((id) => !drag.ids.includes(id));
      const all = slides.map((s) => s.id);
      const insertAt = drag.dropAt < rest.length ? all.indexOf(rest[drag.dropAt]) : all.length;
      const to = moveSlidesTarget(all, drag.ids, insertAt);
      if (to !== null) void moveSlides(drag.ids, to);
    } else if (!e.shiftKey && !e.metaKey && selected.size > 1 && selected.has(drag.grabbed)) {
      select(drag.grabbed, e);
    }
    setDrag(null);
  };

  const lifted = new Set(drag?.active ? drag.ids : []);
  const visible = shown.filter(({ slide }) => !lifted.has(slide.id));
  const vars = {
    "--lt-thumb-w": `${grid.thumbW}px`,
    "--lt-thumb-h": `${grid.thumbH}px`,
    "--lt-cols": grid.cols,
    "--lt-gap": `${grid.gap}px`,
    "--lt-pad-left": `${grid.padLeft}px`,
  } as React.CSSProperties;

  return (
    <div className={`light-table ${focus === "navigator" ? "light-table--focused" : ""}`} style={vars}>
      <div
        className="light-table__scroll"
        ref={scrollRef}
        role="listbox"
        aria-label="Световой стол"
        aria-multiselectable="true"
        onPointerDown={() => useEditor.setState({ focus: "navigator" })}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={() => setDrag(null)}
      >
        <div className="light-table__grid">
          {visible.map(({ slide, number }, i) => (
            <Fragment key={slide.id}>
              {drag?.active && drag.dropAt === i ? <div className="light-table__slot" aria-hidden="true" /> : null}
              <div
                ref={(el) => {
                  if (el) itemRefs.current.set(slide.id, el);
                  else itemRefs.current.delete(slide.id);
                }}
                role="option"
                aria-selected={selected.has(slide.id)}
                aria-label={number !== null ? `Слайд ${number}` : "Пропущенный слайд"}
                className={[
                  "light-table__item",
                  selected.has(slide.id) ? "light-table__item--selected" : "",
                  slide.id === currentSlide ? "light-table__item--current" : "",
                  slide.skipped ? "light-table__item--skipped" : "",
                ].join(" ")}
                onPointerDown={onPointerDown(slide.id)}
                onDoubleClick={() => void leaveLightTable(slide.id)}
              >
                <SlideSvg svg={svgs[slide.id]} className="light-table__thumb" />
                {/* У пропущенного номера нет, «-» — только в пилюле текущего, как в Keynote. */}
                <span className="light-table__number">{number ?? (slide.id === currentSlide ? "-" : "")}</span>
              </div>
            </Fragment>
          ))}
          {drag?.active && drag.dropAt >= visible.length ? <div className="light-table__slot" aria-hidden="true" /> : null}
        </div>
        {drag?.active ? (
          <div className="light-table__ghost" style={{ left: drag.pointerX - drag.grabDx, top: drag.pointerY - drag.grabDy, transformOrigin: `${drag.grabDx}px ${drag.grabDy}px` }} aria-hidden="true">
            <SlideSvg svg={svgs[drag.grabbed]} className="light-table__thumb" />
          </div>
        ) : null}
      </div>
      <div className="light-table__bar">
        <label className="checkbox light-table__skipped">
          <input type="checkbox" checked={skippedHidden} onChange={(e) => void saveLightTable({ skippedHidden: e.currentTarget.checked })} />
          Скрыть пропущенные слайды
        </label>
        <div className="light-table__size">
          <span className="light-table__size-icon light-table__size-icon--small" aria-hidden="true" />
          <input
            type="range"
            className="light-table__slider"
            aria-label="Размер миниатюр"
            min={-100}
            max={100}
            step={1}
            value={lightTableSliderPosition(scale)}
            aria-valuetext={`${Math.round(scale * 100)} %`}
            style={{ "--lt-fill": `${(lightTableSliderPosition(scale) + 100) / 2}%` } as React.CSSProperties}
            onChange={(e) => void saveLightTable({ scale: lightTableScaleAt(Number(e.currentTarget.value)) })}
          />
          <span className="light-table__size-icon light-table__size-icon--large" aria-hidden="true" />
        </div>
      </div>
    </div>
  );
}
