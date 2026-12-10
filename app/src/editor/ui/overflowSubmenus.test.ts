// Подменю «Диаграмма» и «Фигура» в меню » — пункты и группы как у Keynote (замер s26).
import { describe, expect, it, vi } from "vitest";
import type { MenuEntry, MenuItem } from "./Popover";
import { chartSubmenu, shapeSubmenu } from "./overflowSubmenus";

const view = (items: MenuEntry[]) => items.map((i) => (i === "separator" ? "—" : i.disabled ? `(${i.label})` : i.label));

describe("подменю меню »", () => {
  it("«Диаграмма»: 2D, 3D и интерактивные; у нас вставляются шесть плоских видов", () => {
    const pick = vi.fn();
    const items = chartSubmenu(pick);
    expect(view(items)).toEqual([
      "2D‑столбчатая", "2D‑столбчатая (сложенная)", "2D‑полосчатая", "2D‑полосчатая (сложенная)", "2D‑линейная", "2D‑площадная",
      "2D‑площадная (сложенная)", "(2D‑лепестковая)", "2D‑круговая", "2D-кольцевая", "2D‑рассеивания", "2D‑пузырьковая", "2D‑смешанная", "2D‑двухосная",
      "—",
      "(3D‑столбчатая)", "(3D‑столбчатая (сложенная))", "(3D‑полосчатая)", "(3D‑полосчатая (сложенная))", "(3D‑линейная)", "(3D‑площадная)", "(3D‑площадная (сложенная))", "(3D‑круговая)",
      "—",
      "(Интерактивная столбчатая)", "(Интерактивная полосчатая)", "(Интерактивная рассеивания)", "(Интерактивная пузырьковая)",
    ]);
    (items[9] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("donut");
    (items[1] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("stackedColumn");
    (items[10] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("scatter");
    (items[11] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("bubble");
    (items[12] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("mixed");
    (items[13] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("twoAxis");
  });

  it("«Фигура»: фигуры, линии, «Рисовать пером»; у нас есть четырнадцать", () => {
    const pick = vi.fn();
    const items = shapeSubmenu(pick);
    expect(view(items)).toEqual([
      "Прямоугольник", "Закругленный прямоугольник", "Овал", "Треугольник", "Прямоугольный треугольник", "Стрелка", "Двойная стрелка", "Ромб",
      "Облачко с цитатой", "Прямоугольный комментарий", "Многоугольник", "Звезда",
      "—",
      "Линия", "Линия со стрелкой", "(Линия с двумя стрелками)", "(Соединительная прямая)", "(Соединительная кривая)", "(Угловая соединительная линия)",
      "—",
      "(Рисовать пером)",
    ]);
    (items[14] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("arrowLine");
    (items[9] as MenuItem).onSelect!();
    expect(pick).toHaveBeenCalledWith("callout");
  });
});
