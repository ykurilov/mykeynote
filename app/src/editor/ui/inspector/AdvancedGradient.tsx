// «Сложная заливка градиентом», как у Keynote: полоса с точками под ней (щелчок по полосе — новая
// точка, перетаскивание — сдвиг, щелчок по точке — её цвет в окне «Цвета», Delete или увод
// вниз — убрать), ниже — вид градиента значками, «обратить», «Угол:» с ручкой и поле угла.
import { useEffect, useRef, useState } from "react";
import type { Fill } from "../../../bindings/Fill";
import type { GradientStop } from "../../../bindings/GradientStop";
import { attachColorPanel } from "../../colorPanel";
import { colorPanelPlace } from "../../logic/colorPalette";
import { keynoteAngle } from "../../logic/gradientAngle";
import { addStop, gradientCssStops, moveMidpoint, moveStop, removeStop, reverseStops } from "../../logic/gradientStops";
import { docColorCss } from "../../logic/docColor";
import { NumberField, Segmented } from "../controls";
import { AngleKnob } from "./AngleKnob";
import { GradientKindIcon, ReverseIcon } from "./gradientIcons";

export type AdvancedGradientFill = Extract<Fill, { type: "linearGradient" } | { type: "radialGradient" }>;

const css = (stops: GradientStop[]) => `linear-gradient(90deg, ${gradientCssStops(stops)})`;

/** Две точки без маркера — это уже «Заливка градиентом»; сложная держит маркер середины, как у Keynote. */
const keepAdvanced = (stops: GradientStop[]): GradientStop[] =>
  stops.length === 2 && stops.every((s) => s.midpoint === undefined) ? [{ ...stops[0], midpoint: 0.5 }, stops[1]] : stops;

/** Насколько точку надо увести от полосы вниз, чтобы убрать её (точки экрана). */
const TEAR_OFF = 24;
/** Сдвиг меньше этого — щелчок, а не перетаскивание. */
const CLICK_SLOP = 3;

export function AdvancedGradient({ fill, label, onChange }: { fill: AdvancedGradientFill; label: string; onChange: (f: Fill, final: boolean) => void }) {
  // Как у Keynote: пока по точке не щёлкнули, ни одна не выбрана.
  const [selected, setSelected] = useState<number | null>(null);
  const [tearing, setTearing] = useState(false);
  const bar = useRef<HTMLDivElement>(null);
  const drag = useRef<{ x: number; y: number; moved: boolean } | null>(null);
  const midDrag = useRef(false);
  const stops = fill.stops;
  const index = selected === null ? -1 : Math.min(selected, stops.length - 1);
  const withStops = (next: GradientStop[]): Fill => ({ ...fill, stops: next });
  // Окно «Цвета» живёт дольше одного кадра: цвет ставится в точку по текущим данным.
  const latest = useRef({ fill, onChange });
  latest.current = { fill, onChange };
  const detach = useRef<(() => void) | null>(null);
  useEffect(() => () => detach.current?.(), []);

  const offsetAt = (clientX: number) => {
    const r = bar.current!.getBoundingClientRect();
    return Math.min(1, Math.max(0, (clientX - r.left) / (r.width || 1)));
  };
  // После сортировки выбранной остаётся та же точка.
  const select = (next: GradientStop[], moved: GradientStop) => setSelected(Math.max(0, next.indexOf(moved)));
  const remove = (i: number) => {
    if (stops.length <= 2) return;
    setSelected(Math.max(0, i - 1));
    onChange(withStops(keepAdvanced(removeStop(stops, i))), true);
  };
  const openColors = (i: number, button: HTMLElement) => {
    detach.current?.();
    setSelected(i);
    const rect = button.getBoundingClientRect();
    const inspector = button.closest(".inspector")?.getBoundingClientRect();
    const place = inspector ? colorPanelPlace(rect, inspector.left) : undefined;
    detach.current = attachColorPanel(
      stops[i].color,
      (c) => {
        const { fill: f, onChange: change } = latest.current;
        change({ ...f, stops: f.stops.map((s, k) => (k === i ? { ...s, color: c } : s)) }, false);
      },
      place,
      "Сложная заливка градиентом",
    );
  };

  return (
    <div className="adv-gradient">
      <div
        ref={bar}
        className="adv-gradient__bar"
        style={{ background: css(stops) }}
        aria-label={`${label}: полоса градиента`}
        onPointerDown={(e) => {
          if (e.target !== e.currentTarget) return;
          const next = addStop(stops, offsetAt(e.clientX));
          const added = next.find((s) => !stops.includes(s))!;
          select(next, added);
          onChange(withStops(next), true);
        }}
      >
        {stops.slice(0, -1).map((s, i) => {
          const next = stops[i + 1];
          const at = s.offset + (s.midpoint ?? 0.5) * (next.offset - s.offset);
          return (
            <span
              key={`mid-${i}`}
              className="adv-gradient__mid"
              role="slider"
              aria-label={`${label}: середина ${i + 1}`}
              aria-valuemin={0}
              aria-valuemax={100}
              aria-valuenow={Math.round((s.midpoint ?? 0.5) * 100)}
              style={{ left: `${Math.round(at * 1e5) / 1e3}%` }}
              onPointerDown={(e) => {
                e.stopPropagation();
                e.currentTarget.setPointerCapture?.(e.pointerId);
                midDrag.current = true;
              }}
              onPointerMove={(e) => {
                if (!midDrag.current || e.buttons !== 1) return;
                const len = next.offset - s.offset;
                if (len <= 0) return;
                onChange(withStops(moveMidpoint(stops, i, (offsetAt(e.clientX) - s.offset) / len)), false);
              }}
              onPointerUp={() => {
                if (!midDrag.current) return;
                midDrag.current = false;
                onChange(fill, true);
              }}
            />
          );
        })}
        {stops.map((s, i) => (
          <button
            key={i}
            className={`adv-gradient__stop ${i === index ? "adv-gradient__stop--on" : ""} ${i === index && tearing ? "adv-gradient__stop--tearing" : ""}`}
            style={{ left: `${s.offset * 100}%`, ["--stop" as string]: docColorCss(s.color) }}
            aria-label={`${label}: точка ${i + 1}`}
            onPointerDown={(e) => {
              e.currentTarget.setPointerCapture(e.pointerId);
              drag.current = { x: e.clientX, y: e.clientY, moved: false };
              setSelected(i);
            }}
            onPointerMove={(e) => {
              const d = drag.current;
              if (!d || e.buttons !== 1) return;
              if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) < CLICK_SLOP) return;
              d.moved = true;
              setTearing(stops.length > 2 && e.clientY - d.y > TEAR_OFF);
              const next = moveStop(stops, i, offsetAt(e.clientX));
              select(next, next.find((x) => !stops.includes(x)) ?? next[i]);
              onChange(withStops(next), false);
            }}
            onPointerUp={(e) => {
              const torn = drag.current?.moved && stops.length > 2 && e.clientY - drag.current.y > TEAR_OFF;
              setTearing(false);
              if (torn) remove(i);
              else if (drag.current?.moved) onChange(fill, true);
            }}
            onClick={(e) => {
              const moved = drag.current?.moved;
              drag.current = null;
              if (!moved) openColors(i, e.currentTarget);
            }}
            onKeyDown={(e) => {
              if (e.key !== "Delete" && e.key !== "Backspace") return;
              e.preventDefault();
              e.stopPropagation();
              remove(i);
            }}
          />
        ))}
      </div>
      <div className="adv-gradient__row">
        <Segmented
          label={`${label}: вид градиента`}
          value={fill.type === "radialGradient" ? "radial" : "linear"}
          options={[
            { value: "linear", label: "Линейный", icon: <GradientKindIcon /> },
            { value: "radial", label: "Радиальный", icon: <GradientKindIcon radial /> },
          ]}
          onChange={(v) => onChange(v === "radial" ? { type: "radialGradient", stops } : { type: "linearGradient", angle: 90, stops }, true)}
        />
        <button
          className="push-btn adv-gradient__reverse"
          aria-label={`${label}: обратить градиент`}
          title="Обратить цвета"
          onClick={() => onChange(withStops(reverseStops(stops)), true)}
        >
          <ReverseIcon />
        </button>
        {fill.type === "linearGradient" ? (
          <>
            <span className="adv-gradient__angle">
              <span className="insp-row__label">Угол:</span>
              <AngleKnob label={`${label}: угол`} angle={keynoteAngle(fill.angle)} onChange={(a) => onChange({ ...fill, angle: keynoteAngle(a) }, true)} />
            </span>
            <NumberField
              label={`${label}: угол градиента`}
              value={keynoteAngle(fill.angle)}
              min={0}
              max={359}
              step={1}
              suffix="°"
              width={76}
              onCommit={(a) => onChange({ ...fill, angle: keynoteAngle(a) }, true)}
            />
          </>
        ) : null}
      </div>
    </div>
  );
}
