// Окно «Данные диаграммы» как у Keynote (замер s24): 480×270, в заголовке переключатель
// «Серии в строках / в столбцах», серии строками с цветной меткой слева, пустая сетка
// ниже и правее данных — ввод в первую пустую строку или столбец добавляет серию или категорию.
import { type PointerEvent as ReactPointerEvent, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { create } from "zustand";
import { useDocument } from "../../../core/store";
import {
  type ChartDataOrientation,
  chartColors,
  chartPalette,
  chartDataTable,
  deleteCategory,
  deleteSeries,
  isRoundChart,
  setChartDataCell,
  setChartDataOrientation,
} from "../../logic/chart";
import { commitChart } from "./ChartTab";
import { useSelection } from "./common";
import { docColorCss } from "../../logic/docColor";

const WINDOW_W = 480;
const WINDOW_H = 270;
/** Зелёная кнопка окна, как у Keynote, раскрывает окно; у нас — до этого размера. */
const ZOOMED_W = 800;
const ZOOMED_H = 450;
/** Пустая сетка за данными: сколько строк и столбцов рисовать сверх таблицы. */
const SPARE_ROWS = 8;
const SPARE_COLS = 4;

const useChartData = create<{ open: boolean }>(() => ({ open: false }));
export const toggleChartData = (open?: boolean) => useChartData.setState((s) => ({ open: open ?? !s.open }));

export function ChartDataWindow() {
  const open = useChartData((s) => s.open);
  const accents = chartPalette(useDocument((s) => s.presentation?.theme.palette));
  const { objects } = useSelection();
  const [at, setAt] = useState(() => ({ x: Math.max(20, window.innerWidth - WINDOW_W - 20), y: Math.max(20, window.innerHeight - WINDOW_H - 20) }));
  const [zoomed, setZoomed] = useState(false);
  const body = useRef<HTMLDivElement>(null);
  const object = objects.length === 1 && objects[0].content.type === "chart" ? objects[0] : null;
  const shown = open && object !== null;
  // Как у Keynote: сняли выделение с диаграммы — окно закрывается и само больше не открывается.
  useEffect(() => {
    if (open && !object) toggleChartData(false);
  }, [open, object]);
  // Как у Keynote: окно открывается с выбранной первой ячейкой значений, её текст выделен.
  useEffect(() => {
    if (shown) body.current?.querySelector<HTMLInputElement>('input[aria-label="Ячейка 1:1"]')?.focus();
  }, [shown, object?.id]);
  if (!open || !object || object.content.type !== "chart") return null;
  const { type: _t, ...chart } = object.content;
  const orientation: ChartDataOrientation = chart.dataOrientation ?? "rows";
  const commit = (next: typeof chart, label: string) => void commitChart(object.id, next, label);
  const table = chartDataTable(chart, orientation);
  const colors = chartColors(chart, accents);
  // Цветная метка — у строк серий (у круговой цвет у категорий).
  const marksOnRows = (orientation === "rows") !== isRoundChart(chart.kind);

  const setOrientation = (next: ChartDataOrientation) => {
    if (next !== orientation) commit(setChartDataOrientation(chart, next), "Серии в строках или столбцах");
  };

  const dragWindow = (e: ReactPointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    const start = { x: e.clientX - at.x, y: e.clientY - at.y };
    const move = (m: PointerEvent) => setAt({ x: m.clientX - start.x, y: Math.max(0, m.clientY - start.y) });
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };

  // Удаление подписи: серия или категория — по тому, как лежат серии.
  const remove = (row: number, col: number) => {
    const seriesIndex = orientation === "rows" ? row - 1 : col - 1;
    const categoryIndex = orientation === "rows" ? col - 1 : row - 1;
    if (row === 0) return orientation === "rows" ? commit(deleteCategory(chart, categoryIndex), "удаление категории") : commit(deleteSeries(chart, seriesIndex), "удаление серии");
    return orientation === "rows" ? commit(deleteSeries(chart, seriesIndex), "удаление серии") : commit(deleteCategory(chart, categoryIndex), "удаление категории");
  };
  const canRemove = (row: number) => {
    const seriesAxis = (row === 0) === (orientation === "columns");
    return seriesAxis ? chart.series.length > 1 : chart.categories.length > 1;
  };

  // Поле без своего состояния: значение пишется при уходе из ячейки или Enter; не число — откат.
  const cell = (row: number, col: number, text: string) => (
    <input
      key={`${object.id}:${orientation}:${row}:${col}:${text}`}
      className={`chart-data__cell ${row === 0 || col === 0 ? "chart-data__cell--head" : ""}`}
      aria-label={`Ячейка ${row}:${col}`}
      defaultValue={text}
      onFocus={(e) => e.target.select()}
      onKeyDown={(e) => e.key === "Enter" && (e.target as HTMLInputElement).blur()}
      onBlur={(e) => {
        const next = setChartDataCell(chart, orientation, row, col, e.target.value);
        if (next === chart) e.target.value = text;
        else commit(next, "Данные диаграммы");
      }}
    />
  );

  const rows = table.length;
  const cols = table[0].length;
  const mark = (index: number) => <span className="chart-data__mark" data-color={colors[index]} style={{ background: docColorCss(colors[index]) }} />;
  const label = (row: number, col: number) => (
    <>
      {cell(row, col, table[row][col])}
      <button className="chart-data__del" aria-label={`Удалить ${table[row][col]}`} disabled={!canRemove(row)} onClick={() => remove(row, col)}>
        −
      </button>
    </>
  );

  return createPortal(
    <div className="image-adjust-window chart-data" role="dialog" aria-label="Данные диаграммы" style={{ left: at.x, top: at.y, width: zoomed ? ZOOMED_W : WINDOW_W, height: zoomed ? ZOOMED_H : WINDOW_H }}>
      <div className="image-adjust-window__head chart-data__head" onPointerDown={dragWindow}>
        <span className="image-adjust-window__lights">
          <button className="image-adjust-window__light image-adjust-window__light--close" aria-label="Закрыть" onClick={() => toggleChartData(false)} />
          <span className="image-adjust-window__light" aria-hidden />
          <button className="image-adjust-window__light image-adjust-window__light--zoom" aria-label={zoomed ? "Уменьшить окно" : "Увеличить окно"} onClick={() => setZoomed((z) => !z)} />
        </span>
        <span className="image-adjust-window__title">Данные диаграммы</span>
        <span className="chart-data__switch" role="group" aria-label="Серии">
          <button aria-label="Серии в строках" aria-pressed={orientation === "rows"} onClick={() => setOrientation("rows")}>
            <svg width="14" height="12" viewBox="0 0 14 12" aria-hidden><path d="M1 1.5h1.5M5 1.5h8M1 6h1.5M5 6h8M1 10.5h1.5M5 10.5h8" stroke="currentColor" strokeWidth="1.3" /></svg>
          </button>
          <button aria-label="Серии в столбцах" aria-pressed={orientation === "columns"} onClick={() => setOrientation("columns")}>
            <svg width="12" height="14" viewBox="0 0 12 14" aria-hidden><path d="M1.5 1v1.5M1.5 5v8M6 1v1.5M6 5v8M10.5 1v1.5M10.5 5v8" stroke="currentColor" strokeWidth="1.3" /></svg>
          </button>
        </span>
      </div>
      <div className="chart-data__body" ref={body}>
        <table className="chart-data__grid">
          <colgroup>
            <col className="chart-data__col-mark" />
            <col className="chart-data__col-name" />
            {Array.from({ length: cols - 1 + SPARE_COLS }, (_, i) => (
              <col key={i} className="chart-data__col-value" />
            ))}
          </colgroup>
          <tbody>
            <tr className="chart-data__strip">
              <td className="chart-data__edge" />
              <td />
              {Array.from({ length: cols - 1 + SPARE_COLS }, (_, i) => (
                <td key={i}>{!marksOnRows && i < cols - 1 && mark(i)}</td>
              ))}
            </tr>
            {Array.from({ length: rows + SPARE_ROWS }, (_, r) => (
              <tr key={r}>
                <td className="chart-data__edge">{marksOnRows && r > 0 && r < rows && mark(r - 1)}</td>
                {Array.from({ length: cols + SPARE_COLS }, (_, c) => {
                  const inTable = r < rows && c < cols;
                  const growing = (r === rows && c > 0 && c < cols) || (c === cols && r > 0 && r < rows);
                  return (
                    <td key={c} className={inTable || growing ? "" : "chart-data__spare"}>
                      {inTable ? (r === 0 || c === 0) && !(r === 0 && c === 0) ? label(r, c) : r === 0 && c === 0 ? null : cell(r, c, table[r][c]) : growing ? cell(r, c, "") : null}
                    </td>
                  );
                })}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </div>,
    document.body,
  );
}
