// Набор кнопок панели инструментов, как у Keynote («Вид › Настроить панель инструментов…»):
// каталог объектов окна настройки в его порядке, набор по умолчанию и правки набора.
// Набор один на всю программу (настройки программы), как у Keynote.

/** «Показывать» у Keynote: только два вида, «Только текст» нет. */
export type ToolbarDisplay = "iconAndText" | "icon";

export interface ToolbarSetup {
  items: ToolbarItemId[];
  display: ToolbarDisplay;
}

/** Объекты окна настройки Keynote — подписи и порядок как у него. */
export const TOOLBAR_CATALOG = [
  { id: "view", label: "Вид" },
  { id: "zoom", label: "Масштаб" },
  { id: "addSlide", label: "Добавить слайд" },
  { id: "play", label: "Пуск" },
  { id: "table", label: "Таблица" },
  { id: "chart", label: "Диаграмма" },
  { id: "text", label: "Текст" },
  { id: "shape", label: "Фигура" },
  { id: "media", label: "Медиа" },
  { id: "comment", label: "Комментарий" },
  { id: "share", label: "Доступ" },
  { id: "inspector", label: "Формат" },
  { id: "playWindow", label: "Воспроизвести в окне" },
  { id: "rehearse", label: "Опробовать" },
  { id: "objectList", label: "Список объектов" },
  { id: "layouts", label: "Макеты" },
  { id: "skip", label: "Пропустить" },
  { id: "record", label: "Записать" },
  { id: "forward", label: "Вперед" },
  { id: "backward", label: "Назад" },
  { id: "front", label: "На передний план" },
  { id: "back", label: "На задний план" },
  { id: "flipH", label: "Перевернуть горизонтально" },
  { id: "flipV", label: "Перевернуть вертикально" },
  { id: "group", label: "Сгруппировать" },
  { id: "ungroup", label: "Разгруппировать" },
  { id: "fontBigger", label: "Увеличить" },
  { id: "fontSmaller", label: "Уменьшить" },
  { id: "superscript", label: "Надстрочная" },
  { id: "subscript", label: "Подстрочная" },
  { id: "outdent", label: "Выступ" },
  { id: "indent", label: "Отступ" },
  { id: "connect", label: "Подключить" },
  { id: "copyStyle", label: "Скопировать стиль" },
  { id: "pasteStyle", label: "Вставить стиль" },
  { id: "guides", label: "Направляющие" },
  { id: "mask", label: "Маскировать" },
  { id: "removeBackground", label: "Удалить фон" },
  { id: "lock", label: "Закрепить" },
  { id: "unlock", label: "Снять защиту" },
  { id: "fonts", label: "Шрифты" },
  { id: "link", label: "Ссылка" },
  { id: "imageAdjust", label: "Настройка изображения" },
  { id: "find", label: "Найти" },
  { id: "print", label: "Печать" },
  { id: "colors", label: "Цвета" },
  { id: "space", label: "Пробел" },
  { id: "flexSpace", label: "Адаптивный пробел" },
] as const;

export type ToolbarItemId = (typeof TOOLBAR_CATALOG)[number]["id"];

/** Пробелы ставятся сколько угодно раз, остальное — по одному. */
const SPACES: readonly ToolbarItemId[] = ["space", "flexSpace"];

export const DEFAULT_TOOLBAR: ToolbarSetup = {
  items: ["view", "zoom", "addSlide", "flexSpace", "play", "flexSpace", "table", "chart", "text", "shape", "media", "comment", "flexSpace", "share", "flexSpace", "inspector"],
  display: "iconAndText",
};

/** Кнопки вкладок инспектора: у Keynote у каждой своя подсказка. */
export type InspectorTabId = "format" | "animate" | "document";

/**
 * Подсказки при наведении на кнопки панели — подписи как у Keynote (значения, правило проекта), своими словами.
 * У кнопок без подсказки Keynote её не показывает.
 */
const TOOLBAR_HINTS: Partial<Record<ToolbarItemId | InspectorTabId, string>> = {
  view: "Что показывать в окне",
  addSlide: "Добавить слайд",
  play: "Воспроизвести слайд‑шоу, начиная с выбранного слайда.",
  playWindow: "Показ в окне с выбранного слайда",
  table: "Добавить таблицу",
  chart: "Добавить диаграмму",
  text: "Добавить текстовый блок",
  shape: "Добавить фигуру, линию или нарисовать «Пером»",
  media: "Добавить изображение, видео или звук",
  comment: "Добавить комментарий",
  objectList: "Показать или скрыть список объектов",
  layouts: "Макеты слайдов",
  format: "Формат и стиль",
  animate: "Анимация",
  document: "Параметры документа",
};

export function toolbarHint(id: ToolbarItemId | InspectorTabId): string | undefined {
  return TOOLBAR_HINTS[id];
}

/** С какого слайда «Пуск»: как у Keynote 14.5, щелчок — с выбранного, ⌥-щелчок — с первого. */
export function playStartSlide<Id>(altKey: boolean, current: Id | null | undefined, first: Id | undefined): Id | undefined {
  return (altKey ? first : undefined) ?? current ?? undefined;
}

/** Подпись и подсказка кнопки «Направляющие» на панели — название пункта «Вид › Направляющие», как у Keynote 14.5 (k107). */
export const guidesButtonLabel = (hidden: boolean) => (hidden ? "Показать направляющие" : "Скрыть направляющие");

export function toolbarLabel(id: ToolbarItemId): string {
  return TOOLBAR_CATALOG.find((i) => i.id === id)?.label ?? id;
}

/** Обычная кнопка уже в панели (в окне настройки она бледная). */
export function isInToolbar(items: readonly ToolbarItemId[], id: ToolbarItemId): boolean {
  return !SPACES.includes(id) && items.includes(id);
}

/** Поставить объект перед местом `at` (индекс в прежнем наборе); стоящая уже кнопка переносится. */
export function insertToolbarItem(items: readonly ToolbarItemId[], id: ToolbarItemId, at: number): ToolbarItemId[] {
  const from = SPACES.includes(id) ? -1 : items.indexOf(id);
  if (from >= 0) return moveToolbarItem(items, from, at);
  const next = [...items];
  next.splice(Math.max(0, Math.min(at, next.length)), 0, id);
  return next;
}

/** Перенести объект с места `from` перед местом `to` (индекс в прежнем наборе). */
export function moveToolbarItem(items: readonly ToolbarItemId[], from: number, to: number): ToolbarItemId[] {
  const next = [...items];
  const [id] = next.splice(from, 1);
  next.splice(to > from ? to - 1 : to, 0, id);
  return next;
}

export function removeToolbarItem(items: readonly ToolbarItemId[], at: number): ToolbarItemId[] {
  return items.filter((_, i) => i !== at);
}

const DISPLAYS: readonly ToolbarDisplay[] = ["iconAndText", "icon"];

/** Набор из настроек или от агента: только известные объекты, обычные кнопки — по одной. */
export function normalizeToolbar(raw: unknown): ToolbarSetup {
  const r = (raw ?? {}) as { items?: unknown; display?: unknown };
  if (!Array.isArray(r.items)) return DEFAULT_TOOLBAR;
  const known = new Set<string>(TOOLBAR_CATALOG.map((i) => i.id));
  const items: ToolbarItemId[] = [];
  for (const id of r.items) {
    if (typeof id !== "string" || !known.has(id)) continue;
    const item = id as ToolbarItemId;
    if (!isInToolbar(items, item)) items.push(item);
  }
  const display = DISPLAYS.includes(r.display as ToolbarDisplay) ? (r.display as ToolbarDisplay) : DEFAULT_TOOLBAR.display;
  return { items, display };
}
