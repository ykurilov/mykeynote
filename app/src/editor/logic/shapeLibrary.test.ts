// Каталог окна «Фигура»: разделы и «Основные» в порядке Keynote, поиск по началу слова.
import { describe, expect, it } from "vitest";
import { compareCaptions, LIBRARY_SHAPES, libraryShapeName, SHAPE_CATEGORIES, searchShapes, shapesIn } from "./shapeLibrary";

describe("каталог фигур", () => {
  it("разделы — «Основные» и пятнадцать разделов Keynote по порядку", () => {
    expect(SHAPE_CATEGORIES.map((c) => c.name)).toEqual([
      "Основные", "Геометрия", "Предметы", "Животные", "Природа", "Еда", "Символы", "Образование",
      "Творчество", "Наука", "Люди", "Места", "Активность", "Транспорт", "Работа", "Орнаменты",
    ]);
  });

  it("«Основные» — пятнадцать фигур панели Keynote, у каждой вид редактора", () => {
    const basic = shapesIn("basic");
    expect(basic.map((s) => s.name)).toEqual([
      "Линия", "Линейная стрелка", "Соединительная линия", "Квадрат", "Закругленный прямоугольник", "Кружок",
      "Равносторонний треугольник", "Прямоугольный треугольник", "Стрелка", "Двойная стрелка", "Ромб",
      "Облачко с цитатой", "Прямоугольный комментарий", "Пятиугольник", "Звезда",
    ]);
    expect(basic.every((s) => s.kind)).toBe(true);
  });

  it("«Геометрия» — шестнадцать нарисованных фигур с пропорциями", () => {
    const geo = shapesIn("geometry");
    expect(geo).toHaveLength(16);
    expect(geo.every((s) => s.geometry.type === "path" && s.aspect)).toBe(true);
    expect(LIBRARY_SHAPES.filter((s) => s.name === "Куб")).toHaveLength(1);
  });

  it("разделы значков — число фигур как у Keynote, каждая — замкнутый контур в долях рамки с пропорциями", () => {
    const counts = Object.fromEntries(SHAPE_CATEGORIES.map((c) => [c.id, shapesIn(c.id).length]));
    expect(counts).toMatchObject({
      objects: 167, animals: 91, nature: 30, food: 63, symbols: 182, education: 39, arts: 37,
      science: 49, people: 26, places: 44, activities: 89, transportation: 77, work: 75, ornaments: 23,
    });
    for (const s of LIBRARY_SHAPES.filter((x) => x.category !== "basic" && x.category !== "geometry")) {
      expect(s.geometry.type).toBe("path");
      const d = s.geometry.type === "path" ? s.geometry.d : "";
      expect(d).toMatch(/^M[^A]*Z$/);
      const nums = (d.match(/-?\d*\.?\d+/g) ?? []).map(Number);
      // Опорные точки кривых могут выходить за рамку рисунка, но недалеко.
      expect(Math.min(...nums)).toBeGreaterThanOrEqual(-0.25);
      expect(Math.max(...nums)).toBeLessThanOrEqual(1.25);
      expect(Math.max(...(s.aspect ?? [0, 0]))).toBe(1);
    }
  });

  it("поиск как у Keynote (кадры knQ18-s-kot, knQ18-s-arrow): подписи, алфавит с числами, фигура из двух разделов — один раз", () => {
    expect(searchShapes("кот").map((s) => [s.name, s.caption])).toEqual([["Кошка", "Кот"], ["Сидящая кошка", "Кот"], ["Кастрюля", "Котел"]]);
    expect(searchShapes("стрел").slice(0, 12).map((s) => s.caption)).toEqual([
      "Двойная стрелка", "Знак стрелки", "Линейная стрелка", "Стрелка",
      "Стрелка 1", "Стрелка 2", "Стрелка 3", "Стрелка 4", "Стрелка 5", "Стрелка 6", "Стрелка 7", "Стрелка 8",
    ]);
  });

  it("поиск: начало слова названия или слова поиска, без регистра; «Основные» тоже ищутся", () => {
    expect(searchShapes("КУБ").map((s) => s.name)).toContain("Куб");
    expect(searchShapes("уб").map((s) => s.name)).not.toContain("Куб");
    expect(searchShapes("квадрат").some((s) => s.category === "basic")).toBe(true);
    expect(searchShapes("конус 1").map((s) => s.name)).toEqual(["Конус\u00a01"]);
    expect(searchShapes("ццццц")).toEqual([]);
    expect(searchShapes("  ")).toEqual([]);
  });

  it("порядок подписей: числа по величине", () => {
    expect(["Стрелка 10", "Стрелка 2", "Стрелка", "Знак"].sort(compareCaptions)).toEqual(["Знак", "Стрелка", "Стрелка 2", "Стрелка 10"]);
  });
});

describe("libraryShapeName: название фигуры по её форме, как в окне «Порядок» Keynote", () => {
  it("основные фигуры и фигура-путь из библиотеки", () => {
    expect(libraryShapeName({ type: "rectangle" })).toBe("Квадрат");
    expect(libraryShapeName({ type: "ellipse" })).toBe("Кружок");
    expect(libraryShapeName({ type: "star", points: 5, innerRatio: 0.38 })).toBe("Звезда");
    expect(libraryShapeName({ type: "polygon", sides: 5 })).toBe("Пятиугольник");
    const trapezoid = LIBRARY_SHAPES.find((s) => s.name === "Трапеция")!;
    expect(libraryShapeName(trapezoid.geometry)).toBe("Трапеция");
  });
  it("своя форма, которой нет в библиотеке, — null", () => {
    expect(libraryShapeName({ type: "path", d: "M0 0 L1 0 L0.3 0.9 Z" })).toBeNull();
  });
});
