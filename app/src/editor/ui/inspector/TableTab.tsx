// Формат → Таблица (выбрана таблица): стили, заголовок и подпись, заголовки
// строк и столбцов, число строк и столбцов, размер шрифта, контур, линии сетки,
// чередование строк, размеры строк и столбцов. Состав и порядок — как в Keynote.
import type { ReactNode } from "react";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { TableObject } from "../../../bindings/TableObject";
import { execute, seal, updateObjects } from "../../actions";
import { editorApi } from "../../editorApi";
import { labelState, withCaption, withTitle } from "../../logic/objectLabels";
import { selectionRange } from "../../logic/cellSelection";
import { tableSize } from "../../logic/table";
import { fitColumnWidths, fitRowHeights } from "../../logic/tableFit";
import {
  type HeaderPart,
  type OutlineKind,
  common,
  gridlinesOf,
  outlineKind,
  setColumnCount,
  setColumnWidths,
  setGridline,
  setHeaderCount,
  setOutline,
  setRowCount,
  setRowHeights,
  stepTableFont,
} from "../../logic/tableLook";
import { resolveCharStyle } from "../../logic/textStyle";
import { useDocument } from "../../../core/store";
import { Checkbox, ColorWell, NumberField, Row, Section, Select, ToggleGroup, popupArrows } from "../controls";
import { TableStyleGrid } from "./TableStyleGrid";
import { useSelection } from "./common";
import "./table-cell.css";
import { useActiveCell } from "./activeCell";

type Table = TableObject;

/** Записать новую таблицу; рамка объекта — по размеру таблицы. */
export function commitTable(slideId: string, object: SlideObject, next: Table, label: string) {
  const size = tableSize(next);
  return execute({
    type: "batch",
    label,
    commands: [
      {
        type: "updateObjects",
        slide: slideId,
        objects: [{ ...object, frame: { ...object.frame, width: size.width, height: size.height }, content: { type: "table", ...next } }],
      },
    ],
  }).then(() => seal());
}

export function TableTab({ object }: { object: SlideObject }) {
  const { slide, presentation } = useSelection();
  const doc = useDocument((s) => s.doc);
  const active = useActiveCell(object);
  if (object.content.type !== "table" || !slide || !presentation) return null;
  const { type: _t, ...table } = object.content;
  const apply = (next: Table, label: string) => void commitTable(slide.id, object, next, label);
  const changeLabels = (f: (o: SlideObject) => SlideObject, label: string) => void updateObjects(f, { ids: [object.id], label }).then(() => seal());

  // Высота и ширина — у строк и столбцов выбранных ячеек, иначе у всех.
  const range = active ? selectionRange(table, { object: object.id, ...active }) : null;
  const span = (from: number, to: number) => Array.from({ length: to - from + 1 }, (_, i) => from + i);
  const rows = range ? span(range.row, range.rowEnd) : table.rows.map((_, i) => i);
  const cols = range ? span(range.col, range.colEnd) : table.columns.map((_, i) => i);
  const measure = (content: Parameters<typeof editorApi.measureCellText>[1], width: number) =>
    doc ? editorApi.measureCellText(doc, content, width) : Promise.resolve(0);

  const g = gridlinesOf(table);
  const outline = outlineKind(table);
  // Новый контур — цветом сетки таблицы.
  const ink = table.border?.color ?? "#000000";
  const hasTitle = labelState([object], "title") === true;

  return (
    <>
      <Section className="insp-section--styles">
        <TableStyleGrid object={object} />
      </Section>

      <Section className="tbl-section--options" title="Параметры таблицы">
        <div className="tbl-options">
          <Checkbox checked={labelState([object], "title")} onChange={(v) => changeLabels((o) => withTitle(o, v), v ? "показ заголовка" : "скрытие заголовка")}>
            Заголовок
          </Checkbox>
          <Checkbox checked={labelState([object], "caption")} onChange={(v) => changeLabels((o) => withCaption(o, v), v ? "показ подписи" : "скрытие подписи")}>
            Подпись
          </Checkbox>
        </div>
      </Section>

      <Section className="tbl-section--headers" title="Заголовки строк и столбцов">
        <div className="tbl-headers">
          <HeaderCount table={table} part="headerColumns" label="Столбцы заголовка" icon={headerIcon("cols")} apply={apply} />
          <HeaderCount table={table} part="headerRows" label="Строки заголовка" icon={headerIcon("rows")} apply={apply} />
          <HeaderCount table={table} part="footerRows" label="Строки итогов" icon={headerIcon("footer")} apply={apply} />
        </div>
      </Section>

      <Section className="tbl-section--counts">
        <Row label="Строки">
          <NumberField label="Строки" value={table.rows.length} min={1} max={999} width={79.5} onCommit={(n) => apply(setRowCount(table, n), "Число строк")} />
        </Row>
        <Row label="Столбцы">
          <NumberField label="Столбцы" value={table.columns.length} min={1} max={999} width={79.5} onCommit={(n) => apply(setColumnCount(table, n), "Число столбцов")} />
        </Row>
      </Section>

      <Section className="tbl-section--font">
        <Row label="Размер шрифта в таблице">
          <div className="segmented tbl-font" role="group" aria-label="Размер шрифта в таблице">
            {([-1, 1] as const).map((dir) => (
              <button
                key={dir}
                className="segmented__item"
                aria-label={dir < 0 ? "Уменьшить шрифт" : "Увеличить шрифт"}
                title={dir < 0 ? "Уменьшить шрифт" : "Увеличить шрифт"}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => apply(stepTableFont(table, dir, (c) => resolveCharStyle(presentation.theme, c.text).fontSize), "Размер шрифта")}
              >
                <span className={dir < 0 ? "tbl-font__small" : "tbl-font__big"}>A</span>
              </button>
            ))}
          </div>
        </Row>
      </Section>

      <Section className="tbl-section--outline" title="Контур таблицы">
        <div className="insp-line insp-line--ends">
          {/* Как у Keynote: в списке образец линии, а не обрезанное слово. */}
          <span className="cell-border__line">
            <Select<OutlineKind>
              label="Контур таблицы"
              width={84}
              value={outline}
              options={[
                { value: "none", label: "Нет" },
                { value: "solid", label: "Сплошная" },
                { value: "dash", label: "Штрихи" },
                { value: "dot", label: "Точки" },
              ]}
              onChange={(v) => apply(setOutline(table, v, ink), "Контур таблицы")}
            />
            {outline !== "none" ? <span className={`cell-border__sample cell-border__sample--${outline}`} aria-hidden /> : null}
          </span>
          {table.outline && outline !== "none" ? (
            <>
              <ColorWell label="Цвет контура" value={table.outline.color} onChange={(c) => apply({ ...table, outline: { ...table.outline!, color: c } }, "Цвет контура")} />
              <NumberField label="Толщина контура" value={table.outline.width} min={0.5} max={30} step={0.5} suffix="пт" width={62} onCommit={(w) => apply({ ...table, outline: { ...table.outline!, width: w } }, "Толщина контура")} />
            </>
          ) : null}
        </div>
        <div className="tbl-outline-title">
          <Checkbox
            checked={table.titleInOutline && outline !== "none"}
            disabled={outline === "none" || !hasTitle}
            onChange={(v) => apply({ ...table, titleInOutline: v }, "Заголовок в контуре")}
          >
            Заголовок таблицы в контуре
          </Checkbox>
        </div>
      </Section>

      <Section className="tbl-section--gridlines" title="Линии сетки">
        <div className="tbl-gridlines">
          <ToggleGroup
            label="Линии тела таблицы"
            items={[
              { label: "Горизонтальные линии", on: g.bodyHorizontal, icon: gridIcon("horizontal"), onChange: (v) => apply(setGridline(table, "bodyHorizontal", v), "Линии сетки") },
              { label: "Вертикальные линии", on: g.bodyVertical, icon: gridIcon("vertical"), onChange: (v) => apply(setGridline(table, "bodyVertical", v), "Линии сетки") },
            ]}
          />
          <ToggleGroup
            label="Линии заголовков и итогов"
            items={[
              { label: "Линии строк заголовка", on: g.headerRows, disabled: !table.headerRows, icon: gridIcon("headerRows"), onChange: (v) => apply(setGridline(table, "headerRows", v), "Линии сетки") },
              { label: "Линии столбцов заголовка", on: g.headerColumns, disabled: !table.headerColumns, icon: gridIcon("headerColumns"), onChange: (v) => apply(setGridline(table, "headerColumns", v), "Линии сетки") },
              { label: "Линии строк итогов", on: g.footerRows, disabled: !table.footerRows, icon: gridIcon("footer"), onChange: (v) => apply(setGridline(table, "footerRows", v), "Линии сетки") },
            ]}
          />
        </div>
        <div className="tbl-alternate">
          <Checkbox checked={!!table.alternatingRows} onChange={(v) => apply({ ...table, alternatingRows: v ? (table.alternatingRows ?? "#f2f2f2") : undefined }, "Чередующиеся цвета строк")}>
            Чередующиеся цвета строк
          </Checkbox>
          <ColorWell
            label="Цвет чередующихся строк"
            value={table.alternatingRows ?? "#ffffff"}
            onChange={(c) => apply({ ...table, alternatingRows: c }, "Цвет чередующихся строк")}
          />
        </div>
      </Section>

      <Section className="tbl-section--size" title="Размер столбцов и строк">
        <div className="tbl-size">
          <span className="insp-row__label">Высота</span>
          <NumberField label="Высота строк" value={common(rows.map((r) => table.rows[r].height))} min={1} max={2000} suffix="пт" width={79.5} onCommit={(h) => apply(setRowHeights(table, rows, h), "Высота строк")} />
          <button className="push-btn tbl-fit" onClick={() => void fitRowHeights(table, rows, measure).then((t) => apply(t, "Подогнать высоту"))}>
            Подогнать
          </button>
          <span className="insp-row__label">Ширина</span>
          <NumberField label="Ширина столбцов" value={common(cols.map((c) => table.columns[c]))} min={1} max={2000} suffix="пт" width={79.5} onCommit={(w) => apply(setColumnWidths(table, cols, w), "Ширина столбцов")} />
          <button className="push-btn tbl-fit" onClick={() => void fitColumnWidths(table, cols, measure).then((t) => apply(t, "Подогнать ширину"))}>
            Подогнать
          </button>
        </div>
      </Section>
    </>
  );
}

/** Число строк или столбцов заголовка: значок, число и синяя кнопка ⌃⌄; меню 0–5. */
function HeaderCount({ table, part, label, icon, apply }: { table: Table; part: HeaderPart; label: string; icon: ReactNode; apply: (t: Table, label: string) => void }) {
  const value = table[part];
  return (
    <span className="popup popup--popup tbl-count">
      <span className="tbl-count__icon" aria-hidden>
        {icon}
      </span>
      <select aria-label={label} value={String(value)} onChange={(e) => apply(setHeaderCount(table, part, Number(e.target.value)), label)}>
        {[0, 1, 2, 3, 4, 5].map((n) => (
          <option key={n} value={n} disabled={setHeaderCount(table, part, n)[part] !== n}>
            {n}
          </option>
        ))}
      </select>
      <span className="popup__arrows" aria-hidden>
        {popupArrows}
      </span>
    </span>
  );
}

// Значки 16×11 тонким контуром; часть, о которой речь, слегка закрашена.
function headerIcon(kind: "rows" | "cols" | "footer") {
  const shade = { fill: "currentColor", fillOpacity: 0.22, stroke: "none" } as const;
  return (
    <svg width="16" height="11" viewBox="0 0 16 11" fill="none" stroke="currentColor" strokeWidth="1">
      {kind === "cols" ? (
        <>
          <rect x="0.5" y="0.5" width="5" height="10" {...shade} />
          <path d="M0.5 5.5h15M5.5 0.5v10M10.5 0.5v10" />
        </>
      ) : null}
      {kind === "rows" ? (
        <>
          <rect x="0.5" y="0.5" width="15" height="4" {...shade} />
          <path d="M0.5 4.5h15M5.5 4.5v6M10.5 4.5v6" />
        </>
      ) : null}
      {kind === "footer" ? (
        <>
          <rect x="0.5" y="6.5" width="15" height="4" {...shade} />
          <path d="M0.5 6.5h15M5.5 0.5v6M10.5 0.5v6" />
        </>
      ) : null}
      <rect x="0.5" y="0.5" width="15" height="10" />
    </svg>
  );
}

function gridIcon(kind: "horizontal" | "vertical" | "headerRows" | "headerColumns" | "footer") {
  const strong = "currentColor";
  const faint = "currentColor";
  const lines: Record<typeof kind, string> = {
    horizontal: "M1 4.5h18M1 8h18",
    vertical: "M7 1v11M13 1v11",
    headerRows: "M1 4.5h18",
    headerColumns: "M7 1v11",
    footer: "M1 8.5h18",
  };
  return (
    <svg width="20" height="13" viewBox="0 0 20 13" fill="none">
      <rect x="1" y="1" width="18" height="11" stroke={faint} strokeOpacity="0.45" />
      <path d="M1 4.5h18M1 8h18M7 1v11M13 1v11" stroke={faint} strokeOpacity="0.45" />
      <path d={lines[kind]} stroke={strong} strokeWidth="1.2" />
    </svg>
  );
}
