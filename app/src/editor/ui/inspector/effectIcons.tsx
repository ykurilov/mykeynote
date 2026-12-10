import { useId, type ReactNode } from "react";
import type { TransitionEffect } from "../../../bindings/TransitionEffect";
import type { BuildKind } from "../../logic/buildOrder";

type TransitionKind = TransitionEffect["type"];

/** Синий значков Keynote: заливка сверху вниз и тёмная рамка (снимки KI, 38 pt). */
const BLUE_TOP = "#70bff6";
const BLUE_BOTTOM = "#57a5f8";
const BLUE_EDGE = "#4f8fd3";
/** Контур у значков Keynote тонкий: полпикселя на 38 pt. */
const LINE = 0.5;

type Draw = (id: string) => ReactNode;

function blueFill(id: string) {
  return (
    <linearGradient id={`${id}-blue`} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor={BLUE_TOP} />
      <stop offset="1" stopColor={BLUE_BOTTOM} />
    </linearGradient>
  );
}

/** Четырёхлучевая искра с длинными тонкими лучами, наклонённая как у Keynote. */
function star(x: number, y: number, r: number, fill: string) {
  const w = r * 0.09;
  return (
    <g transform={`translate(${x} ${y}) rotate(-25)`} fill={fill}>
      <path d={`M${-r} 0 L${-w} ${-w} L0 ${-r * 0.75} L${w} ${-w} L${r} 0 L${w} ${w} L0 ${r * 0.75} L${-w} ${w} Z`} />
    </g>
  );
}

/** Стрелка-шеврон длиной 11·size с остриём в (x, y); angle 0 — остриём вверх. */
function arrow(x: number, y: number, angle: number, size = 1) {
  return <path transform={`translate(${x} ${y}) rotate(${angle}) scale(${size})`} d="M0 0 L5.5 5.5 L3.5 7.5 L1.4 5.4 V11 H-1.4 V5.4 L-3.5 7.5 L-5.5 5.5 Z" />;
}

/** Точки облака «Сверкания»: постоянный псевдослучайный разброс, гуще к краю (как на снимке KJ). */
const SPARKLE_DOTS: { x: number; y: number; r: number }[] = (() => {
  let seed = 7;
  const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
  return Array.from({ length: 420 }, () => {
    const a = rnd() * Math.PI * 2;
    const edge = 17 + 0.8 * Math.sin(5 * a + 1) + 0.6 * Math.sin(9 * a + 2.3);
    const d = edge * Math.pow(rnd(), 0.35);
    return { x: 19 + d * Math.cos(a), y: 19 + d * Math.sin(a), r: 0.35 + rnd() * 0.4 };
  });
})();

/** Спираль «Кручения и масштабирования»: полтора оборота внутрь, от «десяти часов» до стрелки справа. */
const SPIRAL = "M5.14 11.00 L6.51 9.13 L8.15 7.50 L10.03 6.15 L12.09 5.10 L14.28 4.38 L16.56 3.99 L18.86 3.96 L21.15 4.27 L23.35 4.91 L25.43 5.87 L27.34 7.13 L29.05 8.64 L30.50 10.39 L31.68 12.31 L32.56 14.38 L33.13 16.54 L33.38 18.75 L33.31 20.95 L32.92 23.10 L32.23 25.15 L31.27 27.06 L30.04 28.79 L28.60 30.30 L26.98 31.58 L25.20 32.59 L23.33 33.31 L21.40 33.75 L19.45 33.89 L17.54 33.74 L15.70 33.32 L13.97 32.63 L12.39 31.71 L11.00 30.57 L9.81 29.26 L8.85 27.80 L8.15 26.23 L7.69 24.60 L7.50 22.94 L7.57 21.30 L7.89 19.71 L8.45 18.20 L9.23 16.82 L10.20 15.59 L11.34 14.53 L12.61 13.67 L13.99 13.03 L15.44 12.60 L16.92 12.40 L18.40 12.43 L19.84 12.68 L21.22 13.14 L22.51 13.79 L23.67 14.61 L24.68 15.59 L25.53 16.68 L26.20 17.88 L26.69 19.13 L26.98 20.43 L27.08 21.73 L27.00 23.00";

/** Свои рисунки эффектов сборки в духе Keynote (у Apple ничего не берём); остальные — общим квадратом из стилей. */
export const BUILD_ICONS: Partial<Record<BuildKind, Draw>> = {
  lineDraw: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      {/* Пунктирная ещё не прорисованная часть кривой (в стиле Keynote 14.5). */}
      <path
        d="M17.5 15.5 C12.5 9.5 14 5.5 19.5 8.5 C25.5 12 31.5 17 31 12.5 C30.5 9 25 6.5 27 2.5"
        fill="none"
        stroke="#9a9a9e"
        strokeWidth="1.4"
        strokeLinecap="round"
        strokeDasharray="2.2 2.4"
      />
      {/* Прорисованная синяя дуга со стрелкой на ведущем конце. */}
      <path
        d="M4.5 14 C10.5 22.5 18 32 23 30.5 C27 29.3 25.5 23 20.5 17.5"
        fill="none"
        stroke={`url(#${id}-blue)`}
        strokeWidth="2.4"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      <path
        d="M20.2 22.6 L20.2 17 L25.8 17.6"
        fill="none"
        stroke={`url(#${id}-blue)`}
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </>
  ),
  blinds: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <g fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} strokeLinejoin="round">
        {[1.5, 15, 28.5].map((x) => (
          <path key={x} d={`M${x} 6.5 L${x + 7.5} 2 L${x + 7.5} 36 L${x} 31.5 Z`} />
        ))}
      </g>
    </>
  ),
  mirror: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <linearGradient id={`${id}-tail`} gradientUnits="userSpaceOnUse" x1="3" y1="0" x2="17" y2="0">
          <stop offset="0" stopColor="#fff" stopOpacity="0" />
          <stop offset="1" stopColor="#fff" />
        </linearGradient>
      </defs>
      <path d="M10 1.5 L33 6.5 L33 31.5 L10 36.5 Z" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} strokeLinejoin="round" />
      <path d="M3.5 12 C1.5 17 6 20.5 25 20.5" fill="none" stroke={`url(#${id}-tail)`} strokeWidth="2.6" strokeLinecap="round" />
      <path d="M19 14 L25.5 20.5 L19 27" fill="none" stroke="#fff" strokeWidth="2.6" strokeLinecap="square" />
    </>
  ),
  cube: (id) => (
    <>
      {lfills(id)}
      <path d="M1.5 7.1 L24.3 2.2 L24.3 35.8 L1.5 30.6 Z" {...lcard(id)} />
      <path d="M24.3 2.2 L36.5 9.6 L36.5 28.2 L24.3 35.8 Z" {...lblue(id)} />
    </>
  ),
  spinAndScale: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <g fill="none" strokeLinejoin="round">
        <path d={SPIRAL} stroke={BLUE_EDGE} strokeWidth="4.6" />
        <path d={SPIRAL} stroke={`url(#${id}-blue)`} strokeWidth="3.6" />
      </g>
      <path d="M22.3 22.5 L27 29.2 L31.7 22.5 Z" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth="0.6" strokeLinejoin="round" />
    </>
  ),
  fadeAndScale: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-navy`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#26466b" />
          <stop offset="1" stopColor="#3266a3" />
        </linearGradient>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" fill={`url(#${id}-navy)`} stroke="#3a5a82" strokeWidth={LINE} />
    </>
  ),
  fadeAndMove: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <linearGradient id={`${id}-white`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ffffff" />
          <stop offset="1" stopColor="#e4e4e4" />
        </linearGradient>
      </defs>
      <rect x="24.5" y="1.5" width="12" height="35" rx="1.5" fill={`url(#${id}-white)`} stroke="#b3b3b3" strokeWidth={LINE} />
      <rect x="1.5" y="1.5" width="23.5" height="35" rx="1.5" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} />
      <path d="M10.5 14.5 L15 19 L10.5 23.5" fill="none" stroke="#fff" strokeWidth="1.8" />
    </>
  ),
  iris: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <radialGradient id={`${id}-hole`}>
          <stop offset="0.2" stopColor="#fff" stopOpacity="0.95" />
          <stop offset="0.6" stopColor="#fff" stopOpacity="0.75" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </radialGradient>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} />
      <circle cx="19" cy="19" r="12.5" fill={`url(#${id}-hole)`} />
    </>
  ),
  driftAndScale: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" fill="#dbe6f2" stroke="#d3e0ee" strokeWidth={LINE} />
      <rect x="6.5" y="6.5" width="25" height="25" rx="1" fill="#a9cbf0" stroke="#a3bfe2" strokeWidth={LINE} />
      <rect x="11.5" y="11.5" width="15" height="15" rx="1" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} />
    </>
  ),
  compress: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <path
        d="M31 2.5 H12 Q4.5 2.5 4.5 10 V25 Q4.5 32.5 12 32.5 H27 V27.5 H12.5 Q10 27.5 10 25 V10 Q10 7.5 12.5 7.5 H25.5 V10.5 H31 Z"
        fill={`url(#${id}-blue)`}
        stroke={BLUE_EDGE}
        strokeWidth={LINE}
        strokeLinejoin="round"
      />
      <g fill="#b4b4b4" stroke="#9c9c9c" strokeWidth={LINE}>
        <path d="M24.5 11 H32 L30 13 V33 H26.5 V13 Z" />
        <rect x="22" y="33.5" width="12.5" height="1.8" rx="0.9" />
        <circle cx="22" cy="34.4" r="1.4" />
        <circle cx="34.5" cy="34.4" r="1.4" />
      </g>
    </>
  ),
  blur: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <filter id={`${id}-soft`} x="-0.3" y="-0.3" width="1.6" height="1.6">
          <feGaussianBlur stdDeviation="1.4" />
        </filter>
      </defs>
      <rect x="5" y="5" width="28" height="28" rx="2" fill={`url(#${id}-blue)`} filter={`url(#${id}-soft)`} />
    </>
  ),
  drop: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <g fill="#c4dbf3" stroke="#a9c6e6" strokeWidth={LINE} strokeLinejoin="round">
        {arrow(19, 3, 0)}
        {arrow(3, 19, -90)}
        {arrow(35, 19, 90)}
      </g>
      <g fill={`url(#${id}-blue)`} stroke="#1f5aa8" strokeWidth="0.8" strokeLinejoin="round">
        {arrow(19, 35, 180)}
      </g>
    </>
  ),
  moveIn: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <rect x="25" y="1.5" width="11.5" height="35" rx="1.5" fill="#fff" stroke="#b3b3b3" strokeWidth={LINE} />
      <rect x="1.5" y="1.5" width="23.5" height="35" rx="1.5" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} />
      <path d="M10.5 14.5 L15 19 L10.5 23.5" fill="none" stroke="#fff" strokeWidth="1.8" />
    </>
  ),
  wipe: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <linearGradient id={`${id}-wipe`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0.3" stopColor="#fff" stopOpacity="0" />
          <stop offset="0.6" stopColor="#fff" stopOpacity="1" />
        </linearGradient>
        <mask id={`${id}-edge`} maskContentUnits="objectBoundingBox">
          <rect width="1" height="1" fill={`url(#${id}-wipe)`} />
        </mask>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" fill={`url(#${id}-blue)`} stroke="#2a64b0" strokeWidth="0.8" mask={`url(#${id}-edge)`} />
    </>
  ),
  pivot: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <g fill="#9cc6f3" stroke="#8db4e0" strokeWidth={LINE}>
        <rect x="26" y="11" width="9" height="25.5" rx="1" transform="rotate(-62 26 36.5)" fillOpacity="0.45" strokeOpacity="0.45" />
        <rect x="26" y="5" width="9" height="31.5" rx="1" transform="rotate(-28 26 36.5)" fillOpacity="0.75" strokeOpacity="0.75" />
      </g>
      <rect x="26" y="1.5" width="9" height="35" rx="1" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} />
    </>
  ),
  twirl: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-gray`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0" stopColor="#c9c9c9" />
          <stop offset="1" stopColor="#8c8c8c" />
        </linearGradient>
      </defs>
      <g transform="translate(19 19)" strokeLinejoin="round">
        <rect x="-13" y="-13" width="26" height="26" rx="1.5" transform="rotate(45)" fill="#f8f8f8" stroke="#8a8a8a" strokeWidth="0.7" />
        {[0, 90, 180, 270].map((r) => (
          <path
            key={r}
            transform={`rotate(${r})`}
            d="M0 0 C-3.5 -5 -4.5 -10 -2.5 -14.5 Q0 -18.5 5.5 -18.5 L18 -18.5 L2.5 -2.5 Z"
            fill={`url(#${id}-gray)`}
            stroke="#7f7f7f"
            strokeWidth="0.8"
          />
        ))}
        <circle r="2.7" fill="#3a3a3a" />
      </g>
    </>
  ),
  spin: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-fade`} gradientUnits="userSpaceOnUse" x1="26" y1="0" x2="37" y2="0">
          <stop offset="0" stopColor="#5fa9f6" />
          <stop offset="1" stopColor="#5fa9f6" stopOpacity="0" />
        </linearGradient>
        <linearGradient id={`${id}-fadeEdge`} gradientUnits="userSpaceOnUse" x1="26" y1="0" x2="37" y2="0">
          <stop offset="0" stopColor={BLUE_EDGE} />
          <stop offset="1" stopColor={BLUE_EDGE} stopOpacity="0" />
        </linearGradient>
      </defs>
      <g fill="none" strokeLinecap="round" strokeLinejoin="round">
        <path d="M37 14 A17.5 8.5 0 1 0 19.5 22.5" stroke={`url(#${id}-fadeEdge)`} strokeWidth="6" />
        <path d="M37 14 A17.5 8.5 0 1 0 19.5 22.5" stroke={`url(#${id}-fade)`} strokeWidth="4.8" />
        <path d="M15.5 15 L23 22.5 L15.5 30" stroke={BLUE_EDGE} strokeWidth="6" strokeLinecap="butt" strokeLinejoin="miter" />
        <path d="M15.5 15 L23 22.5 L15.5 30" stroke="#5fa9f6" strokeWidth="4.8" strokeLinecap="butt" strokeLinejoin="miter" />
      </g>
    </>
  ),
  scale: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <g fill={`url(#${id}-blue)`} stroke="#1f5aa8" strokeWidth="0.8" strokeLinejoin="round">
        {arrow(2, 2, -45, 1.45)}
        {arrow(36, 2, 45, 1.45)}
        {arrow(2, 36, -135, 1.45)}
        {arrow(36, 36, 135, 1.45)}
      </g>
    </>
  ),
  expand: (id) => (
    <>
      <defs>
        <radialGradient id={`${id}-bubble`} cx="0.45" cy="0.6" r="0.6">
          <stop offset="0" stopColor="#eefaff" />
          <stop offset="0.65" stopColor="#a6d8fa" />
          <stop offset="1" stopColor="#4f9cee" />
        </radialGradient>
        <radialGradient id={`${id}-shine`} cx="0.5" cy="0.25" r="0.5">
          <stop offset="0" stopColor="#fff" stopOpacity="0.9" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </radialGradient>
      </defs>
      {[
        [19.5, 18, 13],
        [30.5, 7.5, 6],
        [7.5, 28.5, 5.8],
        [4.5, 7, 2.7],
        [32, 32, 3.8],
      ].map(([x, y, r]) => (
        <g key={`${x}`}>
          <circle cx={x} cy={y} r={r} fill={`url(#${id}-bubble)`} stroke="#3f84d6" strokeWidth="0.7" />
          <ellipse cx={x} cy={y - r * 0.5} rx={r * 0.6} ry={r * 0.35} fill={`url(#${id}-shine)`} />
        </g>
      ))}
    </>
  ),
  skid: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <linearGradient id={`${id}-trail`} gradientUnits="userSpaceOnUse" x1="12" y1="0" x2="27" y2="0">
          <stop offset="0" stopColor="#5fa9f6" stopOpacity="0" />
          <stop offset="1" stopColor="#5fa9f6" />
        </linearGradient>
        <filter id={`${id}-puff`} x="-0.4" y="-0.4" width="1.8" height="1.8">
          <feGaussianBlur stdDeviation="0.9" />
        </filter>
      </defs>
      <g fill="#fff" stroke="#c8c8c8" strokeWidth="0.8" filter={`url(#${id}-puff)`}>
        <circle cx="6.5" cy="20.5" r="6" />
        <circle cx="12" cy="16.5" r="5.5" />
        <circle cx="14" cy="22.5" r="5" />
      </g>
      <rect x="12" y="16" width="15" height="6" fill={`url(#${id}-trail)`} />
      <path d="M26 7 L37 19 L26 31 L22.8 27.8 L28.3 22 H26 V16 H28.3 L22.8 10.2 Z" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} strokeLinejoin="round" />
    </>
  ),
  squish: (id) => (
    <>
      <defs>
        {blueFill(id)}
        <linearGradient id={`${id}-lines`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#8a8a8a" stopOpacity="0" />
          <stop offset="1" stopColor="#8a8a8a" />
        </linearGradient>
      </defs>
      <g fill={`url(#${id}-lines)`}>
        <rect x="1.5" y="7" width="0.6" height="25" />
        <rect x="9.2" y="7" width="0.6" height="14" />
        <rect x="28.2" y="7" width="0.6" height="14" />
        <rect x="35.9" y="7" width="0.6" height="25" />
      </g>
      <path d="M9.5 21 H28.5 L36 31.5 Q36.3 32.5 35.2 32.5 H2.8 Q1.7 32.5 2 31.5 Z" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth={LINE} strokeLinejoin="round" />
    </>
  ),
  sparkle: (id) => (
    <>
      <defs>
        <filter id={`${id}-haze`} x="-0.2" y="-0.2" width="1.4" height="1.4">
          <feGaussianBlur stdDeviation="1" />
        </filter>
        <radialGradient id={`${id}-cloud`}>
          <stop offset="0.5" stopColor="#fff" />
          <stop offset="1" stopColor="#fff" stopOpacity="0" />
        </radialGradient>
      </defs>
      <g fill="#8cc0f7" fillOpacity="0.4" filter={`url(#${id}-haze)`}>
        {SPARKLE_DOTS.map((d, i) => (
          <circle key={i} cx={d.x.toFixed(2)} cy={d.y.toFixed(2)} r={(d.r * 2.4).toFixed(2)} />
        ))}
      </g>
      <circle cx="19" cy="19" r="12" fill={`url(#${id}-cloud)`} />
      <g fill="#6aaaf5">
        {SPARKLE_DOTS.map((d, i) => (
          <circle key={i} cx={d.x.toFixed(2)} cy={d.y.toFixed(2)} r={d.r.toFixed(2)} fillOpacity={(i % 3 === 0 ? 0.45 : 0.85) * Math.min(1, 0.35 + Math.hypot(d.x - 19, d.y - 19) / 14)} />
        ))}
      </g>
    </>
  ),
  shimmer: () => (
    <>
      {star(17, 20, 15, "#3a86f0")}
      {star(26, 14, 9, "#79acf2")}
      {star(12, 23, 6, "#79acf2")}
      {star(21, 30, 7, "#79acf2")}
      {star(11, 11, 5, "#79acf2")}
    </>
  ),
  startMovie: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <rect x="1.5" y="4.5" width="24" height="20" rx="2" fill="#f3f3f4" stroke="#8e8e93" strokeWidth="1.25" />
      <path d="M6.8 4.5v20M20.2 4.5v20M1.5 9.5h5.3M1.5 14.5h5.3M1.5 19.5h5.3M20.2 9.5h5.3M20.2 14.5h5.3M20.2 19.5h5.3" stroke="#8e8e93" strokeWidth="1.05" />
      <path d="M18 14.5 L36.5 24.5 L18 34.5 Z" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth="0.95" strokeLinejoin="round" />
    </>
  ),
  stopMovie: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-stop`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ec6a4e" />
          <stop offset="1" stopColor="#e54d3a" />
        </linearGradient>
      </defs>
      <rect x="1.5" y="4.5" width="24" height="20" rx="2" fill="#f3f3f4" stroke="#8e8e93" strokeWidth="1.25" />
      <path d="M6.8 4.5v20M20.2 4.5v20M1.5 9.5h5.3M1.5 14.5h5.3M1.5 19.5h5.3M20.2 9.5h5.3M20.2 14.5h5.3M20.2 19.5h5.3" stroke="#8e8e93" strokeWidth="1.05" />
      <rect x="19.5" y="17" width="16.5" height="16.5" rx="1.8" fill={`url(#${id}-stop)`} stroke="#961d13" strokeWidth="0.95" />
    </>
  ),
  startAudio: (id) => (
    <>
      <defs>{blueFill(id)}</defs>
      <path d="M9.5 27.5V8l14.5-3.5v13.5" fill="none" stroke="#8e8e93" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M9.5 10.5l14.5-3.5" fill="none" stroke="#8e8e93" strokeWidth="3.2" strokeLinecap="butt" />
      <ellipse cx="6.2" cy="28.2" rx="4.2" ry="2.9" transform="rotate(-18 6.2 28.2)" fill="#8e8e93" />
      <path d="M18.5 14.5 L36.5 24.5 L18.5 34.5 Z" fill={`url(#${id}-blue)`} stroke={BLUE_EDGE} strokeWidth="0.95" strokeLinejoin="round" />
    </>
  ),
  stopAudio: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-stop`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#ec6a4e" />
          <stop offset="1" stopColor="#e54d3a" />
        </linearGradient>
      </defs>
      <path d="M9.5 27.5V8l14.5-3.5v13.5" fill="none" stroke="#8e8e93" strokeWidth="2.3" strokeLinecap="round" strokeLinejoin="round" />
      <path d="M9.5 10.5l14.5-3.5" fill="none" stroke="#8e8e93" strokeWidth="3.2" strokeLinecap="butt" />
      <ellipse cx="6.2" cy="28.2" rx="4.2" ry="2.9" transform="rotate(-18 6.2 28.2)" fill="#8e8e93" />
      <rect x="20" y="17.5" width="16" height="16" rx="1.8" fill={`url(#${id}-stop)`} stroke="#961d13" strokeWidth="0.95" />
    </>
  ),
};

/** Значок эффекта сборки: свой рисунок, если он есть, иначе null — блок покажет общий. */
export function BuildEffectIcon({ effect }: { effect: string }) {
  const id = `fx${useId().replace(/[^a-zA-Z0-9_-]/g, "")}`;
  const draw = BUILD_ICONS[effect as BuildKind];
  if (!draw) return null;
  return (
    <svg className="effect-block__icon effect-block__icon--drawn" data-effect={effect} viewBox="0 0 38 38" aria-hidden>
      {draw(id)}
    </svg>
  );
}

/** Все значки переходов — светлый синий Keynote 14 (j-k14b, j-k14c): заливка сверху вниз, тонкая тёмно-синяя рамка. */
const T_TOP = BLUE_TOP;
const T_BOTTOM = BLUE_BOTTOM;
const T_EDGE = "#2c67b8";
const T_LINE = 0.6;
function transitionBlue(id: string) {
  return (
    <linearGradient id={`${id}-blue`} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor={T_TOP} />
      <stop offset="1" stopColor={T_BOTTOM} />
    </linearGradient>
  );
}

/** Белая карточка значков переходов: светлая заливка сверху вниз и тёмно-серая рамка. */
const CARD_EDGE = "#8a8a8a";
function cardFill(id: string) {
  return (
    <linearGradient id={`${id}-card`} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor="#ffffff" />
      <stop offset="1" stopColor="#e9e9e9" />
    </linearGradient>
  );
}
const blue = (id: string) => ({ fill: `url(#${id}-blue)`, stroke: T_EDGE, strokeWidth: T_LINE, strokeLinejoin: "round" as const });
const card = (id: string) => ({ fill: `url(#${id}-card)`, stroke: CARD_EDGE, strokeWidth: T_LINE, strokeLinejoin: "round" as const });
const fills = (id: string) => (
  <defs>
    {transitionBlue(id)}
    {cardFill(id)}
  </defs>
);
/** Светлый синий пяти значков по замеру Keynote (j-k14b): заливка сверху вниз, тонкая тёмно-синяя рамка, без тени. */
const K_EDGE = T_EDGE;
const K_LINE = T_LINE;
function lightBlue(id: string) {
  return (
    <linearGradient id={`${id}-lblue`} x1="0" y1="0" x2="0" y2="1">
      <stop offset="0" stopColor={BLUE_TOP} />
      <stop offset="1" stopColor={BLUE_BOTTOM} />
    </linearGradient>
  );
}
const lblue = (id: string) => ({ fill: `url(#${id}-lblue)`, stroke: K_EDGE, strokeWidth: K_LINE, strokeLinejoin: "round" as const });
const lcard = (id: string) => ({ fill: `url(#${id}-card)`, stroke: CARD_EDGE, strokeWidth: K_LINE, strokeLinejoin: "round" as const });
const lfills = (id: string) => (
  <defs>
    {lightBlue(id)}
    {cardFill(id)}
  </defs>
);

/** Стрелка «Масштаба» в угол (1,5; 1,5): уголок с плечами 11 и толщиной 2,6, тонкий стержень по диагонали. */
function cornerArrow(angle: number) {
  const a = 11, t = 2.6, h = 1.15, d = 14.5, o = 1.5;
  const k = h * Math.SQRT2, c = h / Math.SQRT2;
  const pts = [[0, 0], [a, 0], [a, t], [t + k, t], [d + c, d - c], [d - c, d + c], [t, t + k], [t, a], [0, a]];
  return <path transform={`rotate(${angle} 19 19)`} d={"M" + pts.map(([x, y]) => `${(x + o).toFixed(2)} ${(y + o).toFixed(2)}`).join(" L") + " Z"} />;
}

/** Кусочки «Конфетти»: x, y середины, ширина, высота, поворот; несколько вылетают за край (кадр K101). */
const CONFETTI_PIECES: [number, number, number, number, number][] = [[22.6, 26.5, 3.0, 2.1, 166], [32.4, 3.0, 2.5, 2.1, 166], [3.7, 7.2, 2.2, 2.0, 97], [19.9, 20.9, 1.6, 1.3, 71], [8.0, 30.6, 2.2, 1.8, 18], [6.6, 22.4, 1.8, 1.0, 1], [8.9, 9.1, 3.4, 2.0, 74], [12.4, 8.6, 3.1, 1.7, 46], [33.1, 24.8, 3.4, 2.0, 76], [2.7, 15.7, 3.2, 1.3, 84], [11.9, 21.9, 1.6, 1.7, 86], [4.2, 13.7, 2.1, 1.8, 47], [17.9, 25.3, 1.7, 2.1, 5], [33.3, 13.8, 2.3, 1.6, 107], [14.1, 21.1, 1.6, 1.0, 46], [22.6, 33.5, 1.8, 1.3, 118], [13.4, 13.7, 2.5, 1.8, 27], [21.5, 27.8, 2.2, 1.3, 110], [33.2, 5.0, 2.2, 1.7, 37], [13.2, 32.5, 2.6, 1.3, 81], [12.1, 28.4, 2.7, 1.8, 79], [34.9, 7.3, 1.7, 2.1, 136], [32.5, 3.1, 2.9, 1.4, 64], [17.0, 15.9, 1.7, 2.0, 8], [28.5, 13.0, 2.0, 2.1, 144], [33.3, 22.8, 3.0, 1.2, 111], [14.3, 3.9, 2.3, 1.2, 158], [30.1, 34.2, 2.3, 1.6, 81], [17.8, 11.6, 2.3, 1.2, 96], [29.1, 19.5, 2.0, 2.0, 86], [7.9, 18.2, 2.5, 1.6, 128], [13.9, 27.9, 3.0, 1.8, 169], [3.1, 12.1, 2.6, 1.7, 124], [10.7, 34.4, 2.9, 2.1, 87], [23.4, 21.2, 1.6, 1.6, 64], [12.8, 11.0, 2.1, 1.6, 172], [28.3, 13.5, 2.7, 1.8, 104], [13.6, 29.8, 3.1, 1.8, 93], [33.6, 19.1, 2.5, 1.2, 92], [32.9, 17.7, 2.9, 1.8, 106], [7.7, 27.8, 2.6, 1.7, 107], [12.0, 20.3, 3.1, 1.3, 7], [8.5, 21.4, 2.7, 1.2, 175], [8.0, 25.7, 3.4, 2.1, 42], [3.8, 6.4, 2.1, 1.2, 49], [20.1, 15.7, 2.2, 1.7, 18], [18, 0.6, 2.9, 1.8, 151], [36.5, 3, 2.9, 1.8, 52], [1, 22, 2.9, 1.8, 60], [2, 27, 2.9, 1.8, 95], [10, 37, 2.9, 1.8, 0], [26, 37.2, 2.9, 1.8, 89]];

/** Шеврон «>» с остриём в (x, y). */
const chevron = (x: number, y: number, color: string, size = 4.5) => (
  <path d={`M${x - size} ${y - size} L${x} ${y} L${x - size} ${y + size}`} fill="none" stroke={color} strokeWidth="1.8" />
);

/** Свои рисунки переходов слайдов в духе Keynote 14 (снимки K93, у Apple ничего не берём). */
export const TRANSITION_ICONS: Record<TransitionKind, Draw> = {
  magicMove: (id) => (
    <>
      {fills(id)}
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...card(id)} />
      <circle cx="10.5" cy="11" r="5.5" fill="#cfe6fc" stroke={T_EDGE} strokeWidth={T_LINE} strokeDasharray="1.5 1" />
      <path d="M13 15 C17 22 21 24 24.5 24.5" fill="none" stroke={T_EDGE} strokeWidth="1.3" strokeDasharray="2 1.5" />
      <circle cx="27" cy="26" r="6.5" {...blue(id)} />
    </>
  ),
  push: (id) => (
    <>
      {fills(id)}
      <rect x="19" y="1.5" width="17.5" height="35" rx="1.5" {...card(id)} />
      <rect x="1.5" y="1.5" width="17.5" height="35" rx="1.5" {...blue(id)} />
      {chevron(12.5, 19, "#fff")}
      {chevron(30, 19, T_EDGE)}
    </>
  ),
  iris: (id) => (
    <>
      <defs>
        {cardFill(id)}
        <radialGradient id={`${id}-dot`}>
          <stop offset="0.55" stopColor={T_BOTTOM} />
          <stop offset="1" stopColor={T_TOP} stopOpacity="0" />
        </radialGradient>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...card(id)} />
      <circle cx="19" cy="19" r="11" fill={`url(#${id}-dot)`} />
    </>
  ),
  fadeAndMove: (id) => (
    <>
      {fills(id)}
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...card(id)} />
      <rect x="1.5" y="1.5" width="24" height="35" rx="1.5" {...blue(id)} />
      {chevron(15.5, 19, "#fff")}
    </>
  ),
  dissolve: (id) => (
    <>
      {lfills(id)}
      <rect x="6.75" y="6.75" width="29.75" height="29.75" rx="1.5" {...lblue(id)} />
      <rect x="1.5" y="1.5" width="29.75" height="29.75" rx="1.5" fill="#f7f7f7" fillOpacity="0.55" stroke="#a8a8a8" strokeWidth={K_LINE} />
    </>
  ),
  fadeThroughColor: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-tint`} x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" stopColor="#6fa8c9" />
          <stop offset="0.5" stopColor="#a58fbf" />
          <stop offset="1" stopColor="#e0919a" />
        </linearGradient>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" fill={`url(#${id}-tint)`} stroke="#8a6f8f" strokeWidth={T_LINE} />
    </>
  ),
  switch: (id) => (
    <>
      {fills(id)}
      <rect x="1" y="12" width="25" height="25" rx="1.5" {...blue(id)} />
      <rect x="13" y="4" width="20" height="20" rx="1.5" transform="rotate(-25 23 14)" {...card(id)} />
    </>
  ),
  drop: (id) => (
    <>
      {fills(id)}
      <rect x="8" y="12" width="28" height="25" rx="1.5" {...blue(id)} />
      <rect x="3" y="4" width="23" height="21" rx="1.5" transform="rotate(-14 14.5 14.5)" {...card(id)} />
    </>
  ),
  reveal: (id) => (
    <>
      {fills(id)}
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...card(id)} />
      <rect x="1.5" y="1.5" width="9" height="35" rx="1.5" {...blue(id)} />
      {chevron(25, 19, T_EDGE)}
    </>
  ),
  swap: (id) => (
    <>
      {fills(id)}
      <path d="M2 11 L13 14.5 L13 26.5 L2 31 Z" {...blue(id)} />
      <path d="M17 9 L36 7 L36 32 L17 29.5 Z" {...card(id)} />
    </>
  ),
  moveIn: (id) => (
    <>
      {fills(id)}
      <rect x="25" y="1.5" width="11.5" height="35" rx="1.5" {...card(id)} />
      <rect x="1.5" y="1.5" width="23.5" height="35" rx="1.5" {...blue(id)} />
      {chevron(15, 19, "#fff")}
    </>
  ),
  wipe: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-edge`} x1="0" y1="0" x2="1" y2="0">
          <stop offset="0.35" stopColor="#fff" />
          <stop offset="0.6" stopColor={T_TOP} />
          <stop offset="1" stopColor={T_BOTTOM} />
        </linearGradient>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" fill={`url(#${id}-edge)`} stroke={T_EDGE} strokeWidth={T_LINE} />
    </>
  ),
  revolve: (id) => (
    <>
      <defs>
        {lightBlue(id)}
        {cardFill(id)}
        <linearGradient id={`${id}-arc`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#bdbdbd" stopOpacity="0" />
          <stop offset="0.5" stopColor="#bdbdbd" />
          <stop offset="1" stopColor="#bdbdbd" stopOpacity="0" />
        </linearGradient>
      </defs>
      <rect x="2.6" y="12.5" width="23.7" height="24" rx="1.2" {...lblue(id)} />
      <path d="M34 5.5 A17 17 0 0 1 35 20" fill="none" stroke={`url(#${id}-arc)`} strokeWidth="0.6" />
      <rect x="7.4" y="6.1" width="22.2" height="22.2" rx="1.5" transform="rotate(-31 18.5 17.2)" {...lcard(id)} />
    </>
  ),
  flip: (id) => (
    <>
      {fills(id)}
      <path d="M9 3 L33 7 L33 31 L9 35 Z" {...card(id)} />
      <path d="M3 22 C4 29 13 30 24 28" fill="none" stroke={T_BOTTOM} strokeWidth="3" strokeLinecap="round" />
      <path d="M21 22.5 L27.5 27.5 L21.5 33" fill="none" stroke={T_BOTTOM} strokeWidth="3" strokeLinecap="round" strokeLinejoin="round" />
    </>
  ),
  swing: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-trail`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#a8a8a8" />
          <stop offset="1" stopColor="#a8a8a8" stopOpacity="0.15" />
        </linearGradient>
      </defs>
      {/* Ровное «ABC», под ним серые дуги-подвесы, сходящиеся книзу. */}
      <g fill="none" stroke={`url(#${id}-trail)`} strokeWidth="0.6">
        <path d="M1.5 17 Q2.5 27 15 30" />
        <path d="M10.6 17 Q11.5 26 15 30" />
        <path d="M26.2 17 Q25.5 26 23 30" />
        <path d="M36.5 17 Q35.5 27 23 30" />
      </g>
      <text x="19" y="16" textAnchor="middle" textLength="35" lengthAdjust="spacingAndGlyphs" fontFamily="-apple-system, Helvetica, Arial, sans-serif" fontSize="11" fontWeight="800" fill="#3c3c3c">
        ABC
      </text>
    </>
  ),
  twirl: (id) => (
    <>
      {fills(id)}
      <circle cx="19" cy="19" r="17.5" fill="none" stroke="#c4c4c4" strokeWidth="1" />
      <rect x="6" y="6" width="26" height="26" rx="1.5" {...blue(id)} />
      <rect x="9" y="9" width="20" height="20" rx="1.5" transform="rotate(30 19 19)" {...card(id)} />
    </>
  ),
  cube: (id) => (
    <>
      <defs>
        {cardFill(id)}
        {/* Правая грань — мягкий светло-голубой, к дальнему краю чуть темнее, в тон «Наплыва» и «Масштаба». */}
        <linearGradient id={`${id}-side`} x1="0" y1="0" x2="1" y2="0.3">
          <stop offset="0" stopColor="#8fcdf8" />
          <stop offset="1" stopColor={BLUE_TOP} />
        </linearGradient>
      </defs>
      <path d="M2 6 L21 3 L21 35 L2 32 Z" {...card(id)} />
      <path d="M21 3 L36 8.5 L36 29.5 L21 35 Z" fill={`url(#${id}-side)`} stroke={T_EDGE} strokeWidth={T_LINE} strokeLinejoin="round" />
    </>
  ),
  zoom: () => (
    <g fill={BLUE_TOP} stroke={K_EDGE} strokeWidth={K_LINE} strokeLinejoin="round">
      {cornerArrow(0)}
      {cornerArrow(90)}
      {cornerArrow(180)}
      {cornerArrow(270)}
    </g>
  ),
  clothesline: (id) => (
    <>
      {lfills(id)}
      <rect x="13" y="4" width="23.5" height="29" rx="1.2" {...lblue(id)} />
      <rect x="2.5" y="6.5" width="25" height="25" rx="1.5" transform="rotate(-20 15 19)" {...lcard(id)} />
    </>
  ),
  droplet: (id) => (
    <>
      <defs>
        {cardFill(id)}
        <filter id={`${id}-soft`} x="-10%" y="-10%" width="120%" height="120%">
          <feGaussianBlur stdDeviation="0.6" />
        </filter>
      </defs>
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...lcard(id)} />
      <g fill="none" stroke="#b4b4b4" filter={`url(#${id}-soft)`}>
        <circle cx="19" cy="19" r="2.6" strokeWidth="0.8" />
        <circle cx="19" cy="19" r="7.5" strokeWidth="1.1" />
        <circle cx="19" cy="19" r="13" strokeWidth="1.3" strokeOpacity="0.8" />
      </g>
      <circle cx="19" cy="19" r="0.7" fill="#b4b4b4" />
    </>
  ),
  confetti: (id) => (
    <>
      {lfills(id)}
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...lblue(id)} />
      <g fill="#ffffff">
        {CONFETTI_PIECES.map(([x, y, w, h, a], i) => (
          <rect key={i} x={x - w / 2} y={y - h / 2} width={w} height={h} transform={`rotate(${a} ${x} ${y})`} />
        ))}
      </g>
    </>
  ),
  grid: (id) => (
    <>
      {lfills(id)}
      <rect x="1.5" y="1.5" width="35" height="35" rx="1.5" {...lcard(id)} />
      <path d="M10.5 1.5 V36.5 M27.5 1.5 V36.5 M1.5 10.5 H36.5 M1.5 27.5 H36.5" stroke={CARD_EDGE} strokeWidth={K_LINE} />
      <rect x="10.5" y="10.5" width="17" height="17" {...lblue(id)} />
    </>
  ),
  blinds: (id) => (
    <>
      {lfills(id)}
      {/* Как у Keynote: три створки — широкая белая грань и узкая синяя сбоку (≈ 3 : 1). */}
      {[1.75, 13.25, 24.75].map((x) => (
        <g key={x}>
          <path d={`M${x} 6.6 L${x + 8.6} 4.3 L${x + 8.6} 33.7 L${x} 31.4 Z`} {...lcard(id)} />
          <path d={`M${x + 8.6} 4.3 L${x + 11.5} 5.6 L${x + 11.5} 32.4 L${x + 8.6} 33.7 Z`} {...lblue(id)} />
        </g>
      ))}
    </>
  ),
  twist: (id) => (
    <>
      {lfills(id)}
      {/* Как у Keynote: синий клин маленький, перекрут левее середины, белая лента крупнее, правый край выгнут. */}
      <path d="M1.5 30 L5.5 12.5 Q11.5 12 14 19 Q8 24 1.5 30 Z" {...lblue(id)} />
      <path d="M14 19 Q24 9 36.5 5.5 Q31 19 33 33 Q22 28 14 19 Z" {...lcard(id)} />
    </>
  ),
  doors: (id) => (
    <>
      {lfills(id)}
      <path d="M1.5 3 L9 9 L9 29 L1.5 35 Z" {...lcard(id)} />
      <path d="M36.5 3 L29 9 L29 29 L36.5 35 Z" {...lcard(id)} />
      <rect x="9" y="9" width="20" height="20" {...lblue(id)} />
    </>
  ),
  revolvingDoor: (id) => (
    <>
      {lfills(id)}
      <path d="M3 6 L20 3 L20 37 L3 34 Z" {...lcard(id)} />
      <path d="M20 9 L32 12 L32 28 L20 31 Z" {...lblue(id)} />
    </>
  ),
  flop: (id) => (
    <>
      {lfills(id)}
      <path d="M5 21 L33 21 L33 36 L5 36 Z" {...lcard(id)} />
      <path d="M3 13 L35 13 L33 21 L5 21 Z" {...lcard(id)} />
      <path d="M5 4 L33 4 L33 13 L5 13 Z" {...lblue(id)} />
    </>
  ),
  reflection: (id) => (
    <>
      {lfills(id)}
      <path d="M2 6 L13 11 L13 29 L2 34 Z" {...lcard(id)} />
      <rect x="14" y="10" width="22" height="20" {...lblue(id)} />
    </>
  ),
  swoosh: (id) => (
    <>
      {lfills(id)}
      {/* Свой рисунок по смыслу Keynote: плоская карточка, развёрнутая наискосок, за углами — дуги-следы полёта. */}
      <path d="M2.5 15.5 Q0.5 11 0.8 6.5" fill="none" stroke="#b4b4b4" strokeWidth="0.9" strokeLinecap="round" />
      <path d="M36.5 4 Q31 0.8 20 0.8" fill="none" stroke="#b4b4b4" strokeWidth="0.9" strokeLinecap="round" />
      <path d="M2 17 L37 4 L33.5 23 L11 33.5 Z" {...lblue(id)} />
    </>
  ),
  pageFlip: (id) => (
    <>
      {lfills(id)}
      <path d="M3 4 L35 4 L35 36 L3 36 Z" {...lcard(id)} />
      <path d="M35 4 L35 36 L19 36 Q24 24 35 4 Z" {...lblue(id)} />
      <path d="M35 4 Q22 16 19 36 Q16 30 15 24 Q24 14 35 4 Z" {...lcard(id)} />
    </>
  ),
  mosaic: (id) => (
    <>
      {lfills(id)}
      {/* Как у Keynote 14.5: светлый слайд слева распадается на переворачивающиеся серые и голубые плитки справа. */}
      <path d="M2 2.5 H24.5 V35.5 H2 Z" {...lcard(id)} />
      {/* Тени и рельеф средних плиток */}
      <rect x="10.5" y="3" width="6.5" height="6.2" rx="0.5" fill="#d8d9dd" stroke="#b6b8be" strokeWidth={LINE} />
      <rect x="17.8" y="3" width="6.5" height="6.2" rx="0.5" fill="#dfe0e4" stroke="#b6b8be" strokeWidth={LINE} />
      <rect x="17.5" y="15.5" width="7.2" height="7.2" rx="0.5" fill="#d5d6da" stroke="#a6a8ae" strokeWidth={LINE} />
      <rect x="19.5" y="23.4" width="3.2" height="5.6" fill="#babcc2" />
      <rect x="24.5" y="21.5" width="6.2" height="6.8" rx="0.5" fill="#cfd1d6" stroke="#9fa1a8" strokeWidth={LINE} />
      <rect x="26.2" y="28.8" width="3" height="6.5" fill="#b4b6bc" />
      {/* Синие перевернувшиеся плитки вдоль правого края */}
      <rect x="26" y="3" width="3.8" height="6.2" rx="0.5" {...lblue(id)} />
      <rect x="31.2" y="2.8" width="5" height="6.8" rx="0.5" {...lblue(id)} />
      <rect x="25.5" y="10.8" width="4.4" height="6.2" rx="0.5" fill="#c7dcf4" stroke={BLUE_EDGE} strokeWidth={LINE} />
      <rect x="32.4" y="11" width="3.6" height="5.4" rx="0.5" {...lblue(id)} />
      <rect x="31.2" y="17.8" width="5" height="6.8" rx="0.5" {...lblue(id)} />
      <rect x="32" y="29.6" width="4.2" height="5.4" rx="0.5" fill="#a8cef6" stroke={BLUE_EDGE} strokeWidth={LINE} />
    </>
  ),
  colorPlanes: (id) => (
    <>
      <defs>
        <linearGradient id={`${id}-r`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#e87b74" stopOpacity="0.68" />
          <stop offset="1" stopColor="#d9544d" stopOpacity="0.68" />
        </linearGradient>
        <linearGradient id={`${id}-g`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#8ed36c" stopOpacity="0.64" />
          <stop offset="1" stopColor="#62b444" stopOpacity="0.64" />
        </linearGradient>
        <linearGradient id={`${id}-b`} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#75bef7" stopOpacity="0.64" />
          <stop offset="1" stopColor="#4c9bf0" stopOpacity="0.64" />
        </linearGradient>
      </defs>
      {/* Три полупрозрачные перспективные RGB-плоскости (красная, зелёная, синяя), как у Keynote 14.5. */}
      <path d="M2.5 8.5 L21.5 10.5 L21.5 27.5 L2.5 29.5 Z" fill={`url(#${id}-r)`} stroke="#c84c45" strokeWidth="0.6" strokeLinejoin="round" />
      <path d="M7.5 5.5 L28.5 8.2 L28.5 29.8 L7.5 32.5 Z" fill={`url(#${id}-g)`} stroke="#529e38" strokeWidth="0.6" strokeLinejoin="round" />
      <path d="M12.5 2.5 L35.5 5.8 L35.5 32.2 L12.5 35.5 Z" fill={`url(#${id}-b)`} stroke="#4285cf" strokeWidth="0.6" strokeLinejoin="round" />
    </>
  ),
  fall: (id) => (
    <>
      {fills(id)}
      <rect x="6" y="2" width="26" height="22" rx="1.5" {...blue(id)} />
      <path d="M2 16 L36 16 L32 36 L6 36 Z" {...card(id)} />
    </>
  ),
};

/** Значок перехода: свой рисунок у каждого эффекта. */
export function TransitionEffectIcon({ effect }: { effect: TransitionKind }) {
  const id = `fx${useId().replace(/[^a-zA-Z0-9_-]/g, "")}`;
  return (
    <svg className="effect-block__icon effect-block__icon--drawn" data-effect={effect} viewBox="0 0 38 38" aria-hidden>
      {TRANSITION_ICONS[effect](id)}
    </svg>
  );
}

/** Значок «Несколько эффектов» в инспекторе Keynote 14.5: три серые точки в ряд. */
export function MultipleEffectsIcon() {
  return (
    <svg className="effect-block__icon effect-block__icon--drawn" data-effect="multiple" viewBox="0 0 38 38" aria-hidden>
      <circle cx="5.5" cy="19" r="4.7" fill="#a1a1a0" />
      <circle cx="19" cy="19" r="4.7" fill="#a1a1a0" />
      <circle cx="32.5" cy="19" r="4.7" fill="#a1a1a0" />
    </svg>
  );
}
