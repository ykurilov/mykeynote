// Навигатор слайдов в окне показа, как у Keynote 14.5 (замер kctl2 05.12): цифра открывает полосу
// миниатюр слева; поле номера, «Переход», текущий слайд обведён жёлтым, набранный — синим.
// Клавиши ведёт окно показа (keys.ts): здесь только вид и щелчки. Закрытый навигатор остаётся
// в окне с готовыми миниатюрами: по цифре полоса появляется одним кадром, без чёрных миниатюр.
import { useEffect, useRef, useState } from "react";

import type { SlideId } from "../core/types";
import type { ShowDeck } from "./navigation";
import { hiddenAfter } from "./schedule";
import { createLayer } from "./stage";

export function ShowNavigator({
  deck,
  svgOf,
  current,
  field,
  open,
  onGo,
  onClose,
}: {
  deck: ShowDeck;
  svgOf: (id: SlideId) => Promise<string>;
  /** Слайд на экране (индекс в колоде). */
  current: number;
  /** Номер в поле навигатора. */
  field: string;
  /** Набран номер: навигатор на экране. Закрытый остаётся в окне с готовыми миниатюрами. */
  open: boolean;
  /** Перейти к слайду по номеру (с 1). */
  onGo: (n: number) => void;
  onClose: () => void;
}) {
  const target = Number(field) - 1;
  const listRef = useRef<HTMLDivElement>(null);
  // Уезжает влево только закрытый после открытия: положенный заранее лежит под подложкой без движения.
  const [wasOpen, setWasOpen] = useState(open);
  const [leaving, setLeaving] = useState(false);
  if (open !== wasOpen) {
    setWasOpen(open);
    setLeaving(!open);
  }
  useEffect(() => {
    if (!open) return;
    listRef.current?.querySelector(".presenter-nav__item--target, .presenter-nav__item--current")?.scrollIntoView({ block: "nearest" });
  }, [open, current, target]);
  return (
    <aside
      className={`show-nav presenter-nav${open ? "" : " show-nav--closed"}${leaving ? " show-nav--leaving" : ""}`}
      aria-label="Навигатор слайдов"
      aria-hidden={open ? undefined : true}
      // Закрытый лежит под подложкой: его кнопки не берут фокус.
      inert={!open}
      onMouseDown={(e) => e.stopPropagation()} onClick={(e) => e.stopPropagation()}>
      <div className="presenter-nav__jump">
        <button type="button" className="show-nav__back" aria-label="Закрыть навигатор слайдов" onClick={onClose}>
          <svg viewBox="0 0 8 14" width="8" height="14" aria-hidden="true">
            <path d="M7 1 1 7l6 6" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" />
          </svg>
        </button>
        <input className="presenter-nav__search" aria-label="Перейти к слайду" value={field} readOnly />
        <button type="button" className="presenter-nav__go" disabled={!field} onClick={() => onGo(Number(field))}>
          Переход
        </button>
      </div>
      <div className="presenter-nav__list" ref={listRef}>
        {deck.slides.map((s, i) => (
          <button
            type="button"
            key={s.id}
            className={`presenter-nav__item${i === current ? " presenter-nav__item--current" : ""}${i === target ? " presenter-nav__item--target" : ""}${s.skipped ? " presenter-nav__item--skipped" : ""}`}
            onClick={() => onGo(i + 1)}
            title={`Слайд ${i + 1}`}
          >
            <span className="presenter-nav__number">{i + 1}</span>
            <span className="presenter-nav__thumb">
              <Thumb deck={deck} index={i} svgOf={svgOf} />
            </span>
          </button>
        ))}
      </div>
    </aside>
  );
}

/** Миниатюра слайда со всеми сборками, объекты на исходных местах — как в навигаторе Keynote. */
function Thumb({ deck, index, svgOf }: { deck: ShowDeck; index: number; svgOf: (id: SlideId) => Promise<string> }) {
  const ref = useRef<HTMLDivElement>(null);
  const slide = deck.slides[index];
  const schedule = deck.schedules[index];
  useEffect(() => {
    const box = ref.current;
    if (!box || !slide || !schedule) return;
    let cancelled = false;
    const draw = () =>
      void svgOf(slide.id).then((svg) => {
        if (cancelled) return;
        const layer = createLayer(svg, schedule, hiddenAfter(schedule, schedule.steps.length), 0);
        layer.querySelector("svg")?.setAttribute("preserveAspectRatio", "none");
        box.replaceChildren(layer);
      });
    // Миниатюра рисуется, когда подходит к видимой части списка: большая презентация открывается сразу.
    if (typeof IntersectionObserver === "undefined") draw();
    const seen =
      typeof IntersectionObserver === "undefined"
        ? null
        : new IntersectionObserver(
            (entries) => {
              if (!entries.some((e) => e.isIntersecting)) return;
              seen?.disconnect();
              draw();
            },
            // По сторонам тоже: закрытый навигатор сдвинут за левый край и рисует миниатюры заранее.
            { rootMargin: "400px 400px" },
          );
    seen?.observe(box);
    return () => {
      cancelled = true;
      seen?.disconnect();
    };
  }, [svgOf, slide, schedule]);
  return (
    <div className="presenter__slide">
      <div ref={ref} className="presenter__slide-svg" />
    </div>
  );
}
