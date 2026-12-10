import { describe, expect, it, vi } from "vitest";

import type { MenuItem } from "../ui/Popover";
import { rulerMenu, type RulerMenuActions, type RulerMenuState } from "./rulerMenu";

const actions = (): RulerMenuActions => ({
  sortAscending: vi.fn(),
  sortDescending: vi.fn(),
  addBefore: vi.fn(),
  addAfter: vi.fn(),
  addHeaderRowAbove: vi.fn(),
  addHeaderRowBelow: vi.fn(),
  convertToHeaderRow: vi.fn(),
  remove: vi.fn(),
  fit: vi.fn(),
  cut: vi.fn(),
  copy: vi.fn(),
  paste: vi.fn(),
  pasteMatchStyle: vi.fn(),
  clearAll: vi.fn(),
  toggleWrap: vi.fn(),
  showTitle: vi.fn(),
});
const all: RulerMenuState = { many: false, canSort: true, canRemove: true, canAddHeaderRowAbove: true, canConvertToHeaderRow: true, canAddHeaderRowBelow: false, canShowTitle: false, canPaste: true, hasContent: true, wrap: true };
const labels = (m: ReturnType<typeof rulerMenu>) => m.map((i) => (typeof i === "string" ? i : i.label));
const item = (m: ReturnType<typeof rulerMenu>, label: string) => m.find((i): i is MenuItem => typeof i !== "string" && i.label === label)!;

describe("меню стрелки у буквы столбца и номера строки, как в Keynote", () => {
  it("столбец: сортировка, добавить, удалить, подогнать ширину, буфер, перенос", () => {
    expect(labels(rulerMenu("columns", all, actions()))).toEqual([
      "По возрастанию",
      "По убыванию",
      "separator",
      "Добавить столбец слева",
      "Добавить столбец справа",
      "separator",
      "Удалить столбец",
      "separator",
      "Подогнать ширину под размер содержимого",
      "separator",
      "Вырезать",
      "Скопировать",
      "Вставить",
      "Вставить в текущем стиле",
      "Очистить все",
      "separator",
      "Переносить по словам",
    ]);
  });

  it("строка: добавить, строки заголовков, удалить, подогнать высоту, буфер, перенос", () => {
    expect(labels(rulerMenu("rows", all, actions()))).toEqual([
      "Добавить строку выше",
      "Добавить строку ниже",
      "Добавить строку заголовков выше",
      "Преобразовать в строку заголовков",
      "separator",
      "Удалить строку",
      "separator",
      "Подогнать высоту под размер содержимого",
      "separator",
      "Вырезать",
      "Скопировать",
      "Вставить",
      "Вставить в текущем стиле",
      "Очистить все",
      "separator",
      "Переносить по словам",
    ]);
  });

  it("несколько выбранных — подписи во множественном числе", () => {
    const many = { ...all, many: true };
    expect(labels(rulerMenu("columns", many, actions())).filter((l) => l.startsWith("Добавить") || l.startsWith("Удалить"))).toEqual([
      "Добавить столбцы слева",
      "Добавить столбцы справа",
      "Удалить столбцы",
    ]);
    expect(labels(rulerMenu("rows", many, actions())).filter((l) => l.startsWith("Добавить строки") || l.startsWith("Удалить"))).toEqual([
      "Добавить строки выше",
      "Добавить строки ниже",
      "Удалить строки",
    ]);
  });

  it("пустой столбец: сортировка и «Очистить все» серые; пустой буфер — вставки серые", () => {
    const m = rulerMenu("columns", { ...all, canSort: false, hasContent: false, canPaste: false }, actions());
    expect(["По возрастанию", "По убыванию", "Очистить все", "Вставить", "Вставить в текущем стиле"].map((l) => item(m, l).disabled)).toEqual([true, true, true, true, true]);
    expect(["Вырезать", "Скопировать", "Подогнать ширину под размер содержимого"].map((l) => !!item(m, l).disabled)).toEqual([false, false, false]);
  });

  it("у строки ниже первой строки тела пунктов про заголовки нет; удаление серое, когда нельзя", () => {
    const m = rulerMenu("rows", { ...all, canAddHeaderRowAbove: false, canConvertToHeaderRow: false, canRemove: false }, actions());
    expect(labels(m).slice(0, 3)).toEqual(["Добавить строку выше", "Добавить строку ниже", "separator"]);
    expect(item(m, "Удалить строку").disabled).toBe(true);
  });

  it("у строки заголовков — «Добавить строку заголовков ниже» вместо «Добавить строку ниже»", () => {
    const m = rulerMenu("rows", { ...all, canAddHeaderRowAbove: false, canConvertToHeaderRow: false, canAddHeaderRowBelow: true }, actions());
    expect(labels(m).slice(0, 3)).toEqual(["Добавить строку выше", "Добавить строку заголовков ниже", "separator"]);
  });

  it("у верхней строки таблицы без заголовка — первым «Показать заголовок таблицы» и разделитель", () => {
    const m = rulerMenu("rows", { ...all, canShowTitle: true }, actions());
    expect(labels(m).slice(0, 3)).toEqual(["Показать заголовок таблицы", "separator", "Добавить строку выше"]);
    expect(labels(rulerMenu("rows", all, actions()))).not.toContain("Показать заголовок таблицы");
    expect(labels(rulerMenu("columns", { ...all, canShowTitle: true }, actions()))).not.toContain("Показать заголовок таблицы");
  });

  it("каждый пункт вызывает своё действие; галочка переноса переключает перенос", () => {
    const a = actions();
    const rows = rulerMenu("rows", all, a);
    const cols = rulerMenu("columns", { ...all, wrap: false }, a);
    const pick = (m: ReturnType<typeof rulerMenu>, l: string) => item(m, l).onSelect!();
    pick(cols, "По возрастанию");
    pick(cols, "По убыванию");
    pick(cols, "Добавить столбец слева");
    pick(cols, "Добавить столбец справа");
    pick(rows, "Добавить строку заголовков выше");
    pick(rows, "Преобразовать в строку заголовков");
    const headerRow = rulerMenu("rows", { ...all, canAddHeaderRowAbove: false, canConvertToHeaderRow: false, canAddHeaderRowBelow: true }, a);
    pick(headerRow, "Добавить строку заголовков ниже");
    pick(rulerMenu("rows", { ...all, canShowTitle: true }, a), "Показать заголовок таблицы");
    pick(rows, "Удалить строку");
    pick(rows, "Подогнать высоту под размер содержимого");
    for (const l of ["Вырезать", "Скопировать", "Вставить", "Вставить в текущем стиле", "Очистить все"]) pick(rows, l);
    expect(item(cols, "Переносить по словам").checked).toBe(false);
    pick(cols, "Переносить по словам");
    for (const f of Object.values(a)) expect(f).toHaveBeenCalledTimes(1);
    expect(a.toggleWrap).toHaveBeenCalledWith(true);
  });
});
