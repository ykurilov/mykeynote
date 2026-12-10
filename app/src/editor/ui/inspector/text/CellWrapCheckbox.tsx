// «Перенос текста в ячейке» во вкладке «Текст» таблицы, как в Keynote:
// правка идёт на выбранную ячейку, а без выбранной ячейки — на всю таблицу.
import type { SlideObject } from "../../../../bindings/SlideObject";
import { type CellRange, cellsIn, commonOf, updateCells, wholeTable } from "../../../logic/tableLook";
import { Checkbox } from "../../controls";
import { useSelection } from "../common";
import { commitTable } from "../TableTab";
import { useActiveCell } from "../activeCell";

export function CellWrapCheckbox({ object }: { object: SlideObject }) {
  const { slide } = useSelection();
  const active = useActiveCell(object);
  if (object.content.type !== "table" || !slide) return null;
  const { type: _t, ...table } = object.content;
  const range: CellRange = active ? { row: active.row, col: active.col, rowEnd: active.row, colEnd: active.col } : wholeTable(table);
  const wrap = commonOf(cellsIn(table, range).map((p) => p.cell), (c) => !c.noWrap);
  return (
    <div className="insp-line insp-cell-wrap">
      <Checkbox
        checked={wrap}
        onChange={(on) =>
          void commitTable(slide.id, object, updateCells(table, range, (c) => ({ ...c, noWrap: on ? undefined : true })), "Перенос текста в ячейке")
        }
      >
        Перенос текста в ячейке
      </Checkbox>
    </div>
  );
}
