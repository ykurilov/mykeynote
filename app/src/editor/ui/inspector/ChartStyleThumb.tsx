// Миниатюры «Стилей диаграммы»: у каждого вида свой рисунок, как плитки Keynote (замер s42 и набор
// keynote-ref). Свои рисунки по замерам: координаты — в четвертях пункта, размер плитки — как у Keynote.
import type { ReactElement } from "react";
import type { ChartKind } from "../../../bindings/ChartKind";
import { docColorCss } from "../../logic/docColor";

type Box = [x: number, y: number, w: number, h: number];

const AXIS = "#8a8a8a";

/** Сектора круговой от 12 часов по часовой, в градусах (замер s42). */
const PIE_DEGREES = [125, 108, 38, 35, 30, 24];

function pieBody(c: (i: number) => string, hole: number) {
  const [cx, cy, r] = [116, 116, 115];
  let angle = -90;
  const at = (rad: number, deg: number) => `${cx + rad * Math.cos((deg * Math.PI) / 180)} ${cy + rad * Math.sin((deg * Math.PI) / 180)}`;
  return PIE_DEGREES.map((sweep, i) => {
    const start = angle;
    angle += sweep;
    const large = sweep > 180 ? 1 : 0;
    const d = hole
      ? `M${at(r, start)}A${r} ${r} 0 ${large} 1 ${at(r, angle)}L${at(hole, angle)}A${hole} ${hole} 0 ${large} 0 ${at(hole, start)}Z`
      : `M${cx} ${cy}L${at(r, start)}A${r} ${r} 0 ${large} 1 ${at(r, angle)}Z`;
    return <path key={i} d={d} fill={c(i)} />;
  });
}

const plus = (x: number, y: number, color: string, key: string) => <path key={key} d={`M${x - 15} ${y}H${x + 15}M${x} ${y - 15}V${y + 15}`} stroke={color} strokeWidth={7} />;

/** Рисунок и его рамка (в четвертях пункта) для вида диаграммы. */
function art(kind: ChartKind, c: (i: number) => string): { box: Box; body: ReactElement[] } {
  const axis = (d: string) => <path key="axis" d={d} fill="none" stroke={AXIS} strokeWidth={4} />;
  switch (kind) {
    case "line":
      return {
        box: [34, 18, 238, 218],
        body: [
          axis("M38 22V232H270"),
          <path key="b" d="M38 55L85 108L130 82L222 200L268 130" fill="none" stroke={c(1)} strokeWidth={10} strokeLinejoin="round" />,
          <path key="a" d="M38 198L85 148L130 160L175 68L222 118L268 55" fill="none" stroke={c(0)} strokeWidth={10} strokeLinejoin="round" />,
        ],
      };
    case "area":
    case "stackedArea":
      return {
        box: [0, 0, 252, 212],
        body: [
          <path key="b" d="M0 210L60 47L123 110L153 110L250 210Z" fill={c(1)} />,
          <path key="a" d="M0 210L60 110L123 140L250 4L250 210Z" fill={c(0)} />,
        ],
      };
    case "bar":
    case "stackedBar":
      return {
        box: [0, 0, 264, 200],
        body: [106, 156, 210, 262].map((w, i) => (
          <g key={i}>
            <rect x={0} y={i * 52.5} width={w} height={42} rx={2} fill={c(kind === "stackedBar" ? 1 : i)} />
            {kind === "stackedBar" && <rect x={0} y={i * 52.5} width={w * 0.45} height={42} rx={2} fill={c(0)} />}
          </g>
        )),
      };
    case "pie":
      return { box: [0, 0, 232, 232], body: pieBody(c, 0) };
    case "donut":
      return { box: [0, 0, 232, 232], body: pieBody(c, 62) };
    case "scatter":
      return {
        box: [30, 18, 238, 218],
        body: [
          axis("M35 22V232H265"),
          ...[[40, 210], [78, 163], [95, 97], [117, 63], [182, 92], [228, 47]].map(([x, y], i) => plus(x, y, c(1), `b${i}`)),
          ...[[57, 190], [72, 143], [140, 103], [197, 70], [220, 80], [240, 55]].map(([x, y], i) => plus(x, y, c(0), `a${i}`)),
        ],
      };
    case "bubble":
      return {
        box: [0, 0, 250, 216],
        body: [
          axis("M4 4V212H246"),
          ...[[208, 46, 20], [193, 140, 31], [86, 116, 18], [166, 56, 11], [41, 132, 5]].map(([x, y, r], i) => <circle key={`a${i}`} cx={x} cy={y} r={r} fill={c(0)} />),
          ...[[86, 49, 10], [136, 82, 31], [196, 35, 20], [125, 165, 19], [48, 152, 5]].map(([x, y, r], i) => <circle key={`b${i}`} cx={x} cy={y} r={r} fill={c(1)} />),
        ],
      };
    case "mixed":
    case "twoAxis":
      return {
        box: [0, 0, 230, 216],
        body: [
          ...(kind === "twoAxis" ? [axis("M2 4V214H228V4")] : []),
          ...[[12, 129], [66, 86], [124, 46], [181, 4]].map(([x, y], i) => <rect key={i} x={x} y={y} width={42} height={214 - y} fill={c(1)} />),
          <path key="l" d="M34 183L88 148L146 54L202 39" fill="none" stroke={c(0)} strokeWidth={10} strokeLinejoin="round" />,
        ],
      };
    default:
      // Столбцы (обычные и с накоплением): четыре растущих столбика без подложки, как у Keynote.
      return {
        box: [0, 0, 252, 208],
        body: [0.38, 0.6, 0.8, 1].map((h, i) => (
          <g key={i}>
            <rect x={i * 66} y={208 - h * 208} width={54} height={h * 208} fill={c(kind === "stackedColumn" ? 1 : i)} />
            {kind === "stackedColumn" && <rect x={i * 66} y={208 - h * 104} width={54} height={h * 104} fill={c(0)} />}
          </g>
        )),
      };
  }
}

/** Миниатюра стиля для вида `kind` в цветах набора `colors`. */
export function ChartStyleThumb({ kind, colors }: { kind: ChartKind; colors: string[] }) {
  const c = (i: number) => docColorCss(colors[i % Math.max(colors.length, 1)] ?? "#888888");
  const { box, body } = art(kind, c);
  return (
    <svg className="chart-style-thumb" width={box[2] / 4} height={box[3] / 4} viewBox={box.join(" ")} overflow="visible" aria-hidden>
      {body}
    </svg>
  );
}
