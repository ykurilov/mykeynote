// Подменю «Диаграмма» и «Фигура» в меню » панели инструментов — пункты и группы как у Keynote
// (замер s26). Видов, которых у нас нет, — серым пунктом, как другие кнопки без функции в этом меню.
import type { ChartKind } from "../../bindings/ChartKind";
import type { ShapeKind } from "../logic/objects";
import type { MenuEntry } from "./Popover";

type Group<K> = [label: string, kind?: K][];

const entries = <K>(groups: Group<K>[], pick: (k: K) => void): MenuEntry[] =>
  groups.flatMap((g, i) => [
    ...(i ? (["separator"] as MenuEntry[]) : []),
    ...g.map(([label, kind]): MenuEntry => (kind === undefined ? { label, disabled: true } : { label, onSelect: () => pick(kind) })),
  ]);

const CHART_GROUPS: Group<ChartKind>[] = [
  [
    ["2D‑столбчатая", "column"], ["2D‑столбчатая (сложенная)", "stackedColumn"], ["2D‑полосчатая", "bar"], ["2D‑полосчатая (сложенная)", "stackedBar"], ["2D‑линейная", "line"],
    ["2D‑площадная", "area"], ["2D‑площадная (сложенная)", "stackedArea"], ["2D‑лепестковая"], ["2D‑круговая", "pie"], ["2D-кольцевая", "donut"],
    ["2D‑рассеивания", "scatter"], ["2D‑пузырьковая", "bubble"], ["2D‑смешанная", "mixed"], ["2D‑двухосная", "twoAxis"],
  ],
  [["3D‑столбчатая"], ["3D‑столбчатая (сложенная)"], ["3D‑полосчатая"], ["3D‑полосчатая (сложенная)"], ["3D‑линейная"], ["3D‑площадная"], ["3D‑площадная (сложенная)"], ["3D‑круговая"]],
  [["Интерактивная столбчатая"], ["Интерактивная полосчатая"], ["Интерактивная рассеивания"], ["Интерактивная пузырьковая"]],
];

const SHAPE_GROUPS: Group<ShapeKind>[] = [
  [
    ["Прямоугольник", "rectangle"], ["Закругленный прямоугольник", "roundedRectangle"], ["Овал", "ellipse"], ["Треугольник", "triangle"],
    ["Прямоугольный треугольник", "rightTriangle"], ["Стрелка", "arrow"], ["Двойная стрелка", "doubleArrow"], ["Ромб", "diamond"], ["Облачко с цитатой", "quoteBubble"], ["Прямоугольный комментарий", "callout"],
    ["Многоугольник", "pentagon"], ["Звезда", "star"],
  ],
  [["Линия", "line"], ["Линия со стрелкой", "arrowLine"], ["Линия с двумя стрелками"], ["Соединительная прямая"], ["Соединительная кривая"], ["Угловая соединительная линия"]],
  [["Рисовать пером"]],
];

export const chartSubmenu = (pick: (kind: ChartKind) => void): MenuEntry[] => entries(CHART_GROUPS, pick);
export const shapeSubmenu = (pick: (kind: ShapeKind) => void): MenuEntry[] => entries(SHAPE_GROUPS, pick);
