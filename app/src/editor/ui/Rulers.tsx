// Линейки холста сверху и слева («Вид › Показать линейки», ⌘R), как у Keynote 14.5 (замеры k93, k95–k97).
// Холст прокручивается под ними, а линейки стоят на месте: деления считаются от места слайда на экране.
// Линейка — два слоя: полупрозрачный фон с краем и над ним деления, подписи и метки, которые не закрашивают,
// а сдвигают яркость того, что под ними (наложение из CSS), — над белым слайдом линейка светлее, деления видны так же.
// Пока объект тянут или меняют его размер, на обеих линейках — тёмные метки краёв и середины.
// Из линейки тянут свою направляющую (OwnGuides): сверху — горизонтальную, слева — вертикальную;
// пока её тянут, на другой линейке одна тёмная метка на её месте (k99).

import { useCallback, useEffect, useLayoutEffect, useRef, type DOMAttributes, type RefObject } from "react";
import type { GuideAxis } from "../../bindings/GuideAxis";
import { useAppSettings } from "../../prefs/appSettings";
import { useDevicePixelRatio } from "../devicePixelRatio";
import { rulerTicks } from "../logic/rulers";

/** Толщина линейки, точки экрана. */
export const RULER_SIZE = 16;

/** Рамка объекта в точках слайда. */
export interface RulerMarks {
  x: number;
  y: number;
  width: number;
  height: number;
}

/** Сколько точек экрана занимает самая длинная подпись: сверху «1000», слева столбик из четырёх цифр. */
const LABEL_REACH = 4 * 11.5;

const TICK_LENGTH = { fine: 3, minor: 4, mid: 6, major: RULER_SIZE } as const;

interface RulerLook {
  background: string;
  border: string;
  tick: string;
  major: string;
  label: string;
  mark: string;
}

function lookOf(el: Element, axis: "x" | "y"): RulerLook {
  const css = getComputedStyle(el);
  const v = (name: string) => css.getPropertyValue(name).trim();
  return {
    background: v(axis === "x" ? "--ruler-top-bg" : "--ruler-left-bg"),
    border: v(axis === "x" ? "--ruler-top-border" : "--ruler-left-border"),
    tick: v("--ruler-tick"),
    major: v("--ruler-major"),
    label: v("--ruler-label"),
    mark: v("--ruler-mark"),
  };
}

export function Rulers({
  host,
  stage,
  scale,
  slide,
  marks,
  guideMark = null,
  grip,
}: {
  host: RefObject<HTMLElement | null>;
  stage: RefObject<HTMLElement | null>;
  scale: number;
  slide: { width: number; height: number };
  marks: RulerMarks | null;
  /** Своя направляющая, которую тянут: метка на линейке поперёк неё. */
  guideMark?: { axis: GuideAxis; at: number } | null;
  /** Обработчики указателя, чтобы тянуть новую направляющую из линейки. */
  grip?: (axis: GuideAxis) => Pick<DOMAttributes<Element>, "onPointerDown" | "onPointerMove" | "onPointerUp" | "onPointerCancel">;
}) {
  const topRef = useRef<HTMLCanvasElement>(null);
  const leftRef = useRef<HTMLCanvasElement>(null);
  const topInkRef = useRef<HTMLCanvasElement>(null);
  const leftInkRef = useRef<HTMLCanvasElement>(null);
  const units = useAppSettings((s) => s.rulerUnits);
  const originCentre = useAppSettings((s) => s.rulerOriginCentre);
  const percent = useAppSettings((s) => s.rulerPercent);
  const dpr = useDevicePixelRatio();

  const draw = useCallback(() => {
    const stageEl = stage.current;
    for (const axis of ["x", "y"] as const) {
      const canvas = axis === "x" ? topRef.current : leftRef.current;
      const inkCanvas = axis === "x" ? topInkRef.current : leftInkRef.current;
      if (!canvas || !inkCanvas || !stageEl) continue;
      const box = canvas.getBoundingClientRect();
      const s = stageEl.getBoundingClientRect();
      const length = axis === "x" ? box.width : box.height;
      const offset = axis === "x" ? s.left - box.left : s.top - box.top;
      const slideLength = axis === "x" ? slide.width : slide.height;
      for (const c of [canvas, inkCanvas]) {
        c.width = Math.round(box.width * dpr);
        c.height = Math.round(box.height * dpr);
      }
      const back = canvas.getContext("2d");
      const ctx = inkCanvas.getContext("2d");
      if (!back || !ctx) continue;
      const look = lookOf(canvas, axis);
      back.setTransform(dpr, 0, 0, dpr, 0, 0);
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
      // Фон и край к холсту (снизу у верхней линейки, справа у левой, в одну точку) — встык, без двойного слоя.
      back.fillStyle = look.background;
      if (axis === "x") back.fillRect(0, 0, box.width, RULER_SIZE - 1);
      else back.fillRect(0, 0, RULER_SIZE - 1, box.height);
      back.fillStyle = look.border;
      if (axis === "x") back.fillRect(0, RULER_SIZE - 1, box.width, 1);
      else back.fillRect(RULER_SIZE - 1, 0, 1, box.height);
      const hair = 1 / dpr;
      // Деление — линия в один пиксель экрана, ровно по пикселю.
      const px = (v: number) => Math.round((offset + v * scale) * dpr) / dpr;
      // С запасом за началом линейки: подпись, чьё деление уже за краем, видна хвостом, как в Keynote (k93, начало в центре).
      const ticks = rulerTicks({ from: -(offset + LABEL_REACH) / scale, to: (length - offset) / scale, slideLength, scale, units, originCentre, percent });
      ctx.font = "9px -apple-system, system-ui, sans-serif";
      ctx.textBaseline = "alphabetic";
      for (const t of ticks) {
        const at = px(t.at);
        const len = TICK_LENGTH[t.size];
        ctx.fillStyle = t.size === "major" ? look.major : look.tick;
        if (axis === "x") ctx.fillRect(at, RULER_SIZE - 1 - Math.min(len, RULER_SIZE - 1), hair, Math.min(len, RULER_SIZE - 1));
        else ctx.fillRect(RULER_SIZE - 1 - Math.min(len, RULER_SIZE - 1), at, Math.min(len, RULER_SIZE - 1), hair);
        if (t.label === undefined) continue;
        ctx.fillStyle = look.label;
        // Сверху подпись справа от деления; слева — цифры столбиком под делением (k93).
        if (axis === "x") ctx.fillText(t.label, at + 2.5, 9.25);
        else [...t.label].forEach((ch, i) => ctx.fillText(ch, 2.5, at + 11 + i * 11.5));
      }
      const markAt = marks ? (axis === "x" ? [marks.x, marks.x + marks.width / 2, marks.x + marks.width] : [marks.y, marks.y + marks.height / 2, marks.y + marks.height]) : [];
      // Вертикальную направляющую отмечает верхняя линейка, горизонтальную — левая.
      if (guideMark && (guideMark.axis === "vertical") === (axis === "x")) markAt.push(guideMark.at);
      if (markAt.length) {
        ctx.fillStyle = look.mark;
        for (const v of markAt) {
          // Ровно по пикселям экрана: со сдвигом в полпикселя линия на обычном экране расплывается в два бледных столбца.
          const at = px(v);
          if (axis === "x") ctx.fillRect(at, 0, 1, RULER_SIZE - 1);
          else ctx.fillRect(0, at, RULER_SIZE - 1, 1);
        }
      }
    }
  }, [stage, scale, slide.width, slide.height, units, originCentre, percent, dpr, marks, guideMark]);

  useLayoutEffect(() => draw());

  // Прокрутка и размер холста двигают слайд под линейками.
  useEffect(() => {
    const el = host.current;
    if (!el) return;
    let frame = 0;
    const later = () => {
      cancelAnimationFrame(frame);
      frame = requestAnimationFrame(draw);
    };
    el.addEventListener("scroll", later, { passive: true });
    const ro = new ResizeObserver(later);
    ro.observe(el);
    // Цвета линеек — из CSS темы на миг рисования; сменили тему системы — перерисовать.
    const scheme = window.matchMedia("(prefers-color-scheme: dark)");
    scheme.addEventListener("change", later);
    return () => {
      cancelAnimationFrame(frame);
      el.removeEventListener("scroll", later);
      scheme.removeEventListener("change", later);
      ro.disconnect();
    };
  }, [host, draw]);

  return (
    <>
      <div className="ruler-corner" aria-hidden="true" />
      <canvas className="ruler ruler--top" ref={topRef} aria-hidden="true" {...grip?.("horizontal")} />
      <canvas className="ruler ruler--left" ref={leftRef} aria-hidden="true" {...grip?.("vertical")} />
      <canvas className="ruler-ink ruler-ink--top" ref={topInkRef} aria-hidden="true" />
      <canvas className="ruler-ink ruler-ink--left" ref={leftInkRef} aria-hidden="true" />
    </>
  );
}
