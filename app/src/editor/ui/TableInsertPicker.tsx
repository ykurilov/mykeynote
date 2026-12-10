// Окошко кнопки «Таблица» на панели инструментов, как у Keynote: страница на каждый стиль
// таблицы темы, на странице четыре вида таблицы 2×2, внизу точки страниц, по бокам стрелки.
// Образцы рисуются из стиля темы; размеры — по замеру Keynote 02.12 (окошко 240×186,
// образец 80×58, линии 1 пт, разделители заголовков до 3 пт).
import { useId, useState } from "react";
import type { Fill } from "../../bindings/Fill";
import type { Stroke } from "../../bindings/Stroke";
import type { TableStyle } from "../../bindings/TableStyle";
import { TABLE_KINDS, type TableKind, type TableKindInfo } from "../logic/tableKinds";

const W = 80;
const H = 58;

const solid = (f: Fill | undefined) => (f?.type === "solid" ? f.color : f?.type === "linearGradient" ? f.stops[0]?.color : undefined);
const visible = (s: Stroke | undefined) => (s && s.width > 0 ? s : undefined);
const dashOf = (s: Stroke) => (s.dash === "dot" || s.dash === "roundDot" ? "1 1.5" : s.dash === "dash" || s.dash === "longDash" ? "3 2" : undefined);

type Line = { x1: number; y1: number; x2: number; y2: number; stroke: Stroke; width: number };

function TableSample({ style, info }: { style: TableStyle; info: TableKindInfo }) {
  const { sampleColumns: cols, sampleRows: rows, headerRows: hr, headerColumns: hc, footerRows: fr } = info;
  const cw = W / cols;
  const rh = H / rows;
  const look = style.look;
  const fillAt = (r: number, c: number) => {
    if (r < hr) return solid(look.headerRowFill) ?? solid(look.bodyFill);
    if (r >= rows - fr) return solid(look.footerFill) ?? solid(look.bodyFill);
    if (c < hc) return solid(look.headerColumnFill) ?? solid(look.bodyFill);
    if (style.alternatingRows && (r - hr) % 2 === 1) return style.alternatingRows;
    return solid(look.bodyFill);
  };
  const grid = visible(style.grid);
  const g = style.gridlines;
  const lines: Line[] = [];
  if (grid) {
    for (let r = 1; r < rows; r++) {
      const on = r < hr ? g.headerRows : r > rows - fr ? g.footerRows : g.bodyHorizontal;
      if (on) lines.push({ x1: 0, y1: r * rh, x2: W, y2: r * rh, stroke: grid, width: 1 });
    }
    for (let c = 1; c < cols; c++) {
      const on = c < hc ? g.headerColumns : g.bodyVertical;
      if (on) lines.push({ x1: c * cw, y1: 0, x2: c * cw, y2: H, stroke: grid, width: 1 });
    }
  }
  const sep = visible(look.separator);
  if (sep) {
    const width = Math.min(3, Math.max(1, sep.width));
    if (hr) lines.push({ x1: 0, y1: hr * rh, x2: W, y2: hr * rh, stroke: sep, width });
    if (fr) lines.push({ x1: 0, y1: (rows - fr) * rh, x2: W, y2: (rows - fr) * rh, stroke: sep, width });
    if (hc) lines.push({ x1: hc * cw, y1: hr * rh, x2: hc * cw, y2: (rows - fr) * rh, stroke: sep, width });
  }
  const edge = visible(style.outline) ?? grid;
  const shade = useId();
  return (
    <svg className="table-insert__sample" width={W} height={H} viewBox={`0 0 ${W} ${H}`} data-grid={`${cols}x${rows}`} aria-hidden>
      {/* Образцы Keynote к низу темнеют примерно на 9 % — поверх заливок ячеек. */}
      <defs>
        <linearGradient id={shade} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#000" stopOpacity="0" />
          <stop offset="1" stopColor="#000" stopOpacity="0.09" />
        </linearGradient>
      </defs>
      <rect width={W} height={H} fill="#fff" />
      {Array.from({ length: rows }, (_, r) =>
        Array.from({ length: cols }, (_, c) => {
          const f = fillAt(r, c);
          return f ? <rect key={`${r}-${c}`} x={c * cw} y={r * rh} width={cw} height={rh} fill={f} /> : null;
        }),
      )}
      <rect width={W} height={H} fill={`url(#${CSS.escape(shade)})`} />
      {lines.map((l, i) => (
        <line key={i} x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2} stroke={l.stroke.color} strokeWidth={l.width} strokeDasharray={l.width === 1 ? dashOf(l.stroke) : undefined} />
      ))}
      {edge ? <rect x={0.5} y={0.5} width={W - 1} height={H - 1} fill="none" stroke={edge.color} strokeWidth={1} /> : null}
    </svg>
  );
}

// Стрелка страниц у Keynote — 8,5×15 пт вместе с линией (замер 02.12).
const pageArrow = (back: boolean) => (
  <svg width="9" height="15" viewBox="0 0 9 15" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={back ? "M7.75 0.75 1 7.5l6.75 6.75" : "M1.25 0.75 8 7.5l-6.75 6.75"} />
  </svg>
);

export function TableInsertPicker({ styles, onPick }: { styles: readonly TableStyle[]; onPick: (style: TableStyle, kind: TableKind) => void }) {
  const [page, setPage] = useState(0);
  if (!styles.length) return null;
  const current = Math.min(page, styles.length - 1);
  const style = styles[current];
  const turn = (step: number) => setPage((current + step + styles.length) % styles.length);
  return (
    <div className="table-insert">
      {styles.length > 1 ? (
        <>
          <button className="table-insert__page table-insert__page--back" aria-label="Предыдущая страница" onClick={() => turn(-1)}>
            {pageArrow(true)}
          </button>
          <button className="table-insert__page table-insert__page--next" aria-label="Следующая страница" onClick={() => turn(1)}>
            {pageArrow(false)}
          </button>
        </>
      ) : null}
      <div className="table-insert__grid">
        {TABLE_KINDS.map((info) => (
          <button key={info.kind} className="table-insert__tile" aria-label={info.label} title={info.label} onClick={() => onPick(style, info.kind)}>
            <TableSample style={style} info={info} />
          </button>
        ))}
      </div>
      {styles.length > 1 ? (
        <div className="table-insert__dots" role="radiogroup" aria-label="Страницы">
          {styles.map((_, i) => (
            <button key={i} role="radio" className="table-insert__dot" aria-label={`Страница ${i + 1}`} aria-checked={i === current} onClick={() => setPage(i)} />
          ))}
        </div>
      ) : null}
    </div>
  );
}
