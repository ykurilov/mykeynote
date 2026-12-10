// Значки кнопок для листа «Настроить панель инструментов». Нарисованы вручную по снимку окна Keynote:
// поле 20×18 точек, линия 1 точка, цвет — currentColor (кроме «Цвета»).
import { cloneElement, type ReactElement, type ReactNode } from "react";

const Tb = ({ children, shrink = false }: { children: ReactNode; shrink?: boolean }) => (
  <svg className="tool__svg" width={20} height={18} viewBox="0 0 20 18" fill="none" stroke="currentColor" strokeWidth={0.85} strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    {shrink ? <g transform="translate(10 9) scale(0.9) translate(-10 -9)">{children}</g> : children}
  </svg>
);

const FONT = '-apple-system, "SF Pro Text", "Helvetica Neue", sans-serif';
const Letters = ({ x, y, size, children }: { x: number; y: number; size: number; children: string }) => (
  <text x={x} y={y} fontFamily={FONT} fontSize={size} fill="currentColor" stroke="none">{children}</text>
);

const drawn: Record<string, () => ReactNode> = {
  chart: () => (
    <Tb>
      <circle cx="10" cy="9" r="5.6" />
      <path d="M10 3.4V9l4 4" strokeWidth={0.9} />
    </Tb>
  ),
  comment: () => (
    <Tb>
      <path d="M5.2 3h9.6q2 0 2 2v4.6q0 2-2 2H10.7L7.4 14.9v-3.3H5.2q-2 0-2-2V5q0-2 2-2z" />
      <path d="M6.4 5.6h7.2M6.4 7.7h5" strokeWidth={0.8} />
    </Tb>
  ),
  share: () => (
    <Tb>
      <path d="M7 7H5.6q-1 0-1 1v5.4q0 1 1 1h8.8q1 0 1-1V8q0-1-1-1H13" />
      <path d="M10 10.6V2.8M7.6 5.1L10 2.7l2.4 2.4" />
    </Tb>
  ),
  playWindow: () => (
    <Tb>
      <path d="M6.2 5V4q0-1.4 1.4-1.4h8q1.4 0 1.4 1.4v6q0 1.4-1.4 1.4H15" />
      <rect x="3" y="5.4" width="11.2" height="9" rx="1.6" />
      <path d="M7.4 7.7v4.4l3.7-2.2z" fill="currentColor" strokeWidth={0.6} />
    </Tb>
  ),
  rehearse: () => (
    <Tb>
      <mask id="cat-rehearse">
        <rect width="20" height="18" fill="#fff" />
        <path d="M8 6.2v5.6l4.8-2.8z" fill="#000" />
      </mask>
      <rect x="3" y="3" width="14" height="12" rx="2.4" fill="currentColor" stroke="none" mask="url(#cat-rehearse)" />
    </Tb>
  ),
  objectList: () => (
    <Tb>
      <path d="M3.6 4.5h.01M3.6 9h.01M3.6 13.5h.01" strokeWidth={1.4} />
      <path d="M7 4.5h9.5M7 9h9.5M7 13.5h9.5" strokeWidth={0.9} />
    </Tb>
  ),
  layouts: () => (
    <Tb>
      <rect x="3" y="3.2" width="14" height="11.6" rx="2" />
      <rect x="5.2" y="5.3" width="9.6" height="3.1" rx="0.7" strokeWidth={0.8} />
      <rect x="5.2" y="9.6" width="9.6" height="3.1" rx="0.7" strokeWidth={0.8} />
    </Tb>
  ),
  skip: () => (
    <Tb>
      <path d="M4.6 11.4q.6-5.2 5.6-5.2 2.4 0 3.8 1.4" strokeWidth={1.1} />
      <path d="M13.2 6.3l2.6 1.4-2.2 1.9z" fill="currentColor" strokeWidth={0.5} />
      <circle cx="8.4" cy="11" r="1.7" fill="currentColor" stroke="none" />
    </Tb>
  ),
  record: () => (
    <Tb>
      <circle cx="10" cy="9" r="6" />
      <circle cx="10" cy="9" r="2.4" fill="currentColor" stroke="none" />
    </Tb>
  ),
  forward: () => (
    <Tb>
      <path d="M7.95 9.25L3.6 11.9L10 15.8L16.4 11.9L12.05 9.25" />
      <path d="M3.6 6.6L10 2.7L16.4 6.6L10 10.5z" fill="currentColor" strokeWidth={0.6} />
    </Tb>
  ),
  backward: () => (
    <Tb>
      <path d="M3.6 11.9L7.95 9.25L10 10.5L12.05 9.25L16.4 11.9L10 15.8z" fill="currentColor" strokeWidth={0.6} />
      <path d="M3.6 6.6L10 2.7L16.4 6.6L10 10.5z" />
    </Tb>
  ),
  front: () => (
    <Tb>
      <path d="M6 10.66L3.6 12.1L10 16L16.4 12.1L14 10.66" />
      <path d="M6 7.74L3.6 9.2L10 13.1L16.4 9.2L14 7.74" />
      <path d="M3.6 6.3L10 2.4L16.4 6.3L10 10.2z" fill="currentColor" strokeWidth={0.6} />
    </Tb>
  ),
  back: () => (
    <Tb>
      <path d="M6 10.66L10 13.1L14 10.66L16.4 12.1L10 16L3.6 12.1z" fill="currentColor" strokeWidth={0.6} />
      <path d="M6 7.74L3.6 9.2L10 13.1L16.4 9.2L14 7.74" />
      <path d="M3.6 6.3L10 2.4L16.4 6.3L10 10.2z" />
    </Tb>
  ),
  flipH: () => (
    <Tb>
      <path d="M5.5 2.6h9M5.5 2.6l1.4-1.2M5.5 2.6l1.4 1.2M14.5 2.6l-1.4-1.2M14.5 2.6l-1.4 1.2" strokeWidth={0.7} />
      <path d="M9.3 6.2v7.6H4.2z" strokeWidth={0.9} />
      <path d="M10.7 6.2v7.6h5.1z" strokeWidth={0.9} />
    </Tb>
  ),
  flipV: () => (
    <Tb>
      <path d="M15.4 3.6v10.8M15.4 3.6l-1.2 1.3M15.4 3.6l1.2 1.3M15.4 14.4l-1.2-1.3M15.4 14.4l1.2-1.3" strokeWidth={0.7} />
      <path d="M4 8.3h8V3.8z" strokeWidth={0.9} />
      <path d="M4 9.7h8v4.5z" strokeWidth={0.9} />
    </Tb>
  ),
  group: () => (
    <Tb>
      <rect x="4.2" y="3.1" width="11" height="11.2" rx="2.2" strokeWidth={0.8} />
      <path d="M6.7 10V7.6q0-1.8 1.8-1.8h2" strokeWidth={0.9} />
      <rect x="8.1" y="6.9" width="5.1" height="5.2" rx="1.1" fill="currentColor" strokeWidth={0.5} />
    </Tb>
  ),
  ungroup: () => (
    <Tb>
      <path d="M4.75 3.7h.01M14.8 3.7h.01M4.75 13.7h.01M14.8 13.7h.01" strokeWidth={1.5} />
      <path d="M6.7 10V7.6q0-1.8 1.8-1.8h2" strokeWidth={0.9} />
      <rect x="8.1" y="6.9" width="5.1" height="5.2" rx="1.1" fill="currentColor" strokeWidth={0.5} />
    </Tb>
  ),
  fontBigger: () => (
    <Tb>
      <Letters x={2.6} y={13.2} size={11.5}>A</Letters>
      <path d="M12.6 6.6h3.4M14.3 4.9v3.4" strokeWidth={0.8} />
    </Tb>
  ),
  fontSmaller: () => (
    <Tb>
      <Letters x={2.6} y={13.2} size={11.5}>A</Letters>
      <path d="M12.6 6.6h3.4" strokeWidth={0.8} />
    </Tb>
  ),
  superscript: () => (
    <Tb>
      <Letters x={3.6} y={13.4} size={11.5}>A</Letters>
      <Letters x={12.4} y={7.6} size={6}>1</Letters>
    </Tb>
  ),
  subscript: () => (
    <Tb>
      <Letters x={3.6} y={12.4} size={11.5}>A</Letters>
      <Letters x={12.4} y={15.4} size={6}>1</Letters>
    </Tb>
  ),
  outdent: () => (
    <Tb>
      <path d="M3 3.8h14M7.6 7h9.4M7.6 10.2h9.4M3 13.4h14" strokeWidth={0.8} />
      <path d="M6.6 8.6l-3 1.6 3 1.6z" fill="currentColor" strokeWidth={0.5} transform="translate(0 -1.6)" />
    </Tb>
  ),
  indent: () => (
    <Tb>
      <path d="M3 3.8h14M7.6 7h9.4M7.6 10.2h9.4M3 13.4h14" strokeWidth={0.8} />
      <path d="M3.4 7l3 1.6-3 1.6z" fill="currentColor" strokeWidth={0.5} />
    </Tb>
  ),
  connect: () => (
    <Tb>
      <rect x="3.2" y="10.8" width="3.6" height="3.6" rx="0.9" />
      <circle cx="15" cy="4.6" r="1.9" />
      <path d="M6.8 11.6l2-.2q1.4-.2 1.8-1.6l.4-1.6q.5-1.8 2.3-2.2" />
    </Tb>
  ),
  copyStyle: () => (
    <Tb>
      <circle cx="8.6" cy="10" r="4.2" strokeWidth={0.9} />
      <path d="M7.1 11.5L11.3 6.9l1.2 1.1L8.4 12.4z" fill="currentColor" strokeWidth={0.4} />
      <path d="M11.2 5.9l2.4 2.4" strokeWidth={1.4} />
      <path d="M13.2 4.6l1.1 1.1 1.8-1.5q.5-.6 0-1.2l-.4-.4q-.6-.5-1.2 0z" fill="currentColor" strokeWidth={0.5} />
    </Tb>
  ),
  pasteStyle: () => (
    <Tb>
      <circle cx="8.6" cy="10" r="4.5" fill="currentColor" strokeWidth={0.6} />
      <path d="M7.1 11.5L11.3 6.9l1.2 1.1L8.4 12.4z" fill="#fff" stroke="#fff" strokeWidth={0.4} />
      <path d="M11.2 5.9l2.4 2.4" strokeWidth={1.4} />
      <path d="M13.2 4.6l1.1 1.1 1.8-1.5q.5-.6 0-1.2l-.4-.4q-.6-.5-1.2 0z" fill="currentColor" strokeWidth={0.5} />
    </Tb>
  ),
  guides: () => (
    <Tb>
      <rect x="3" y="3.2" width="14" height="11.6" rx="2" />
      <path d="M3 6.9h14M3 10.6h14M7.7 3.2v11.6M12.3 3.2v11.6" strokeWidth={0.8} />
    </Tb>
  ),
  mask: () => (
    <Tb>
      <path d="M6 1.8v11.2h11.2M2.4 5.4h11.2v11.2" strokeWidth={1.1} />
    </Tb>
  ),
  removeBackground: () => (
    <Tb>
      <rect x="2.6" y="3" width="14.8" height="12" rx="2" />
      <circle cx="10" cy="9" r="3.6" strokeWidth={0.9} />
      <path d="M4.4 12.6l3.6-5.2M7.6 14.8L15 5M12 14.8l4-5.6M4.4 8l3.2-3.8" strokeWidth={0.8} />
    </Tb>
  ),
  lock: () => (
    <Tb>
      <rect x="4.9" y="7.8" width="10.2" height="7.4" rx="1.8" />
      <path d="M7.4 7.8V5.9q0-2.6 2.6-2.6t2.6 2.6v1.9" />
      <path d="M10 10.4v2.2" strokeWidth={1.1} />
    </Tb>
  ),
  unlock: () => (
    <Tb>
      <rect x="3.6" y="8.6" width="8.6" height="6.4" rx="1.6" />
      <path d="M9.4 8.6V5.8q0-2.4 2.5-2.4t2.5 2.4v1.4" />
    </Tb>
  ),
  fonts: () => (
    <Tb>
      <Letters x={2.4} y={13} size={11.5}>Aa</Letters>
    </Tb>
  ),
  link: () => (
    <Tb>
      <circle cx="10" cy="9" r="6" />
      <path d="M6.9 12q.2-3.3 3.6-3.3V6.9l3 2.6-3 2.6v-1.8q-2.2 0-3.6 1.7z" fill="currentColor" strokeWidth={0.6} />
    </Tb>
  ),
  imageAdjust: () => (
    <Tb>
      <path d="M3.4 4.6h13.2M3.4 9h13.2M3.4 13.4h13.2" strokeWidth={0.8} />
      <circle cx="12.2" cy="4.6" r="1.5" fill="#fff" />
      <circle cx="7.4" cy="9" r="1.5" fill="#fff" />
      <circle cx="12.2" cy="13.4" r="1.5" fill="#fff" />
    </Tb>
  ),
  find: () => (
    <Tb>
      <circle cx="8.4" cy="7.8" r="4.6" />
      <path d="M11.8 11.2l4.6 4.6" strokeWidth={1.3} />
    </Tb>
  ),
  print: () => (
    <Tb>
      <path d="M6.2 5.6V3.8q0-1.2 1.2-1.2h5.2q1.2 0 1.2 1.2v1.8" />
      <path d="M6.2 13H4.8q-1.6 0-1.6-1.6V7.4q0-1.8 1.8-1.8h10q1.8 0 1.8 1.8v4q0 1.6-1.6 1.6h-1.4" />
      <rect x="6.2" y="9.4" width="7.6" height="6" rx="1" />
      <path d="M8 11.6h4M8 13.4h4" strokeWidth={0.7} />
      <path d="M14.8 7.6h.01" strokeWidth={1.2} />
    </Tb>
  ),
  colors: () => (
    <Tb>
      <defs>
        <radialGradient id="cat-colors-white" cx="50%" cy="50%" r="50%">
          <stop offset="0" stopColor="#fff" stopOpacity="1" />
          <stop offset="0.5" stopColor="#fff" stopOpacity="0.6" />
          <stop offset="1" stopColor="#fff" stopOpacity="0.05" />
        </radialGradient>
      </defs>
      {["#ff4d4d", "#ffb02e", "#f5e642", "#4cd964", "#2fb7ff", "#6a5cff", "#d94bd9"].map((color, i, all) => {
        const a0 = (i / all.length) * Math.PI * 2 - Math.PI / 2;
        const a1 = ((i + 1) / all.length) * Math.PI * 2 - Math.PI / 2;
        const p = (a: number) => `${(10 + 6.4 * Math.cos(a)).toFixed(2)} ${(9 + 6.4 * Math.sin(a)).toFixed(2)}`;
        return <path key={color} d={`M10 9L${p(a0)}A6.4 6.4 0 0 1 ${p(a1)}z`} fill={color} fillOpacity={0.95} stroke="none" />;
      })}
      <circle cx="10" cy="9" r="6.4" fill="url(#cat-colors-white)" stroke="none" />
    </Tb>
  ),
};

/** Рисунки, уже снятые с образца в натуральную величину, не уменьшаются. */
const NATURAL_SIZE = new Set(["forward", "backward", "front", "back", "group", "ungroup", "copyStyle", "pasteStyle", "colors", "flipH", "flipV", "skip", "fontBigger", "fontSmaller", "superscript", "subscript", "fonts"]);

/** Остальные значки чуть меньше нарисованного: поле как у образца. */
const shrunk = (draw: () => ReactNode) => () => cloneElement(draw() as ReactElement<{ shrink: boolean }>, { shrink: true });

export const CatalogIcon: Record<string, () => ReactNode> = Object.fromEntries(
  Object.entries(drawn).map(([name, draw]) => [name, NATURAL_SIZE.has(name) ? draw : shrunk(draw)]),
);
