// Образцы фигур для меню «Фигура».
import type { ShapeKind } from "../logic/objects";

function starPath(points: number, inner: number): string {
  const pts: string[] = [];
  for (let i = 0; i < points * 2; i++) {
    const r = i % 2 === 0 ? 18 : 18 * inner;
    const a = (Math.PI * i) / points - Math.PI / 2;
    pts.push(`${20 + r * Math.cos(a)},${21 + r * Math.sin(a)}`);
  }
  return `M${pts.join("L")}Z`;
}

function polygonPath(sides: number): string {
  const pts: string[] = [];
  for (let i = 0; i < sides; i++) {
    const a = (2 * Math.PI * i) / sides - Math.PI / 2;
    pts.push(`${20 + 18 * Math.cos(a)},${21 + 18 * Math.sin(a)}`);
  }
  return `M${pts.join("L")}Z`;
}

export function ShapePreview({ kind, color }: { kind: ShapeKind; color: string }) {
  const fill = { fill: color };
  return (
    <svg width="40" height="40" viewBox="0 0 40 40" aria-hidden>
      {kind === "rectangle" ? <rect x="3" y="3" width="34" height="34" {...fill} /> : null}
      {kind === "roundedRectangle" ? <rect x="3" y="3" width="34" height="34" rx="7" {...fill} /> : null}
      {kind === "ellipse" ? <circle cx="20" cy="20" r="17" {...fill} /> : null}
      {kind === "triangle" ? <path d="M20 3L37 37H3Z" {...fill} /> : null}
      {kind === "diamond" ? <path d="M20 2L38 20L20 38L2 20Z" {...fill} /> : null}
      {kind === "pentagon" ? <path d={polygonPath(5)} {...fill} /> : null}
      {kind === "star" ? <path d={starPath(5, 0.45)} {...fill} /> : null}
      {kind === "arrow" ? <path d="M3 13H22V5L37 20L22 35V27H3Z" {...fill} /> : null}
      {kind === "line" ? <path d="M5 35L35 5" stroke="currentColor" strokeWidth="2.5" /> : null}
      {kind === "curve" ? (
        // Как у Keynote: кривая «Пера» с узлами — квадратики на концах, зелёная точка на изгибе.
        <>
          <path d="M4 36C4 8 14 4 36 4" fill="none" stroke="currentColor" strokeWidth="1.6" />
          <rect x="2" y="34" width="4" height="4" fill="#fff" stroke="currentColor" strokeWidth="0.8" />
          <rect x="34" y="2" width="4" height="4" fill="#fff" stroke="currentColor" strokeWidth="0.8" />
          <circle cx="10.3" cy="11" r="2.2" fill="#8fd16a" stroke="#6fb04a" strokeWidth="0.5" />
        </>
      ) : null}
      {kind === "arrowLine" ? (
        <>
          <path d="M5 35L32 8" stroke="currentColor" strokeWidth="2.5" />
          <path d="M35 5L24 9L31 16Z" fill="currentColor" />
        </>
      ) : null}
    </svg>
  );
}

/** Виды, у которых здесь есть свой рисунок (остальные окно рисует по контуру). */
ShapePreview.kinds = new Set<ShapeKind>(["rectangle", "roundedRectangle", "ellipse", "triangle", "diamond", "pentagon", "star", "arrow", "line", "curve", "arrowLine"]);
