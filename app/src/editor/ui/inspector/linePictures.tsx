// Рисунки пунктов «Концы» и вида обводки — свои, в духе списков Keynote.
// Наконечники строятся так же, как в отрисовке ядра (crates/render/src/geometry.rs).
import type { ReactElement } from "react";

import type { DashStyle } from "../../../bindings/DashStyle";
import type { LineEnd } from "../../../bindings/LineEnd";
import { LINE_ENDS } from "../../logic/lineEnds";
import type { PictureOption } from "./PictureSelect";

const END_LABELS: Record<LineEnd, string> = {
  none: "Нет",
  arrow: "Стрелка",
  circle: "Круг",
  diamond: "Ромб",
  openArrow: "Открытая стрелка",
  barbedArrow: "Стрелка с вырезом",
  square: "Квадрат",
  openSquare: "Пустой квадрат",
  openCircle: "Пустой круг",
  invertedArrow: "Обратная стрелка",
  bar: "Черта",
};

const W = 40;
const H = 12;
const LEN = 8;
const HALF = 4.8;
const R = 3.6;

/** Наконечник у левого конца отрезка; правый — то же зеркально. */
function headShape(end: LineEnd, tip: number): { d: string; open: boolean } | null {
  const y = H / 2;
  // a — внутрь линии от конца, b — вбок.
  const p = (a: number, b: number) => `${tip + a} ${y + b}`;
  switch (end) {
    case "none":
      return null;
    case "arrow":
      return { d: `M${p(0, 0)}L${p(LEN, HALF)}L${p(LEN, -HALF)}Z`, open: false };
    case "barbedArrow":
      return { d: `M${p(0, 0)}L${p(LEN, HALF)}L${p(LEN * 0.7, 0)}L${p(LEN, -HALF)}Z`, open: false };
    case "openArrow":
      return { d: `M${p(LEN, HALF)}L${p(0, 0)}L${p(LEN, -HALF)}`, open: true };
    case "invertedArrow":
      return { d: `M${p(0, HALF)}L${p(LEN, 0)}L${p(0, -HALF)}Z`, open: false };
    case "diamond":
      return { d: `M${p(-R, 0)}L${p(0, R)}L${p(R, 0)}L${p(0, -R)}Z`, open: false };
    case "square":
    case "openSquare":
      return { d: `M${p(-R, R)}L${p(R, R)}L${p(R, -R)}L${p(-R, -R)}Z`, open: end === "openSquare" };
    case "circle":
    case "openCircle":
      return { d: `M${p(-R, 0)}a${R} ${R} 0 1 0 ${2 * R} 0a${R} ${R} 0 1 0 ${-2 * R} 0`, open: end === "openCircle" };
    case "bar":
      return { d: `M${p(0, HALF)}L${p(0, -HALF)}`, open: true };
  }
}

export function LineEndPicture({ end, side }: { end: LineEnd; side: "start" | "end" }) {
  if (end === "none") return <span className="picture-select__text">Нет</span>;
  const head = headShape(end, 5)!;
  return (
    <svg className="line-picture" width={W} height={H} viewBox={`0 0 ${W} ${H}`} aria-hidden style={side === "end" ? { transform: "scaleX(-1)" } : undefined}>
      <path d={`M5 ${H / 2}H${W - 2}`} stroke="currentColor" strokeWidth="1.2" />
      <path d={head.d} fill={head.open ? "none" : "currentColor"} stroke="currentColor" strokeWidth={head.open ? 1.2 : 0} />
    </svg>
  );
}

/** Наконечник на конце линии в плитке «Стилей линии» своего стиля — цветом линии, как у Keynote. */
/** Наконечник на плитке «Стилей линии» у Keynote — около 11 px при штрихе 3 px: в 0,6 от рисунка меню (замер). */
const TILE_HEAD_SCALE = 0.6;

export function LineEndHead({ end, side }: { end: LineEnd; side: "start" | "end" }) {
  const head = headShape(end, R + 0.5);
  if (!head) return null;
  const w = LEN + R + 1;
  return (
    <svg className={`style-grid__head style-grid__head--${side}`} width={w * TILE_HEAD_SCALE} height={H * TILE_HEAD_SCALE} viewBox={`0 0 ${w} ${H}`} aria-hidden>
      <path d={head.d} fill={head.open ? "none" : "currentColor"} stroke="currentColor" strokeWidth={head.open ? 1.2 : 0} />
    </svg>
  );
}

export const lineEndOptions = (side: "start" | "end"): PictureOption<LineEnd>[] =>
  LINE_ENDS.map((end) => ({ value: end, label: END_LABELS[end], picture: <LineEndPicture end={end} side={side} /> }));

const DASH_LABELS: Record<DashStyle, string> = {
  solid: "Сплошная",
  dot: "Точки",
  dash: "Штрих",
  longDash: "Длинный штрих",
  roundDot: "Круглые точки",
  chalk: "Мел",
  brush: "Перьевая кисть",
  calligraphy: "Каллиграфия",
  dryBrush: "Сухая кисть",
  pen: "Перо",
};
/** Порядок списка Keynote: сплошная, частые точки, штрих, длинный штрих, круглые точки, затем кисти. */
const DASH_ORDER: DashStyle[] = ["solid", "dot", "dash", "longDash", "roundDot", "chalk", "brush", "calligraphy", "dryBrush", "pen"];
/** Шаг штрихов по замеру списка Keynote: квадраты 5 пт, штрих 10, длинный 30, круглые точки через 15. */
const DASH_ARRAY: Partial<Record<DashStyle, string>> = { dot: "5 5", dash: "10 10", longDash: "30 30", roundDot: "0 15" };

/** Рисунок 55×10 пт, как образцы в списке Keynote. */
const PW = 55;
const PH = 10;

/** Шум для рваного края: одинаковый при каждом показе. */
function jitter(i: number, seed: number): number {
  const v = Math.sin(i * 12.9898 + seed * 78.233) * 43758.5453;
  return v - Math.floor(v);
}

/** Полоса от x0 до x1 между top и bottom с рваными краями (размах amp, шаг step). */
function ragged(x0: number, x1: number, top: number, bottom: number, amp: number, step: number, seed: number): string {
  const up: string[] = [];
  const down: string[] = [];
  for (let x = x0, i = 0; x <= x1 + 0.01; x += step, i++) {
    up.push(`${x.toFixed(1)} ${(top + (jitter(i, seed) - 0.5) * amp).toFixed(2)}`);
    down.push(`${x.toFixed(1)} ${(bottom + (jitter(i, seed + 7) - 0.5) * amp).toFixed(2)}`);
  }
  return `M${up.join("L")}L${down.reverse().join("L")}Z`;
}

/** Перо: плавная лента, толще на концах, без изломов. Половина толщины по замеру образца Keynote:
 *  у концов около 4,7 пт, в середине около 3,1 пт, с лёгкой волной. */
function penRibbon(): string {
  const x0 = 0.5;
  const x1 = 54.5;
  const cap = 4.5;
  const half = (x: number) => {
    const bulge = (c: number) => 1.75 * Math.exp(-(((x - c) / 3.6) ** 2));
    const end = Math.min(x - x0, x1 - x);
    const round = end < cap ? Math.sqrt(1 - ((cap - end) / cap) ** 2) : 1;
    return (3.1 + bulge(5.5) + bulge(49.5) + 0.25 * Math.sin(x * 0.55)) * round;
  };
  const top: string[] = [];
  const bottom: string[] = [];
  for (let x = x0; x <= x1 + 0.001; x += 0.5) {
    const h = half(x);
    top.push(`${x.toFixed(1)} ${(5 - h).toFixed(2)}`);
    bottom.push(`${x.toFixed(1)} ${(5 + h).toFixed(2)}`);
  }
  return `M${top.join("L")}L${bottom.reverse().join("L")}Z`;
}

/** Круглая светлая крапина радиуса r в точке (x, y): дырка в заливке evenodd. */
function speck(x: number, y: number, r: number): string {
  const R = r.toFixed(2);
  return `M${(x - r).toFixed(2)} ${y.toFixed(2)}a${R} ${R} 0 1 0 ${(2 * r).toFixed(2)} 0a${R} ${R} 0 1 0 ${(-2 * r).toFixed(2)} 0Z`;
}

/** Сухая кисть: тёмный плотный мазок около 4,5 пт с грубым рваным краем, ступенькой сверху,
 *  светлым зерном и продольными просветами справа; у края — тёмная пыль. */
function dryBrushStroke(): string[] {
  const up: string[] = [];
  const down: string[] = [];
  for (let x = 1, i = 0; x <= 53.6; x += 1.6, i++) {
    const right = Math.max(0, (x - 42) / 11.5);
    const left = Math.max(0, 3 - x) * 0.6;
    // Слева мазок выше, на 10 пт верх ступенькой опускается.
    const step = x < 10 ? -0.5 : 0;
    up.push(`${x.toFixed(1)} ${(2.9 + step + left + right * 1.4 + (jitter(i, 31) - 0.5) * 0.7).toFixed(2)}`);
    down.push(`${x.toFixed(1)} ${(7.1 - left - right * 1.2 + (jitter(i, 32) - 0.5) * 0.7).toFixed(2)}`);
  }
  // Зерно: светлые крапины внутри и на краю — у края они рвут контур в крошку.
  const grain: string[] = [];
  for (let i = 0; i < 70; i++) grain.push(speck(2 + jitter(i, 33) * 49, 2.9 + jitter(i, 34) * 4.2, 0.1 + jitter(i, 35) * 0.17));
  // Крупные выщербины по краю: грубое зерно сухой кисти.
  for (let i = 0; i < 50; i++) {
    const x = 2 + jitter(i, 43) * 48;
    const edge = jitter(i, 44) < 0.5 ? 2.9 + (x < 10 ? -0.5 : 0) + Math.max(0, (x - 42) / 11.5) * 1.4 : 7.1 - Math.max(0, (x - 42) / 11.5) * 1.2;
    grain.push(speck(x, edge + (jitter(i, 45) - 0.5) * 0.5, 0.2 + jitter(i, 46) * 0.15));
  }
  // Справа сухие продольные просветы: кисть там тянется прядями.
  const streaks: string[] = [];
  for (let i = 0; i < 9; i++) {
    const x = 27 + jitter(i, 40) * 20;
    const y = 3.6 + jitter(i, 41) * 2.8;
    const len = 2.5 + jitter(i, 42) * 3;
    streaks.push(`M${x.toFixed(1)} ${y.toFixed(2)}L${(x + len / 2).toFixed(1)} ${(y - 0.17).toFixed(2)}L${(x + len).toFixed(1)} ${y.toFixed(2)}L${(x + len / 2).toFixed(1)} ${(y + 0.17).toFixed(2)}Z`);
  }
  const body = `M${up.join("L")}L${down.reverse().join("L")}Z` + grain.join("") + streaks.join("");
  // Пыль у края: тёмные крупинки вплотную над и под мазком.
  const dust: string[] = [];
  for (let i = 0; i < 28; i++) {
    const x = 2 + jitter(i, 36) * 46;
    const y = jitter(i, 37) < 0.5 ? 2.1 + jitter(i, 38) * 0.5 : 7.4 + jitter(i, 38) * 0.5;
    dust.push(speck(x, y, 0.12 + jitter(i, 39) * 0.13));
  }
  return [body, dust.join("")];
}

/** Перьевая кисть: плотное тело со скруглённым левым концом, справа — рваный хвост из щетинок,
 *  которые кончаются вразнобой. */
const BRUSH_BODY = "M5 0.9C2 0.9 0.5 2.7 0.5 5C0.5 7.3 2 9.1 5 9.1L20 8.9C32 8.7 40 8.3 45 7.6L47.5 5.5L45 2.4C40 1.7 32 1.2 20 1Z";
function brushBristles(): string[] {
  const bristles: [number, number, number, number, number][] = [
    // начало, кончик, высота у начала, высота у кончика, толщина
    [41, 50.5, 2.3, 2.9, 0.8],
    [42, 54.5, 3.2, 3.8, 0.9],
    [43, 52.5, 4.1, 4.5, 0.8],
    [42, 55, 5, 5.2, 0.9],
    [43, 53, 5.9, 5.9, 0.8],
    [41, 51.5, 6.8, 6.5, 0.9],
    [40, 48.5, 7.6, 7.2, 0.8],
    [44, 49, 1.9, 2.2, 0.4],
  ];
  return bristles.map(([x0, x1, y0, y1, w]) => {
    const xm = x0 + (x1 - x0) * 0.7;
    const ym = y0 + (y1 - y0) * 0.7;
    return `M${x0} ${y0 - w / 2}L${xm.toFixed(2)} ${(ym - w * 0.35).toFixed(2)}L${x1} ${y1}L${xm.toFixed(2)} ${(ym + w * 0.35).toFixed(2)}L${x0} ${y0 + w / 2}Z`;
  });
}

/** Мел: рваная полоса с частыми мелкими круглыми светлыми крапинами зерна (дырки при заливке evenodd). */
function chalkGrain(specks = 220): string {
  const holes: string[] = [];
  for (let i = 0; i < specks; i++) {
    const x = 1.5 + jitter(i, 21) * 52;
    const y = 1.9 + jitter(i, 22) * 6.2;
    const r = 0.22 + jitter(i, 23) * 0.3;
    holes.push(speck(x, y, r));
  }
  return ragged(0.5, 54.5, 1.4, 8.6, 1.6, 0.9, 1) + holes.join("");
}

/** Рисунки кистей в списке: свои, по виду мазков Keynote — тёмные, около 9 пт высотой. */
const BRUSH_PICTURES: Partial<Record<DashStyle, ReactElement>> = {
  chalk: <path d={chalkGrain()} fill="currentColor" fillRule="evenodd" />,
  brush: (
    <g fill="currentColor">
      {[BRUSH_BODY, ...brushBristles()].map((d) => (
        <path key={d} d={d} />
      ))}
    </g>
  ),
  calligraphy: <path d="M1 6.8L3.8 3.2H54L51.2 6.8Z" fill="currentColor" />,
  dryBrush: (
    <g fill="currentColor">
      {dryBrushStroke().map((d, i) => (
        <path key={d} d={d} fillRule={i === 0 ? "evenodd" : undefined} />
      ))}
    </g>
  ),
  pen: <path d={penRibbon()} fill="currentColor" />,
};

export function DashPicture({ dash }: { dash: DashStyle }) {
  const round = dash === "roundDot";
  return (
    <svg className="line-picture line-picture--dash" width={PW} height={PH} viewBox={`0 0 ${PW} ${PH}`} aria-hidden>
      {BRUSH_PICTURES[dash] ?? (
        <path d={round ? `M2.5 5H${PW}` : `M0 5H${PW}`} stroke="currentColor" strokeWidth="5" strokeDasharray={DASH_ARRAY[dash]} strokeLinecap={round ? "round" : undefined} shapeRendering={round ? undefined : "crispEdges"} />
      )}
    </svg>
  );
}

export const dashOptions: PictureOption<DashStyle>[] = DASH_ORDER.map((dash) => ({ value: dash, label: DASH_LABELS[dash], picture: <DashPicture dash={dash} /> }));

/** Высота полосы кисти в плитке «Стили линии» и шаг круглых точек (замер Keynote 1.12, белая тема). */
const TILE_BRUSH_HEIGHT = 4;
const TILE_DOT = 3;
const TILE_DOT_STEP = 9;
/** Пять точек посередине линии плитки, как у Keynote. */
const TILE_DOTS = 5;
const TILE_DOTS_WIDTH = (TILE_DOTS - 1) * TILE_DOT_STEP + TILE_DOT;

/** Есть ли у вида линии свой рисунок в плитке стиля (кисти и круглые точки); остальные — чертой. */
/** Мел в плитке: полоса сжата по высоте, поэтому крапин меньше — иначе она рвётся в зубцы (замер Keynote k28: около 3 пт сплошной краски). */
const TILE_CHALK_HEIGHT = 4.6;
const TILE_CHALK = <path d={chalkGrain(70)} fill="currentColor" fillRule="evenodd" />;

export const hasTileDashPicture = (dash: DashStyle | undefined): boolean => !!dash && (dash === "roundDot" || dash in BRUSH_PICTURES);

/** Линия плитки «Стили линии» для кистей и круглых точек: во всю длину линии плитки. */
export function TileDashPicture({ dash }: { dash: DashStyle }) {
  if (dash === "roundDot") {
    return (
      <svg className="style-grid__brush style-grid__brush--dots" width={TILE_DOTS_WIDTH} height={TILE_DOT} aria-hidden>
        {/* Линия на полпункта длиннее последней точки: точку нулевой длины на самом конце WebKit не рисует. */}
        <path d={`M${TILE_DOT / 2} ${TILE_DOT / 2}H${TILE_DOTS_WIDTH - TILE_DOT / 2 + 0.5}`} stroke="currentColor" strokeWidth={TILE_DOT} strokeDasharray={`0 ${TILE_DOT_STEP}`} strokeLinecap="round" />
      </svg>
    );
  }
  return (
    <svg className="style-grid__brush" width="100%" height={dash === "chalk" ? TILE_CHALK_HEIGHT : TILE_BRUSH_HEIGHT} viewBox={`0 0 ${PW} ${PH}`} preserveAspectRatio="none" aria-hidden>
      {dash === "chalk" ? TILE_CHALK : BRUSH_PICTURES[dash]}
    </svg>
  );
}
