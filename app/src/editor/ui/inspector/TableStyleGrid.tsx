// «Стили таблицы» вверху вкладки «Таблица»: 12 стилей темы страницами по 6.
// Миниатюра — таблица 4×5 со строкой заголовка, столбцом заголовка и строкой итогов.
import { useId, useState } from "react";
import type { Fill } from "../../../bindings/Fill";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { TableStyle } from "../../../bindings/TableStyle";
import { updateObjects } from "../../actions";
import { applyTableStyle, currentTableStyle } from "../../logic/tableLook";
import { tableSize } from "../../logic/table";
import { useSelection } from "./common";

const PAGE = 6;
const COLS = 4;
const ROWS = 5;
const W = 63;
const H = 50;

const pageArrow = (back: boolean) => (
  <svg width="7" height="12" viewBox="0 0 7 12" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round" aria-hidden>
    <path d={back ? "M6 1 1 6l5 5" : "M1 1l5 5-5 5"} />
  </svg>
);

const solid = (f: Fill | undefined) => (f?.type === "solid" ? f.color : f?.type === "linearGradient" ? f.stops[0]?.color : undefined);

function TableThumb({ style }: { style: TableStyle }) {
  const cw = W / COLS;
  const rh = H / ROWS;
  const look = style.look;
  const g = style.gridlines;
  const fillAt = (r: number, c: number) => {
    if (r === 0) return solid(look.headerRowFill) ?? solid(look.bodyFill);
    if (r === ROWS - 1) return solid(look.footerFill) ?? solid(look.bodyFill);
    if (c === 0) return solid(look.headerColumnFill) ?? solid(look.bodyFill);
    if (style.alternatingRows && (r - 1) % 2 === 1) return style.alternatingRows;
    return solid(look.bodyFill);
  };
  const line = style.grid && style.grid.width > 0 ? style.grid.color : undefined;
  const lines: { x1: number; y1: number; x2: number; y2: number; color: string; w: number }[] = [];
  const push = (on: boolean, x1: number, y1: number, x2: number, y2: number) => line && on && lines.push({ x1, y1, x2, y2, color: line, w: 1 });
  for (let r = 1; r < ROWS; r++) {
    const part = r === 1 ? g.headerRows : r === ROWS - 1 ? g.footerRows : g.bodyHorizontal;
    push(part, 0, r * rh, W, r * rh);
  }
  for (let c = 1; c < COLS; c++) {
    push(c === 1 ? g.headerColumns : g.bodyVertical, c * cw, 0, c * cw, H);
  }
  const sep = look.separator && look.separator.width > 0 ? look.separator : undefined;
  const outline = style.outline && style.outline.width > 0 ? style.outline : undefined;
  const shade = useId();
  return (
    <svg className="table-thumb" width={W} height={H} viewBox={`0 0 ${W} ${H}`} aria-hidden>
      {/* Миниатюры Keynote к низу темнеют примерно на 9 % — так же, поверх заливок ячеек. */}
      <defs>
        <linearGradient id={shade} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0" stopColor="#000" stopOpacity="0" />
          <stop offset="1" stopColor="#000" stopOpacity="0.09" />
        </linearGradient>
      </defs>
      {Array.from({ length: ROWS }, (_, r) =>
        Array.from({ length: COLS }, (_, c) => {
          const f = fillAt(r, c);
          return f ? <rect key={`${r}-${c}`} x={c * cw} y={r * rh} width={cw} height={rh} fill={f} /> : null;
        }),
      )}
      <rect width={W} height={H} fill={`url(#${CSS.escape(shade)})`} />
      {lines.map((l, i) => (
        <line key={i} x1={l.x1} y1={l.y1} x2={l.x2} y2={l.y2} stroke={l.color} strokeWidth={l.w} />
      ))}
      {sep ? (
        <>
          <line x1={0} y1={rh} x2={W} y2={rh} stroke={sep.color} strokeWidth={1.5} />
          <line x1={0} y1={H - rh} x2={W} y2={H - rh} stroke={sep.color} strokeWidth={1.5} />
        </>
      ) : null}
      {outline ? <rect x={1} y={1} width={W - 2} height={H - 2} fill="none" stroke={outline.color} strokeWidth={2} /> : line ? <rect x={0.5} y={0.5} width={W - 1} height={H - 1} fill="none" stroke={line} strokeWidth={1} /> : null}
    </svg>
  );
}

/** Плитки стилей таблиц страницами по 6 со стрелками и точками — во вкладке «Таблица», как в Keynote. */
function TableStylePages({
  styles: all,
  chosen = -1,
  onPick,
  caption,
  className = "",
}: {
  styles: readonly TableStyle[];
  chosen?: number;
  onPick: (style: TableStyle, index: number) => void;
  caption?: string;
  className?: string;
}) {
  const [page, setPage] = useState<number | null>(null);
  if (!all.length) return null;
  const pages = Math.ceil(all.length / PAGE);
  // Сначала открыта страница с текущим стилем, как в Keynote.
  const current = Math.min(page ?? Math.max(0, Math.floor(chosen / PAGE)), pages - 1);
  const styles = all.slice(current * PAGE, current * PAGE + PAGE);
  const turn = (step: number) => setPage((current + step + pages) % pages);
  return (
    <div className={`style-grid-block style-grid-block--table ${className}`}>
      {pages > 1 ? (
        <>
          <button className="style-grid__page style-grid__page--back" title="Предыдущие стили" aria-label="Предыдущие стили" onClick={() => turn(-1)}>
            {pageArrow(true)}
          </button>
          <button className="style-grid__page style-grid__page--next" title="Следующие стили" aria-label="Следующие стили" onClick={() => turn(1)}>
            {pageArrow(false)}
          </button>
        </>
      ) : null}
      <div className="style-grid style-grid--table" role="group" aria-label="Стили таблицы">
        {styles.map((style, i) => {
          const n = current * PAGE + i;
          return (
            <button key={n} className="style-grid__cell" title={`Стиль таблицы ${n + 1}`} aria-label={`Стиль таблицы ${n + 1}`} aria-pressed={n === chosen} onClick={() => onPick(style, n)}>
              <TableThumb style={style} />
            </button>
          );
        })}
      </div>
      {caption ? <div className="style-grid__caption">{caption}</div> : null}
      <div className="style-grid__dots" aria-hidden>
        {pages > 1 ? Array.from({ length: pages }, (_, i) => <span key={i} className={`style-grid__dot ${i === current ? "style-grid__dot--on" : ""}`} />) : null}
      </div>
    </div>
  );
}

export function TableStyleGrid({ object }: { object: SlideObject }) {
  const { presentation } = useSelection();
  if (!presentation || object.content.type !== "table") return null;
  const all = presentation.theme.tableStyles ?? [];
  const { type: _t, ...table } = object.content;
  const apply = (style: TableStyle) =>
    void updateObjects(
      (o) => {
        if (o.content.type !== "table") return o;
        const { type: _x, ...t } = o.content;
        const next = applyTableStyle(t, style);
        const size = tableSize(next);
        return { ...o, frame: { ...o.frame, width: size.width, height: size.height }, content: { type: "table", ...next } };
      },
      { label: "Стиль таблицы" },
    );
  return <TableStylePages styles={all} chosen={currentTableStyle(table, all)} onPick={apply} caption="Стили таблицы" />;
}
