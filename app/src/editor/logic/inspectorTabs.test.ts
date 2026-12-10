import { describe, expect, it } from "vitest";
import { rememberFormatTab, shownFormatTab } from "./inspectorTabs";

const TEXT_TABS = ["style", "text", "arrange"] as const;

describe("вкладка «Формата» у выделения", () => {
  it("рамка заголовка сначала открывается на «Стиле», как в Keynote", () => {
    expect(shownFormatTab([], TEXT_TABS)).toBe("style");
  });

  it("«Текст», выбранный у фигуры, открывается и у рамки заголовка (k112)", () => {
    const chosen = rememberFormatTab([], "text");
    expect(shownFormatTab(chosen, TEXT_TABS)).toBe("text");
  });

  it("текстовый блок из файла сначала открывается на «Стиле», как в Keynote (k113)", () => {
    expect(shownFormatTab([], TEXT_TABS)).toBe("style");
    expect(shownFormatTab(rememberFormatTab([], "arrange"), TEXT_TABS)).toBe("arrange");
  });

  it("только что вставленный блок — на «Тексте» при любой памяти, а память не меняется (k113)", () => {
    expect(shownFormatTab([], TEXT_TABS, { insertedTextBox: true })).toBe("text");
    const chosen = rememberFormatTab([], "arrange");
    expect(shownFormatTab(chosen, TEXT_TABS, { insertedTextBox: true })).toBe("text");
    expect(shownFormatTab(chosen, ["style", "text", "arrange"])).toBe("arrange");
  });

  it("запомненной вкладки нет среди доступных — первая", () => {
    expect(shownFormatTab(rememberFormatTab([], "text"), ["style", "arrange"])).toBe("style");
  });
});

// Замер Keynote 14.5 (k111): выбранная вкладка открывается у всех видов, где она есть;
// у остальных остаётся их прежняя; после перезапуска — снова первые.
describe("память вкладки «Формата», как у Keynote (k111)", () => {
  const IMAGE = ["style", "image", "arrange"] as const;
  const SHAPE = ["style", "text", "arrange"] as const;
  const TABLE = ["table", "cell", "text", "arrange"] as const;
  const CHART = ["chart", "axes", "series", "arrange"] as const;

  it("сначала у каждого вида первая вкладка", () => {
    expect(shownFormatTab([], IMAGE)).toBe("style");
    expect(shownFormatTab([], TABLE)).toBe("table");
    expect(shownFormatTab([], CHART)).toBe("chart");
  });

  it("«Расстановка», выбранная у картинки, открывается у фигуры, таблицы и диаграммы", () => {
    const chosen = rememberFormatTab([], "arrange");
    expect(shownFormatTab(chosen, IMAGE)).toBe("arrange");
    expect(shownFormatTab(chosen, SHAPE)).toBe("arrange");
    expect(shownFormatTab(chosen, TABLE)).toBe("arrange");
    expect(shownFormatTab(chosen, CHART)).toBe("arrange");
  });

  it("у вида без выбранной вкладки остаётся его прежняя", () => {
    let chosen: string[] = rememberFormatTab<string>([], "arrange");
    chosen = rememberFormatTab(chosen, "text"); // у фигуры
    expect(shownFormatTab(chosen, IMAGE)).toBe("arrange");
    expect(shownFormatTab(chosen, SHAPE)).toBe("text");
    chosen = rememberFormatTab(chosen, "image");
    expect(shownFormatTab(chosen, SHAPE)).toBe("text");
    chosen = rememberFormatTab(chosen, "cell");
    chosen = rememberFormatTab(chosen, "axes");
    expect(shownFormatTab(chosen, IMAGE)).toBe("image");
    expect(shownFormatTab(chosen, TABLE)).toBe("cell");
    expect(shownFormatTab(chosen, CHART)).toBe("axes");
    chosen = rememberFormatTab(chosen, "style"); // у картинки
    expect(shownFormatTab(chosen, SHAPE)).toBe("style");
    expect(shownFormatTab(chosen, TABLE)).toBe("cell");
  });
});
