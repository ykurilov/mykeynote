// Свои направляющие слайда на холсте, как в Keynote 14.5 (кадры k99).
// Линия — в одну точку экрана цветом линий выравнивания, через весь холст, не только по слайду.
// Новую тянут из линейки: сверху — горизонтальную, слева — вертикальную. Свою переносят за саму линию.
// Пока тянут — ярлычок у курсора «y: 280 пт  25,95 %» и тёмная метка на другой линейке;
// за краем слайда или над линейкой линии нет, отпустили там — направляющая убрана (новая — не появилась).
import { useRef, useState, type PointerEvent as ReactPointerEvent, type RefObject } from "react";
import type { GuideAxis } from "../../bindings/GuideAxis";
import type { SlideGuide } from "../../bindings/SlideGuide";
import type { Point } from "../logic/geometry";
import { guideOnSlide, guideTipText, placeGuide } from "../logic/ownGuides";
import type { RulerUnits } from "../logic/rulerUnits";
import { RULER_SIZE } from "./Rulers";

/** Линия тянется далеко за слайд: холст обрезает её своим краем, прокрутку она не растягивает (рисунок SVG, не блок). */
const REACH = 100_000;
/** Полоса, за которую хватают линию, точки экрана: у Keynote 14.5 линию берут в 5 точках от неё, в 6 — уже объект под ней (k103). */
const GRIP_WIDTH = 11;
/** Ярлычок у Keynote — левым верхним углом у курсора, чуть ниже и правее (k99). */
const TIP_OFFSET = { x: 1, y: 2.5 };

export interface GuideDrag {
  index?: number;
  axis: GuideAxis;
  position: number;
  /** Курсор в точках экрана от левого верхнего угла слайда. */
  cursor: Point;
  /** Над слайдом и не над линейкой: линию видно, отпустить — оставить. */
  inside: boolean;
}

type Handlers = Pick<React.DOMAttributes<Element>, "onPointerDown" | "onPointerMove" | "onPointerUp" | "onPointerCancel">;

export function useGuideDrag({
  guides,
  stage,
  host,
  rulersShown,
  scale,
  size,
  onCommit,
}: {
  guides: SlideGuide[];
  stage: RefObject<HTMLElement | null>;
  host: RefObject<HTMLElement | null>;
  rulersShown: boolean;
  scale: number;
  size: { width: number; height: number };
  onCommit: (guides: SlideGuide[]) => void;
}) {
  const [drag, setDrag] = useState<GuideDrag | null>(null);
  const live = useRef<GuideDrag | null>(null);
  /** Где нажали: отпустили там же — это щелчок, а не перенос. */
  const pressedAt = useRef<{ x: number; y: number } | null>(null);
  const set = (d: GuideDrag | null) => {
    live.current = d;
    setDrag(d);
  };

  const at = (e: ReactPointerEvent, axis: GuideAxis, index?: number): GuideDrag | null => {
    const s = stage.current?.getBoundingClientRect();
    if (!s) return null;
    const cursor = { x: e.clientX - s.left, y: e.clientY - s.top };
    const position = (axis === "vertical" ? cursor.x : cursor.y) / scale;
    const h = host.current?.getBoundingClientRect();
    const overRuler = rulersShown && !!h && (e.clientX < h.left + RULER_SIZE || e.clientY < h.top + RULER_SIZE);
    return { index, axis, position, cursor, inside: !overRuler && guideOnSlide(axis, position, size) };
  };

  const grip = (axis: GuideAxis, index?: number): Handlers => ({
    onPointerDown: (e) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      e.preventDefault();
      try {
        e.currentTarget.setPointerCapture(e.pointerId);
      } catch {
        // Указатель уже отпущен — тянуть нечего.
      }
      pressedAt.current = { x: e.clientX, y: e.clientY };
      set(at(e as ReactPointerEvent, axis, index));
    },
    onPointerMove: (e) => {
      if (!live.current) return;
      e.stopPropagation();
      set(at(e as ReactPointerEvent, axis, index));
    },
    onPointerUp: (e) => {
      const d = live.current;
      if (!d) return;
      e.stopPropagation();
      const end = at(e as ReactPointerEvent, axis, index) ?? d;
      set(null);
      const p = pressedAt.current;
      if (index !== undefined && p && p.x === e.clientX && p.y === e.clientY) return;
      const next = placeGuide(guides, { index, axis, position: end.inside ? end.position : -1 }, size);
      if (next) onCommit(next);
    },
    onPointerCancel: () => set(null),
  });

  return { drag, grip };
}

/** Линии своих направляющих в слое над слайдом; перетаскиваемая — там, где её держат.
 *  Полоса захвата своей остаётся и за краем слайда: на ней захват указателя, иначе перетаскивание оборвётся. */
/** Концы линии через весь холст. По середине точки экрана: линия в одну точку ложится ровно, а не размазывается на две бледные. */
function lineEnds(axis: GuideAxis, position: number, scale: number) {
  const p = Math.floor(position * scale) + 0.5;
  return axis === "vertical" ? { x1: p, x2: p, y1: -REACH, y2: REACH } : { y1: p, y2: p, x1: -REACH, x2: REACH };
}

export function OwnGuideLines({ guides, drag, scale, grip }: { guides: SlideGuide[]; drag: GuideDrag | null; scale: number; grip: (axis: GuideAxis, index?: number) => Handlers }) {
  const ends = (axis: GuideAxis, position: number) => lineEnds(axis, position, scale);
  return (
    <g className="own-guides">
      {guides.map((g, i) => {
        const held = drag?.index === i ? drag : null;
        const e = ends(g.axis, held ? held.position : g.position);
        return (
          <g key={i}>
            {!held || held.inside ? <line className="own-guide" {...e} /> : null}
            <line className={`own-guide__hit own-guide__hit--${g.axis}`} {...e} strokeWidth={GRIP_WIDTH} {...grip(g.axis, i)} />
          </g>
        );
      })}
      {drag && drag.index === undefined && drag.inside ? <line className="own-guide" {...ends(drag.axis, drag.position)} /> : null}
    </g>
  );
}

/** Направляющие макета на слайде (k108, k109): такая же линия, своим цветом из настроек; схватить нельзя. */
export function LayoutGuideLines({ guides, scale }: { guides: SlideGuide[]; scale: number }) {
  return (
    <g className="layout-guides">
      {guides.map((g, i) => (
        <line key={i} className="layout-guide" {...lineEnds(g.axis, g.position, scale)} />
      ))}
    </g>
  );
}

/** Ярлычок с местом направляющей; за краем слайда — с последним местом на слайде, как у Keynote (k99). Пока не дотянули до слайда — его нет. */
export function GuideTip({ drag, size, units }: { drag: GuideDrag; size: { width: number; height: number }; units: RulerUnits }) {
  const shownAt = useRef<number | null>(null);
  if (drag.inside) shownAt.current = drag.position;
  if (shownAt.current === null) return null;
  return (
    <div className="move-tip guide-tip" style={{ left: `${drag.cursor.x + TIP_OFFSET.x}px`, top: `${drag.cursor.y + TIP_OFFSET.y}px` }}>
      {guideTipText(drag.axis, shownAt.current, size, units)}
    </div>
  );
}
