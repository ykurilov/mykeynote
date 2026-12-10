// «Динамический» фон панели «Слайд», как у Keynote: сетка образцов, «Просмотр
// движения», цвета и ручки своего вида; последняя страница — «Свои» фоны.
// Образцы рисует наш рендер.
import { useEffect, useRef, useState } from "react";

import type { Fill } from "../../../bindings/Fill";
import type { GradientStop } from "../../../bindings/GradientStop";
import { core, type DynamicBackgroundPicture } from "../../../core/api";
import { SlideSvg } from "../../../core/SlideSvg";
import { useEditor } from "../../editorState";
import { addStop, moveStop, removeStop } from "../../logic/gradientStops";
import { isSamePreset, withDynamicAngle, withDynamicColor, type DynamicFill } from "../../logic/dynamicBackground";
import {
  CUSTOM_BACKGROUND_SLOTS,
  customBackgrounds,
  dynamicKnobs,
  knobValue,
  rememberCustomBackground,
  withKnob,
  type DynamicKnob,
} from "../../logic/dynamicKnobs";
import { ColorWell, NumberField, Slider } from "../controls";
import { AngleKnob } from "./AngleKnob";

/** Образцов на странице сетки, как у Keynote: 3 × 2. */
const PER_PAGE = 6;

let loaded: Promise<DynamicBackgroundPicture[]> | null = null;

/** Образцы не зависят от документа: грузятся один раз за запуск. */
export function useDynamicBackgrounds(): DynamicBackgroundPicture[] {
  const [pictures, setPictures] = useState<DynamicBackgroundPicture[]>([]);
  useEffect(() => {
    let cancelled = false;
    loaded ??= core.dynamicBackgrounds().catch((e) => {
      loaded = null;
      throw e;
    });
    loaded.then((p) => !cancelled && setPictures(p)).catch(console.error);
    return () => {
      cancelled = true;
    };
  }, []);
  return pictures;
}

/** Первый образец — то, что ставит переключатель «Динамический». */
export async function firstDynamicBackground(): Promise<DynamicFill | undefined> {
  loaded ??= core.dynamicBackgrounds();
  return (await loaded)[0]?.fill;
}

function Chevron({ flip = false }: { flip?: boolean }) {
  return (
    <svg width="7" height="12" viewBox="0 0 7 12" aria-hidden style={flip ? { transform: "scaleX(-1)" } : undefined}>
      <path d="M1 1l5 5-5 5" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );
}

/** Картинка своего фона: рисует наш рендер по запросу. */
function CustomPicture({ fill, index }: { fill: DynamicFill; index: number }) {
  const [svg, setSvg] = useState("");
  const key = JSON.stringify(fill);
  useEffect(() => {
    let cancelled = false;
    core
      .dynamicBackgroundSvg(fill, `dyn-own-${index}-`)
      .then((s) => !cancelled && setSvg(s))
      .catch(console.error);
    return () => {
      cancelled = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key, index]);
  return svg ? <SlideSvg svg={svg} className="dyn-presets__picture" /> : null;
}

function KnobSlider({ knob, fill, onChange }: { knob: DynamicKnob; fill: DynamicFill; onChange: (f: Fill, final: boolean) => void }) {
  const value = knobValue(fill, knob.key);
  const name = `Динамический фон: ${knob.label.toLowerCase()}`;
  const wide = knob.max - knob.min > 20;
  return (
    <div className="insp-line dyn-slider">
      <span className="dyn-field__label">{knob.label}</span>
      <span className="dyn-slider__row">
        <Slider label={name} min={knob.min} max={knob.max} step={0.01} value={value} onChange={(v, final) => onChange(withKnob(fill, knob.key, v), final)} />
        <NumberField
          label={`${name}, число`}
          value={value}
          min={knob.min}
          max={knob.max}
          step={wide ? 1 : 0.01}
          decimals={2}
          width={73}
          onCommit={(v) => onChange(withKnob(fill, knob.key, v), true)}
        />
      </span>
    </div>
  );
}

const sameFill = (a: DynamicFill, b: DynamicFill) => JSON.stringify(a) === JSON.stringify(b);

export function DynamicBackground({ fill, onChange }: { fill: DynamicFill; onChange: (f: Fill, final: boolean) => void }) {
  const presets = useDynamicBackgrounds();
  const motionPreview = useEditor((s) => s.motionPreview);
  const set = useEditor((s) => s.set);
  const [own, setOwn] = useState(customBackgrounds);
  const presetPages = Math.max(1, Math.ceil(presets.length / PER_PAGE));
  // Последняя страница — «Свои»: «+» и ячейки под сохранённые фоны, как у Keynote.
  const pages = presetPages + 1;
  const ownPage = presetPages;
  // Открыта страница выбранного образца, пока человек сам не перелистнул.
  const [page, setPage] = useState<number | null>(null);
  const selected = presets.findIndex((p) => isSamePreset(fill, p.fill));
  const isOwn = selected < 0 && own.some((f) => sameFill(f, fill));
  const shownPage = Math.min(page ?? (isOwn ? ownPage : Math.max(0, Math.floor(selected / PER_PAGE))), pages - 1);
  return (
    <>
      <div className="dyn-presets">
        <button className="dyn-presets__arrow" aria-label="Предыдущие образцы" onClick={() => setPage((shownPage - 1 + pages) % pages)}>
          <Chevron flip />
        </button>
        <div className="dyn-presets__grid">
          {shownPage === ownPage ? (
            <>
              <button className="dyn-presets__item dyn-presets__add" aria-label="Сохранить текущий фон" title="Сохранить текущий фон" onClick={() => setOwn(rememberCustomBackground(fill))}>
                <svg width="14" height="14" viewBox="0 0 14 14" aria-hidden>
                  <path d="M7 1v12M1 7h12" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" />
                </svg>
              </button>
              {Array.from({ length: CUSTOM_BACKGROUND_SLOTS }, (_, i) =>
                own[i] ? (
                  <button
                    key={i}
                    className="dyn-presets__item"
                    aria-label={`Свой фон ${i + 1}`}
                    aria-pressed={sameFill(own[i], fill)}
                    onClick={() => onChange(own[i], true)}
                  >
                    <CustomPicture fill={own[i]} index={i} />
                  </button>
                ) : (
                  <span key={i} className="dyn-presets__item dyn-presets__empty" aria-label={`Пустая ячейка ${i + 1}`} />
                ),
              )}
            </>
          ) : (
            presets.slice(shownPage * PER_PAGE, shownPage * PER_PAGE + PER_PAGE).map((p) => (
              <button
                key={p.id}
                className="dyn-presets__item"
                aria-label={p.name}
                title={p.name}
                aria-pressed={isSamePreset(fill, p.fill)}
                onClick={() => onChange(p.fill, true)}
              >
                <SlideSvg svg={p.svg} className="dyn-presets__picture" />
              </button>
            ))
          )}
        </div>
        <button className="dyn-presets__arrow" aria-label="Следующие образцы" onClick={() => setPage((shownPage + 1) % pages)}>
          <Chevron />
        </button>
      </div>
      <div className="dyn-presets__pages">
        {Array.from({ length: pages }, (_, i) => (
          <button key={i} className="dyn-presets__dot" aria-label={`Страница ${i + 1}`} aria-pressed={i === shownPage} onClick={() => setPage(i)} />
        ))}
      </div>
      <label className="insp-line dyn-motion">
        <span className="dyn-motion__label">Просмотр движения</span>
        <input
          type="checkbox"
          role="switch"
          className="switch"
          aria-label="Просмотр движения"
          checked={motionPreview}
          onChange={(e) => set({ motionPreview: e.target.checked })}
        />
      </label>
      <DynamicColors fill={fill} onChange={onChange} />
      {fill.style === "waves" && (
        <div className="insp-line dyn-angle">
          <span className="dyn-field__label">Цвет фона</span>
          <ColorWell
            label="Динамический фон: цвет фона"
            value={fill.background ?? fill.stops[0]?.color ?? "#000000"}
            onChange={(c) => onChange({ ...fill, background: c }, false)}
          />
        </div>
      )}
      {fill.style === "blur" && (
        <div className="insp-line dyn-angle">
          <span className="dyn-field__label">Угол</span>
          <AngleKnob label="Динамический фон: угол" angle={fill.angle} onChange={(a) => onChange(withDynamicAngle(fill, a), false)} />
          <NumberField label="Динамический фон: угол, градусы" value={fill.angle} min={0} max={360} step={1} decimals={1} suffix="°" width={73} onCommit={(a) => onChange(withDynamicAngle(fill, a), true)} />
        </div>
      )}
      {dynamicKnobs(fill).map((k) => (
        <KnobSlider key={k.key} knob={k} fill={fill} onChange={onChange} />
      ))}
    </>
  );
}

/** Стащить точку вниз с полосы дальше этого — точка убирается, как в Keynote. */
const REMOVE_DROP = 24;

/**
 * «Цвета»: полоса и точки под ней, как у Keynote. Щелчок по полосе — новая точка
 * цветом полосы в этом месте; точку тянут вдоль полосы; стащили вниз или Delete —
 * точка убирается (две последние остаются); щелчок по точке — выбор цвета.
 */
function DynamicColors({ fill, onChange }: { fill: DynamicFill; onChange: (f: Fill, final: boolean) => void }) {
  const barRef = useRef<HTMLDivElement>(null);
  const wellsRef = useRef<HTMLDivElement>(null);
  const drag = useRef<{ index: number; base: GradientStop[]; x: number; y: number; offset: number; moved: boolean; removing: boolean } | null>(null);
  const [removing, setRemoving] = useState<number | null>(null);
  const bar = `linear-gradient(90deg, ${fill.stops.map((s) => `${s.color} ${s.offset * 100}%`).join(", ")})`;
  const withStops = (stops: GradientStop[]): Fill => ({ ...fill, stops });
  const offsetAt = (el: HTMLElement | null, clientX: number) => {
    const r = el?.getBoundingClientRect();
    return r && r.width ? Math.min(1, Math.max(0, (clientX - r.left) / r.width)) : 0;
  };

  const finish = () => {
    const d = drag.current;
    drag.current = null;
    setRemoving(null);
    if (!d) return false;
    if (d.removing && d.base.length > 2) onChange(withStops(removeStop(d.base, d.index)), true);
    else if (d.moved) onChange(withStops(moveStop(d.base, d.index, d.offset)), true);
    return d.moved || d.removing;
  };

  return (
    <div className="insp-line dyn-colors">
      <span className="dyn-field__label">Цвета</span>
      <div
        ref={barRef}
        className="dyn-colors__bar"
        style={{ background: bar }}
        aria-label="Динамический фон: полоса цветов"
        onPointerDown={(e) => onChange(withStops(addStop(fill.stops, offsetAt(barRef.current, e.clientX))), true)}
      />
      <div className="dyn-colors__wells" ref={wellsRef}>
        {fill.stops.map((s, i) => (
          <span
            key={i}
            className={`dyn-colors__well ${removing === i ? "dyn-colors__well--removing" : ""}`}
            style={{ left: `${s.offset * 100}%` }}
            tabIndex={-1}
            onPointerDown={(e) => {
              try {
                e.currentTarget.setPointerCapture(e.pointerId);
              } catch {
                /* без захвата указателя — тянется, пока он над точкой */
              }
              drag.current = { index: i, base: fill.stops, x: e.clientX, y: e.clientY, offset: s.offset, moved: false, removing: false };
            }}
            onPointerMove={(e) => {
              const d = drag.current;
              if (!d || e.buttons !== 1) return;
              d.removing = e.clientY - d.y > REMOVE_DROP && d.base.length > 2;
              setRemoving(d.removing ? i : null);
              if (d.removing || (!d.moved && Math.abs(e.clientX - d.x) < 3)) return;
              d.moved = true;
              d.offset = offsetAt(wellsRef.current, e.clientX);
              onChange(withStops(moveStop(d.base, d.index, d.offset)), false);
            }}
            onPointerUp={(e) => {
              if (finish()) e.currentTarget.dataset.dragged = "1";
            }}
            onPointerCancel={finish}
            // Протянули точку — щелчок после этого не открывает выбор цвета.
            onClickCapture={(e) => {
              if ((e.currentTarget as HTMLElement).dataset.dragged) {
                delete (e.currentTarget as HTMLElement).dataset.dragged;
                e.preventDefault();
              }
            }}
            onKeyDown={(e) => {
              if ((e.key === "Delete" || e.key === "Backspace") && fill.stops.length > 2) {
                e.preventDefault();
                onChange(withStops(removeStop(fill.stops, i)), true);
              }
            }}
          >
            <svg className="dyn-colors__pin" width="12" height="18" viewBox="0 0 12 18" aria-hidden>
              <path d="M6 .5l5.5 4.6v10.9a1.5 1.5 0 0 1-1.5 1.5H2A1.5 1.5 0 0 1 .5 16V5.1z" />
            </svg>
            <ColorWell label={`Динамический фон: цвет ${i + 1}`} value={s.color} onChange={(c) => onChange(withDynamicColor(fill, i, c), false)} />
          </span>
        ))}
      </div>
    </div>
  );
}
