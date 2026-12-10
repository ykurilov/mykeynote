// Свои значки. Значки панели инструментов срисованы по меркам Keynote:
// поле 20×18 точек, центр — по центру кнопки, линии 1 точка (цвет — currentColor).
import type { ReactNode } from "react";

const Svg = ({ children, size = 22 }: { children: ReactNode; size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    {children}
  </svg>
);

/** Значок панели инструментов: 20×18 точек, как в Keynote. */
const Tb = ({ children }: { children: ReactNode }) => (
  <svg className="tool__svg" width={20} height={18} viewBox="0 0 20 18" fill="none" stroke="currentColor" strokeWidth={1} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    {children}
  </svg>
);

/** Общая рамка значков-прямоугольников Keynote. */
const Frame = () => <rect x="3" y="3.1" width="14" height="10.9" rx="2.2" />;

export const ToolbarIcon = {
  view: () => (
    <Tb>
      <Frame />
      <path d="M7.9 3.1v10.9" />
      <path d="M4.6 5.9h1.8M4.6 7.4h1.8M4.6 8.9h1.8" strokeWidth={0.7} strokeLinecap="butt" />
    </Tb>
  ),
  addSlide: () => (
    <Tb>
      <Frame />
      <path d="M7.1 8.55h5.9M10 5.6v5.9" />
    </Tb>
  ),
  play: () => (
    <Tb>
      <path d="M5.4 3.6v9.2q0 .6.5.3l8-4.4q.5-.3 0-.6l-8-4.4q-.5-.3-.5.3z" fill="currentColor" strokeWidth={0.6} />
    </Tb>
  ),
  table: () => (
    <Tb>
      <Frame />
      <path d="M3 6.5h14M3 10.2h14M10 3.1v10.9" />
    </Tb>
  ),
  /** Круг с долей, как кнопка «Диаграмма» Keynote. */
  chart: () => (
    <Tb>
      <circle cx="10" cy="8.6" r="6.1" />
      <path d="M10 2.5v6.1l5.2 3.1" />
      <path d="M11.3 3.9v4.2l3.6 2.1q1-2.5-.4-4.6t-3.2-1.7z" strokeWidth={0.9} />
    </Tb>
  ),
  text: () => (
    <Tb>
      <path d="M2.7 6.6V5.1q0-2 2-2h10q2 0 2 2v1.5M2.7 10.4v1.5q0 2 2 2h10q2 0 2-2v-1.5" />
      <path d="M2.7 7.9v1M16.7 7.9v1" strokeWidth={1.2} strokeLinecap="butt" />
      <path d="M7.4 11.3L10 5.5l2.6 5.8M8.3 9.4h3.4" strokeWidth={0.8} />
    </Tb>
  ),
  shape: () => (
    <Tb>
      <mask id="tb-shape-mask">
        <rect width="20" height="18" fill="#fff" />
        <rect x="7.2" y="4.4" width="10.3" height="10.7" rx="1.8" fill="#000" />
      </mask>
      <circle cx="8.6" cy="6.7" r="5" mask="url(#tb-shape-mask)" />
      <rect x="7.7" y="4.9" width="9.3" height="9.7" rx="1.5" />
    </Tb>
  ),
  media: () => (
    <Tb>
      <Frame />
      <circle cx="7.1" cy="7.2" r="1.35" fill="currentColor" stroke="none" />
      <path d="M3 10.6l2.9-1.1 3.5 1.2 2.5-2.8 5.1 2.9V14H3z" fill="currentColor" strokeWidth={0.5} />
    </Tb>
  ),
  comment: () => (
    <Tb>
      <path d="M5 3.1h10Q17 3.1 17 5.1v6.4Q17 13.5 15 13.5H8.6L5.6 16.2V13.5H5Q3 13.5 3 11.5V5.1Q3 3.1 5 3.1z" />
      <path d="M6.2 6.6h7.6M6.2 9.4h5" strokeWidth={0.8} />
    </Tb>
  ),
  /** Кисть Keynote чуть меньше нашей прежней: 12,5×14,5 точки (замер fz26). */
  format: () => (
    <Tb>
      <g transform="translate(10 8.6) scale(0.93) translate(-10 -8.6)">
        <path d="M10.3 0.7L16.4 6.8 12 12.9 9.6 10.7 7 14.5Q5.6 16.2 4 14.9 2.9 13.6 4.4 11.3L7.8 9 6.3 7.5 7.2 5.9 8.9 5.6 9.2 1.6Q9.4 0.6 10.3 0.7z" />
        <path d="M7 6.3L12 11.8M12.5 7.6L14.5 5.6" />
        <circle cx="5.6" cy="13.3" r="0.6" fill="currentColor" stroke="none" />
      </g>
    </Tb>
  ),
  /**
   * Два скруглённых ромба Keynote: весь значок 17,5×13,5 точки, задний сдвинут
   * вправо на 4 и виден только снаружи переднего (замер fz26). Маска — передний
   * ромб с заливкой и обводкой: задняя линия кончается ровно у его края, без щелей.
   */
  animate: () => (
    <Tb>
      <mask id="tb-anim-mask" maskUnits="userSpaceOnUse" x="0" y="0" width="20" height="18">
        <rect width="20" height="18" fill="#fff" stroke="none" />
        <rect x="3.05" y="3.35" width="9.9" height="9.9" rx="1.8" transform="rotate(45 8 8.3)" fill="#000" stroke="#000" />
      </mask>
      {/* Маска на обёртке без поворота: у повёрнутого ромба она бы повернулась вместе с ним. */}
      <g mask="url(#tb-anim-mask)">
        <rect x="7.05" y="3.35" width="9.9" height="9.9" rx="1.8" transform="rotate(45 12 8.3)" />
      </g>
      <rect x="3.05" y="3.35" width="9.9" height="9.9" rx="1.8" transform="rotate(45 8 8.3)" />
    </Tb>
  ),
  document: () => (
    <Tb>
      <Frame />
      <rect x="5.6" y="5.6" width="8.5" height="5.8" fill="currentColor" stroke="none" />
    </Tb>
  ),
  chevron: () => (
    <svg className="tool__chevron" width={7.5} height={5} viewBox="0 0 7.5 5" fill="none" stroke="currentColor" strokeWidth={1.25} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d="M.7 1.1l3.05 2.8 3.05-2.8" />
    </svg>
  ),
  /** » — кнопка спрятанных кнопок в узком окне, как у macOS. */
  overflow: () => (
    <svg width={11} height={9} viewBox="0 0 11 9" fill="none" stroke="currentColor" strokeWidth={1.4} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d="M1.5 1l3.5 3.5L1.5 8M6 1l3.5 3.5L6 8" />
    </svg>
  ),
};

export const Icon = {
  chevron: () => (
    <Svg size={10}>
      <path d="M6 9l6 6 6-6" strokeWidth={3} />
    </Svg>
  ),
  alignLeft: () => (
    <Svg size={16}>
      <path d="M4 6h16M4 10h10M4 14h16M4 18h10" />
    </Svg>
  ),
  alignCenter: () => (
    <Svg size={16}>
      <path d="M4 6h16M7 10h10M4 14h16M7 18h10" />
    </Svg>
  ),
  alignRight: () => (
    <Svg size={16}>
      <path d="M4 6h16M10 10h10M4 14h16M10 18h10" />
    </Svg>
  ),
  alignJustify: () => (
    <Svg size={16}>
      <path d="M4 6h16M4 10h16M4 14h16M4 18h16" />
    </Svg>
  ),
  vTop: () => (
    <Svg size={16}>
      <path d="M4 4h16M12 8v12M8 12l4-4 4 4" />
    </Svg>
  ),
  vMiddle: () => (
    <Svg size={16}>
      <path d="M4 12h16M12 3v5M12 16v5M9 6l3 2 3-2M9 18l3-2 3 2" />
    </Svg>
  ),
  vBottom: () => (
    <Svg size={16}>
      <path d="M4 20h16M12 4v12M8 12l4 4 4-4" />
    </Svg>
  ),
  bullets: () => (
    <Svg size={16}>
      <circle cx="5" cy="7" r="1.2" fill="currentColor" />
      <circle cx="5" cy="12" r="1.2" fill="currentColor" />
      <circle cx="5" cy="17" r="1.2" fill="currentColor" />
      <path d="M9 7h11M9 12h11M9 17h11" />
    </Svg>
  ),
  numbers: () => (
    <Svg size={16}>
      <path d="M4 5.5l1.5-1v5M3.8 13.5c.4-1 2.6-1 2.6.3 0 1.1-2.6 2.2-2.6 3.2h2.8M9 7h11M9 12h11M9 17h11" />
    </Svg>
  ),
  front: () => (
    <Svg size={16}>
      <rect x="9" y="9" width="11" height="11" rx="1" />
      <rect x="4" y="4" width="11" height="11" rx="1" fill="currentColor" />
    </Svg>
  ),
  back: () => (
    <Svg size={16}>
      <rect x="4" y="4" width="11" height="11" rx="1" fill="currentColor" />
      <rect x="9" y="9" width="11" height="11" rx="1" fill="var(--panel)" />
    </Svg>
  ),
};

/** Значок инспектора: поле 16×12 точек, линии 1 точка, как в Keynote. */
const In = ({ children, w = 16, h = 12 }: { children: ReactNode; w?: number; h?: number }) => (
  <svg width={w} height={h} viewBox={`0 0 ${w} ${h}`} fill="none" stroke="currentColor" strokeWidth={1} aria-hidden>
    {children}
  </svg>
);

const lines = (rows: [number, number][]) => rows.map(([x1, x2], i) => <path key={i} d={`M${x1} ${1.5 + i * 3}H${x2}`} />);

/** Стопка слоёв: три ромба, закрашен нижний или верхний. */
const Layers = ({ count, filled }: { count: 2 | 3; filled: "top" | "bottom" }) => {
  const ys = count === 3 ? [2, 5, 8] : [3, 7];
  return (
    <svg width={18} height={16} viewBox="0 0 18 16" stroke="currentColor" strokeWidth={1.1} strokeLinejoin="round" aria-hidden>
      {[...ys].reverse().map((y, i) => {
        const isTop = i === ys.length - 1;
        const fill = (filled === "top" && isTop) || (filled === "bottom" && i === 0);
        return <path key={y} d={`M9 ${y}l7 3.2-7 3.2-7-3.2z`} fill={fill ? "currentColor" : "var(--insp-control)"} />;
      })}
    </svg>
  );
};

export const InspIcon = {
  alignLeft: () => <In>{lines([[1, 15], [1, 10], [1, 15], [1, 10]])}</In>,
  alignCenter: () => <In>{lines([[1, 15], [3.5, 12.5], [1, 15], [3.5, 12.5]])}</In>,
  alignRight: () => <In>{lines([[1, 15], [6, 15], [1, 15], [6, 15]])}</In>,
  alignJustify: () => <In>{lines([[1, 15], [1, 15], [1, 15], [1, 15]])}</In>,
  // Как у Keynote: строки по левому краю, нижняя короче; треугольник справа от строк («уменьшить») или слева («увеличить»).
  indentLess: () => (
    <In>
      {lines([[1, 10], [1, 10], [1, 10], [1, 6]])}
      <path d="M15 4.1 12 6 15 7.9z" fill="currentColor" stroke="none" />
    </In>
  ),
  // Как у Keynote: знак абзаца и стрелки в обе стороны под ним.
  paragraphDirection: () => (
    <In>
      <path d="M9 1v6M11.5 1v6M11.5 1H7.5a2 2 0 0 0 0 4H9" />
      <path d="M2 10h12M4 8.3 2 10l2 1.7M12 8.3l2 1.7-2 1.7" />
    </In>
  ),
  indentMore: () => (
    <In>
      {lines([[6, 15], [6, 15], [6, 15], [6, 11]])}
      <path d="M1 4.1 4 6 1 7.9z" fill="currentColor" stroke="none" />
    </In>
  ),
  vTop: () => (
    <In w={12} h={12}>
      <path d="M1.5 1.5h9M6 3.5v8M3.5 6 6 3.5 8.5 6" />
    </In>
  ),
  vMiddle: () => (
    <In w={12} h={14}>
      <path d="M1.5 7h9M6 .5v4.5M6 9v4.5M3.8 2.8 6 5l2.2-2.2M3.8 11.2 6 9l2.2 2.2" />
    </In>
  ),
  vBottom: () => (
    <In w={12} h={12}>
      <path d="M1.5 10.5h9M6 .5v8M3.5 6 6 8.5 8.5 6" />
    </In>
  ),
  layerBack: () => <Layers count={3} filled="bottom" />,
  layerFront: () => <Layers count={3} filled="top" />,
  layerBackward: () => <Layers count={2} filled="bottom" />,
  layerForward: () => <Layers count={2} filled="top" />,
  chevronDown: () => (
    <svg width={13} height={8} viewBox="0 0 13 8" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d="M1.5 1.5l5 5 5-5" />
    </svg>
  ),
  chevronRight: () => (
    <svg width={8} height={13} viewBox="0 0 8 13" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
      <path d="M1.5 1.5l5 5-5 5" />
    </svg>
  ),
};
