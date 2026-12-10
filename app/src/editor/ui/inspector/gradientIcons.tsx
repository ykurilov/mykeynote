// Значки рядов градиента, нарисованные заново по смыслу кнопок Keynote.
import { useId } from "react";

const line = { fill: "none", stroke: "currentColor", strokeWidth: 1.3, strokeLinecap: "round", strokeLinejoin: "round" } as const;

/** Изогнутая стрелка в обе стороны: обмен двух цветов. */
export const SwapColorsIcon = () => (
  <svg width="10" height="24" viewBox="0 0 10 24" aria-hidden>
    <path d="M3 2.5c3.6 2 5.4 5.4 5.4 9.5S6.6 19.5 3 21.5" {...line} />
    <path d="M2.6 5.3 3 2.5l2.8.4M2.6 18.7 3 21.5l2.8-.4" {...line} />
  </svg>
);

/** Обратить порядок точек, как у Keynote: два штриха с флажками-полустрелками, верхний вправо, нижний влево. */
export const ReverseIcon = () => (
  <svg width="11" height="13" viewBox="0 0 11 13" aria-hidden>
    <path d="M0 4.5h11v1H0zM5.5 0 11 5.5H5.5zM0 7.5h11v1H0zM5.5 13 0 7.5h5.5z" fill="currentColor" />
  </svg>
);

export const ArrowDownIcon = () => (
  <svg width="10" height="12" viewBox="0 0 10 12" aria-hidden>
    <path d="M5 1v10M1.2 7.2 5 11l3.8-3.8" {...line} />
  </svg>
);

export const ArrowRightIcon = () => (
  <svg width="12" height="10" viewBox="0 0 12 10" aria-hidden>
    <path d="M1 5h10M7.2 1.2 11 5 7.2 8.8" {...line} />
  </svg>
);

/** Квадрат с линейным или радиальным переходом: вид градиента. Как у Keynote: 13 pt, рамка в 1 pt почти без скругления, тёмная и на выбранной кнопке. */
export function GradientKindIcon({ radial }: { radial?: boolean }) {
  const id = useId();
  return (
    <svg width="13" height="13" viewBox="0 0 13 13" aria-hidden>
      <defs>
        {radial ? (
          <radialGradient id={id} cx="0.55" cy="0.55" r="0.62">
            <stop offset="0" stopColor="#fff" />
            <stop offset="0.25" stopColor="#fff" />
            <stop offset="1" stopColor="#4a4a4c" />
          </radialGradient>
        ) : (
          <linearGradient id={id} x1="0" y1="0" x2="1" y2="1">
            <stop offset="0" stopColor="#4a4a4c" />
            <stop offset="1" stopColor="#fff" />
          </linearGradient>
        )}
      </defs>
      <rect x="0.5" y="0.5" width="12" height="12" rx="0.5" fill={`url(#${id})`} stroke="#1d1d1f" strokeWidth="1" />
    </svg>
  );
}
