// Меню «Вставить» — как у Keynote 14.5: пункт меню вызывает то же действие, что панель
// инструментов. Состав и порядок пунктов — `app/src-tauri/src/menu.rs` (INSERT).
import type { ChartKind } from "../bindings/ChartKind";
import { registerMenuHandler, type MenuId } from "../core/menu";
import { addComment } from "./commentActions";
import { insertChart, insertConnectionLine, insertDoubleArrowLine, insertShape, insertTable, insertTextBox } from "./actions";
import { insertQuickFormula, QUICK_FORMULAS } from "./quickFormula";
import { startCellFormula } from "./cellActions";
import { useEditor } from "./editorState";
import { insertAnyMediaFromDialog, insertImageGallery, insertLiveVideo, openRecordAudio, openWebVideoModal } from "./mediaActions";
import type { ShapeKind } from "./logic/objects";
import { TABLE_KINDS, type TableKind } from "./logic/tableKinds";
import { startPenDrawing } from "./penActions";
import { textEditing } from "./ui/textEditing";

/** Виды диаграмм подменю «Диаграмма», которые у нас есть (2D). */
export const MENU_CHARTS: readonly ChartKind[] = ["column", "stackedColumn", "bar", "stackedBar", "line", "area", "stackedArea", "pie", "donut", "scatter", "bubble", "mixed", "twoAxis"];
/** Фигуры подменю «Фигура», в порядке Keynote. */
export const MENU_SHAPES: readonly ShapeKind[] = ["rectangle", "roundedRectangle", "ellipse", "triangle", "rightTriangle", "arrow", "doubleArrow", "diamond", "quoteBubble", "callout", "pentagon", "star"];
/** «Вставить › Таблица» у Keynote 14.5 — три вида, без таблицы сумм (она только в окошке кнопки «Таблица»). */
const MENU_TABLES: readonly TableKind[] = TABLE_KINDS.map((k) => k.kind).filter((k) => k !== "sums");

export function registerInsertMenu() {
  const on = (id: MenuId, run: () => unknown) => registerMenuHandler(id, () => void run());
  on("insert.lineBreak", () => textEditing.insertLineBreak());
  for (const kind of MENU_TABLES) on(`insert.table.${kind}` as MenuId, () => insertTable(undefined, kind));
  for (const kind of MENU_CHARTS) on(`insert.chart.${kind}` as MenuId, () => insertChart(kind));
  on("insert.text", () => insertTextBox());
  for (const kind of MENU_SHAPES) on(`insert.shape.${kind}` as MenuId, () => insertShape(kind));
  on("insert.line", () => insertShape("line"));
  on("insert.arrowLine", () => insertShape("arrowLine"));
  on("insert.doubleArrowLine", () => insertDoubleArrowLine());
  on("insert.connectionLine", () => insertConnectionLine());
  on("insert.connectionCurve", () => insertConnectionLine("curve"));
  on("insert.connectionElbow", () => insertConnectionLine("elbow"));
  on("insert.pen", () => startPenDrawing());
  on("insert.comment", () => (useEditor.getState().editing ? undefined : addComment()));
  on("insert.webVideo", () => openWebVideoModal());
  on("insert.imageGallery", () => insertImageGallery());
  on("insert.liveVideo", () => insertLiveVideo());
  on("insert.recordAudio", () => openRecordAudio());
  for (const f of QUICK_FORMULAS) on(`insert.formula.${f}` as MenuId, () => insertQuickFormula(f));
  on("insert.formula.edit", () => startCellFormula());
  on("insert.choose", () => insertAnyMediaFromDialog());
}
