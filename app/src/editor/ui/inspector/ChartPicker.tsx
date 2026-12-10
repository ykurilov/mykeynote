// Окно «Диаграмма» на панели инструментов: вкладки «2D», «3D», «Интерактивные»
// как у Keynote (у нас пока только «2D») и плитки плоских видов; стрелки и точки листают
// страницы цветов — первые стили диаграммы темы, как у Keynote.
import type { ChartKind } from "../../../bindings/ChartKind";
import type { Color } from "../../../bindings/Color";
import { useState } from "react";
import { CHART_STYLES_PER_PAGE, chartStyles } from "../../logic/chart";
import { docColorCss } from "../../logic/docColor";

/** Места 2D-страницы Keynote по порядку (две колонки); `null` — вида у нас ещё нет, плитка неактивна. */
const KEYNOTE_2D: readonly { kind: ChartKind | null; art: Art; label: string }[] = [
  { kind: "column", art: "column", label: "Столбцы" },
  { kind: "stackedColumn", art: "stackedColumn", label: "Столбцы с накоплением" },
  { kind: "bar", art: "bar", label: "Полосы" },
  { kind: "stackedBar", art: "stackedBar", label: "Полосы с накоплением" },
  { kind: "area", art: "area", label: "Области" },
  { kind: "stackedArea", art: "stackedArea", label: "Области с накоплением" },
  { kind: "pie", art: "pie", label: "Круговая" },
  { kind: "donut", art: "donut", label: "Кольцевая" },
  { kind: null, art: "radar", label: "Лепестковая" },
  { kind: "line", art: "line", label: "Линии" },
  { kind: "mixed", art: "mixed", label: "Смешанная" },
  { kind: "twoAxis", art: "twoAxis", label: "Двухосная" },
  { kind: "scatter", art: "scatter", label: "Рассеивания" },
  { kind: "bubble", art: "bubble", label: "Пузырьковая" },
];

/** Страниц у окна, как у Keynote: каждая — те же виды в цветах одного из первых стилей диаграммы темы. */
export const CHART_PICKER_PAGES = CHART_STYLES_PER_PAGE;

const pageArrow = (back: boolean) => (
  <svg width="8" height="15" viewBox="0 0 8 15" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={back ? "M7.2 0.8 0.8 7.5l6.4 6.7" : "M0.8 0.8l6.4 6.7-6.4 6.7"} />
  </svg>
);

/** `onPick(kind, colors)`: `colors` — цвета стиля страницы, на первой странице `undefined` (цвета темы). */
export function ChartPicker({ accents, onPick }: { accents: readonly Color[]; onPick: (kind: ChartKind, colors?: readonly Color[]) => void }) {
  const [page, setPage] = useState(0);
  const styles = chartStyles(accents).slice(0, CHART_PICKER_PAGES);
  const colors = styles[page] ?? accents;
  const turn = (step: number) => setPage((p) => (p + step + CHART_PICKER_PAGES) % CHART_PICKER_PAGES);
  return (
    <>
      <div className="chart-picker__tabs" role="tablist">
        <button role="tab" aria-selected className="chart-picker__tab chart-picker__tab--on">2D</button>
        <button role="tab" aria-selected={false} className="chart-picker__tab" disabled>3D</button>
        <button role="tab" aria-selected={false} aria-label="Интерактивные" className="chart-picker__tab" disabled>Интерактивн.</button>
      </div>
      <button className="chart-picker__page chart-picker__page--back" aria-label="Предыдущие цвета" onClick={() => turn(-1)}>
        {pageArrow(true)}
      </button>
      <button className="chart-picker__page chart-picker__page--next" aria-label="Следующие цвета" onClick={() => turn(1)}>
        {pageArrow(false)}
      </button>
      <div className="chart-picker__grid" role="group" aria-label="Виды диаграмм">
        {KEYNOTE_2D.map((k) => (
          <button
            key={k.art}
            className="chart-picker__item"
            title={k.kind ? k.label : `${k.label} — пока нет`}
            aria-label={k.label}
            aria-disabled={!k.kind}
            onClick={() => k.kind && onPick(k.kind, page === 0 ? undefined : colors)}
          >
            <ChartThumb art={k.art} colors={colors} />
          </button>
        ))}
      </div>
      <div className="chart-picker__dots" aria-hidden>
        {styles.map((_, i) => (
          <span key={i} className={`chart-picker__dot${i === page ? " chart-picker__dot--on" : ""}`} />
        ))}
      </div>
    </>
  );
}

type Art = "column" | "stackedColumn" | "bar" | "stackedBar" | "area" | "stackedArea" | "pie" | "donut" | "radar" | "line" | "mixed" | "twoAxis" | "scatter" | "bubble";

/** Тень рядов у линейных, точечных и смешанных значков, как на кадре Keynote. */
const SHADOW_ID = "chart-thumb-shadow";
const SHADOW = `url(#${SHADOW_ID})`;
/** Крестик точечной диаграммы: 7,5 pt поперёк, как у Keynote. */
const cross = (x: number, y: number) => `M${x - 3.75} ${y}H${x + 3.75}M${x} ${y - 3.75}V${y + 3.75}`;

/** Плитка вида 82×53, как у Keynote: свои рисунки в первых акцентах темы. */
export function ChartThumb({ art, colors }: { art: Art; colors: readonly Color[] }) {
  const c = (i: number) => docColorCss(colors[i % Math.max(colors.length, 1)] ?? "#888888");
  const axis = "#7f7f7f";
  // Замер кадра Keynote (окно «Диаграмма», страница 1): размеры в точках плитки, у рядов тень.
  const cols = [17.5, 26, 35, 43.5];
  const colLow = [9, 13, 17.5, 22];
  const colX = (i: number) => 6 + [0, 17.5, 35.5, 53.5][i];
  const rows = [28.5, 43, 57.5, 71.5];
  const rowLow = [14.5, 21.5, 28.5, 36];
  const rowY = (i: number) => 3 + [0, 11, 22, 32.5][i];
  let body;
  switch (art) {
    case "column":
      body = cols.map((v, i) => <rect key={i} x={colX(i)} y={47.5 - v} width={14.5} height={v} rx={0.5} fill={c(i)} filter={SHADOW} />);
      break;
    case "stackedColumn":
      body = cols.map((v, i) => (
        <g key={i} filter={SHADOW}>
          <rect x={colX(i)} y={47.5 - v} width={14.5} height={v - colLow[i]} fill={c(1)} />
          <rect x={colX(i)} y={47.5 - colLow[i]} width={14.5} height={colLow[i]} fill={c(0)} />
        </g>
      ));
      break;
    case "bar":
      body = rows.map((v, i) => <rect key={i} x={4.5} y={rowY(i)} width={v} height={8.75} rx={0.5} fill={c(i)} filter={SHADOW} />);
      break;
    case "stackedBar":
      body = rows.map((v, i) => (
        <g key={i} filter={SHADOW}>
          <rect x={4.5} y={rowY(i)} width={v} height={8.75} fill={c(1)} />
          <rect x={4.5} y={rowY(i)} width={rowLow[i]} height={8.75} fill={c(0)} />
        </g>
      ));
      break;
    case "area":
      body = [
        <path key={0} d="M6 45L24 12L39 24L75 24.5L75 45Z" fill={c(1)} filter={SHADOW} />,
        <path key={1} d="M6 45L24 25L39 31L75 3.5L75 45Z" fill={c(0)} filter={SHADOW} />,
      ];
      break;
    case "stackedArea":
      body = [
        <path key={0} d="M6 45L19.5 16.3L39 25.5L75 4.5L75 45Z" fill={c(1)} filter={SHADOW} />,
        <path key={1} d="M6 45L19.5 30L39 33L75 12L75 45Z" fill={c(0)} />,
      ];
      break;
    case "pie":
    case "donut": {
      const shares = [35.2, 29.6, 10.4, 10, 8.1, 6.7];
      const total = shares.reduce((m, v) => m + v, 0);
      const r = 23;
      const hole = art === "donut" ? 13.5 : 0;
      let angle = -Math.PI / 2;
      body = shares.map((v, i) => {
        const start = angle;
        angle += (v / total) * Math.PI * 2;
        const p = (rad: number, t: number) => `${40 + rad * Math.cos(t)} ${27 + rad * Math.sin(t)}`;
        const large = angle - start > Math.PI ? 1 : 0;
        const d = hole
          ? `M${p(r, start)}A${r} ${r} 0 ${large} 1 ${p(r, angle)}L${p(hole, angle)}A${hole} ${hole} 0 ${large} 0 ${p(hole, start)}Z`
          : `M40 27L${p(r, start)}A${r} ${r} 0 ${large} 1 ${p(r, angle)}Z`;
        return <path key={i} d={d} fill={c(i)} />;
      });
      body = [<g key="p" filter={SHADOW}>{body}</g>];
      break;
    }
    case "radar": {
      const pt = (k: number, rad: number) => `${40 + rad * Math.sin((k * 2 * Math.PI) / 5)} ${30 - rad * Math.cos((k * 2 * Math.PI) / 5)}`;
      const poly = (rs: number[]) => rs.map((rad, k) => `${k ? "L" : "M"}${pt(k, rad)}`).join("") + "Z";
      // По кадру Keynote: спицы из середины, ряды контуром с бледной заливкой и тенью.
      body = [
        <path key={0} className="chart-thumb__web chart-thumb__axis" d={poly([25, 25, 25, 25, 25])} fill="none" stroke={axis} strokeWidth={1.5} filter={SHADOW} />,
        <path key={1} d={[0, 1, 2, 3, 4].map((k) => `M40 30L${pt(k, 25)}`).join("")} className="chart-thumb__axis" stroke={axis} strokeWidth={0.6} />,
        <path key={2} d={poly([20, 11.25, 18.5, 10, 17.5])} fill={c(1)} fillOpacity={0.15} stroke={c(1)} strokeWidth={2} strokeLinejoin="round" filter={SHADOW} />,
        <path key={3} d={poly([10, 19.5, 9.25, 20.5, 11.25])} fill={c(0)} fillOpacity={0.15} stroke={c(0)} strokeWidth={2} strokeLinejoin="round" filter={SHADOW} />,
      ];
      break;
    }
    case "line":
      // Замер кадра Keynote: ряды от оси до края, с тенью.
      body = [
        <path key={0} d="M9.2 5V48.5H72.8" fill="none" className="chart-thumb__axis" stroke={axis} strokeWidth={1.2} />,
        <path key={1} d="M9.2 12.1L21.7 23.4L34.2 17.5L59.2 41.2L71.7 28.1" fill="none" stroke={c(1)} strokeWidth={2} filter={SHADOW} />,
        <path key={2} d="M9.2 41L21.7 31.2L34.2 34.4L46.7 14.4L59.2 25.6L71.7 12.1" fill="none" stroke={c(0)} strokeWidth={2} filter={SHADOW} />,
      ];
      break;
    case "mixed":
    case "twoAxis":
      body = [
        ...(art === "twoAxis" ? [<path key="a" d="M9.2 4.5V45.5H72.2V4.5" fill="none" className="chart-thumb__axis" stroke={axis} strokeWidth={1.2} />] : []),
        <g key="g" transform={`translate(${art === "twoAxis" ? 2.5 : 0} 0)`}>
          {[16, 24.4, 32.4, 40.5].map((v, i) => (
            <rect key={i} x={[8.9, 23.3, 39.3, 54.8][i]} y={44.5 - v} width={11.25} height={v} rx={0.5} fill={c(1)} filter={SHADOW} />
          ))}
          <path d="M14.5 39L28.9 32.7L45.1 13.6L60.5 11.1" fill="none" stroke={c(0)} strokeWidth={2} filter={SHADOW} />
        </g>,
      ];
      break;
    case "scatter":
      body = [
        <path key={0} d="M9.2 0.4V39.8H72.8" fill="none" className="chart-thumb__axis" stroke={axis} strokeWidth={1.2} />,
        ...[[15.2, 32.5], [19.6, 23.5], [38.1, 16], [54.4, 9.2], [60.2, 11.6], [65.9, 7.5]].map(([x, y], i) => (
          <path key={`b${i}`} d={cross(x, y)} stroke={c(0)} strokeWidth={2} filter={SHADOW} />
        )),
        ...[[11.1, 36], [21.2, 27.3], [25.6, 14.5], [32.2, 8.2], [49.6, 13.5], [61.5, 5.4]].map(([x, y], i) => (
          <path key={`a${i}`} d={cross(x, y)} stroke={c(1)} strokeWidth={2} filter={SHADOW} />
        )),
      ];
      break;
    case "bubble":
      body = [
        <path key={0} d="M9.2 0.4V39.8H72.8" fill="none" className="chart-thumb__axis" stroke={axis} strokeWidth={1.2} />,
        ...[[19.6, 23.6, 1.4], [31.3, 20.9, 4.1], [53.8, 9.4, 2.6], [65.1, 7.3, 4.75], [62.3, 25.4, 7]].map(([x, y, r], i) => (
          <circle key={`b${i}`} cx={x} cy={y} r={r} fill={c(0)} filter={SHADOW} />
        )),
        ...[[32, 8.3, 2.25], [45.2, 13.9, 7], [61.7, 5.6, 4.6], [42.6, 29.8, 4.25], [21.1, 27.5, 1.25]].map(([x, y, r], i) => (
          <circle key={`a${i}`} cx={x} cy={y} r={r} fill={c(1)} filter={SHADOW} />
        )),
      ];
      break;
  }
  return (
    <svg className="chart-thumb" viewBox="0 0 82 53" width={82} height={53} aria-hidden>
      <defs>
        <filter id={SHADOW_ID} x="-20%" y="-20%" width="140%" height="140%">
          <feDropShadow dx={0.2} dy={0.6} stdDeviation={0.5} floodOpacity={0.35} />
        </filter>
      </defs>
      {body}
    </svg>
  );
}
