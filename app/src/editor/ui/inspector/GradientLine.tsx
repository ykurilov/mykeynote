// «Заливка градиентом», как у Keynote: два цвета столбиком, изогнутая стрелка обмена,
// «Угол:» с круглой ручкой, справа — ↓ → и поле угла. Общий ряд для фона слайда, фигур и текста.
import type { Fill } from "../../../bindings/Fill";
import { keynoteAngle } from "../../logic/gradientAngle";
import { ColorWell, NumberField } from "../controls";
import { AngleKnob } from "./AngleKnob";
import { ArrowDownIcon, ArrowRightIcon, SwapColorsIcon } from "./gradientIcons";

type LinearFill = Extract<Fill, { type: "linearGradient" }>;

export function GradientLine({ fill, label, onChange }: { fill: LinearFill; label: string; onChange: (f: Fill, final: boolean) => void }) {
  const setAngle = (a: number) => onChange({ ...fill, angle: keynoteAngle(a) }, true);
  return (
    <div className="gradient-line">
      <span className="gradient-line__colors">
        {fill.stops.map((s, i) => (
          <ColorWell
            key={i}
            label={`${label}: цвет ${i + 1}`}
            value={s.color}
            onChange={(c) => onChange({ ...fill, stops: fill.stops.map((x, j) => (j === i ? { ...x, color: c } : x)) }, false)}
          />
        ))}
      </span>
      <button
        className="gradient-line__swap"
        aria-label={`${label}: обмен цветами`}
        title="Поменять цвета местами"
        onClick={() => onChange({ ...fill, stops: fill.stops.map((x, i, all) => ({ ...x, color: all[all.length - 1 - i].color })) }, true)}
      >
        <SwapColorsIcon />
      </button>
      <span className="gradient-line__angle">
        <span className="insp-row__label">Угол:</span>
        <AngleKnob label={`${label}: угол`} angle={keynoteAngle(fill.angle)} onChange={setAngle} />
      </span>
      <span className="gradient-line__direction">
        <span className="gradient-line__presets">
          <button aria-label={`${label}: сверху вниз`} title="Сверху вниз" onClick={() => setAngle(270)}>
            <ArrowDownIcon />
          </button>
          <button aria-label={`${label}: слева направо`} title="Слева направо" onClick={() => setAngle(0)}>
            <ArrowRightIcon />
          </button>
        </span>
        <NumberField label={`${label}: угол градиента`} value={keynoteAngle(fill.angle)} suffix="°" min={0} max={359} step={1} width={50} stepper={false} onCommit={setAngle} />
      </span>
    </div>
  );
}
