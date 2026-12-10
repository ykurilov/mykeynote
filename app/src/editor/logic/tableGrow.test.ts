import { describe, expect, it } from "vitest";

import { newTable, setCellText } from "./table";
import { growSteps, growTable } from "./tableGrow";

const t = newTable(5, 4, { columnWidth: 216, rowHeight: 130 });

describe("кружки «‖» и «=» у выбранной таблицы, как в Keynote", () => {
  it("протяжка на ширину последнего столбца — один столбец; меньше половины — ничего", () => {
    expect(growSteps(t, "columns", 216)).toBe(1);
    expect(growSteps(t, "columns", 100)).toBe(0);
    expect(growSteps(t, "columns", 330)).toBe(2);
    expect(growSteps(t, "rows", -140)).toBe(-1);
  });

  it("вправо — столбцы добавляются в конец, вниз — строки", () => {
    const wide = growTable(t, "columns", 2);
    expect(wide.columns).toEqual([216, 216, 216, 216, 216, 216]);
    expect(wide.rows.every((r) => r.cells.length === 6)).toBe(true);
    const tall = growTable(t, "rows", 1);
    expect(tall.rows.map((r) => r.height)).toEqual([130, 130, 130, 130, 130, 130]);
  });

  it("строки встают перед строками итогов", () => {
    const withFooter = { ...setCellText(t, 4, 0, "итог"), footerRows: 1 };
    const tall = growTable(withFooter, "rows", 1);
    expect(tall.rows).toHaveLength(6);
    expect(tall.rows[5].cells[0].text.body.paragraphs[0].runs[0].text).toBe("итог");
  });

  it("назад убираются только пустые столбцы и строки с конца — текст не теряется", () => {
    const filled = setCellText(t, 0, 2, "текст");
    expect(growTable(filled, "columns", -3).columns).toHaveLength(3);
    expect(growTable(t, "rows", -2).rows).toHaveLength(3);
  });

  it("меньше одной строки и одного столбца не бывает", () => {
    expect(growTable(t, "columns", -10).columns).toHaveLength(1);
    expect(growTable(t, "rows", -10).rows).toHaveLength(1);
  });
});
