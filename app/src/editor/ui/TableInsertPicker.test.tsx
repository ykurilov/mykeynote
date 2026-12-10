// @vitest-environment happy-dom
// Окошко кнопки «Таблица»: страница на стиль темы, на странице четыре вида таблицы 2×2, как у Keynote.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";
import type { TableStyle } from "../../bindings/TableStyle";
import { TableInsertPicker } from "./TableInsertPicker";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const style = (color: string): TableStyle => ({
  look: { headerRowFill: { type: "solid", color }, headerColumnFill: { type: "none" }, footerFill: { type: "none" }, bodyFill: { type: "none" } },
  grid: { color: "#000000", width: 1, dash: "solid" },
  gridlines: { bodyHorizontal: true, bodyVertical: true, headerRows: true, headerColumns: true, footerRows: true },
});
const styles = ["#111111", "#222222", "#333333"].map(style);

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  act(() => root?.unmount());
  host?.remove();
  root = null;
});
function show(onPick = vi.fn()) {
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(TableInsertPicker, { styles, onPick })));
  return { onPick, tiles: () => [...host!.querySelectorAll<HTMLButtonElement>(".table-insert__tile")] };
}

describe("окошко кнопки «Таблица»", () => {
  it("на странице четыре вида таблицы по порядку Keynote", () => {
    const { tiles } = show();
    expect(tiles().map((b) => b.getAttribute("aria-label"))).toEqual(["Таблица верхних колонтитулов", "Основная таблица", "Простая таблица", "Таблица сумм"]);
  });

  it("страница на каждый стиль темы: точки-переключатели и стрелки по кругу", () => {
    const { tiles, onPick } = show();
    const dots = [...host!.querySelectorAll<HTMLElement>("[role=radio]")];
    expect(dots.map((d) => d.getAttribute("aria-label"))).toEqual(["Страница 1", "Страница 2", "Страница 3"]);
    expect(dots[0].getAttribute("aria-checked")).toBe("true");
    act(() => dots[2].click());
    act(() => tiles()[3].click());
    expect(onPick).toHaveBeenLastCalledWith(styles[2], "sums");
    act(() => host!.querySelector<HTMLButtonElement>(".table-insert__page--next")!.click());
    act(() => tiles()[0].click());
    expect(onPick).toHaveBeenLastCalledWith(styles[0], "headers");
    act(() => host!.querySelector<HTMLButtonElement>(".table-insert__page--back")!.click());
    act(() => tiles()[2].click());
    expect(onPick).toHaveBeenLastCalledWith(styles[2], "plain");
  });

  it("образцы нарисованы стилем страницы: заливка строки заголовка — цвет стиля, у простой таблицы заголовка нет", () => {
    const { tiles } = show();
    act(() => host!.querySelectorAll<HTMLElement>("[role=radio]")[1].click());
    const fills = (b: HTMLElement) => [...b.querySelectorAll("rect")].map((r) => r.getAttribute("fill"));
    expect(fills(tiles()[0])).toContain("#222222");
    expect(fills(tiles()[2])).not.toContain("#222222");
  });

  it("строк и столбцов в образцах как у Keynote: 4×4, 3×4, 3×3, 4×5", () => {
    const { tiles } = show();
    const grid = (b: HTMLElement) => b.querySelector("svg")!.getAttribute("data-grid");
    expect(tiles().map(grid)).toEqual(["4x4", "3x4", "3x3", "4x5"]);
  });
});
