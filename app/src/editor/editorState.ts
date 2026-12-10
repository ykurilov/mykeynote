// Состояние редактора, которого нет в документе: что выбрано, что
// редактируется, масштаб, открытая панель. Документ — в core/store.ts.
import { create } from "zustand";

import type { TextMatch } from "../bindings/TextMatch";
import type { Theme } from "../bindings/Theme";
import type { CellSelection } from "./logic/cellSelection";
import type { Rect } from "./logic/geometry";
import type { Guide } from "./logic/snapping";

export type InspectorTab = "format" | "animate" | "document";

/** Точка щелчка в координатах окна; `word` — выделить слово под ней, иначе поставить курсор. */
export interface TextPoint {
  x: number;
  y: number;
  word: boolean;
}

export type Editing =
  | {
      kind: "text";
      object: string;
      selectAll: boolean;
      /** Точка щелчка в окне: курсор в ней, при `word` — выделить слово под ней. */
      at?: TextPoint;
      /** Буква, набранная у выбранного объекта: заменяет выделенный при входе текст, как в Keynote. */
      typed?: string;
    }
  | {
      kind: "cell";
      object: string;
      row: number;
      col: number;
      /** Набрали «=» у выбранной ячейки: редактор формулы с чистого листа. */
      formula?: boolean;
    }
  | null;

export type FocusArea = "canvas" | "navigator";

export interface EditorState {
  /** Выбранные слайды в ленте (текущий слайд — в core/store). */
  selectedSlides: string[];
  slideAnchor: string | null;
  selectedObjects: string[];
  /** Выбранные ячейки таблицы (без ввода текста); прямоугольник — `selectionRange`. */
  activeCell: CellSelection | null;
  /** Выделенная на холсте базовая линия диаграммы (Delete удаляет её). */
  selectedReferenceLine: { object: string; index: number } | null;
  /** Выбранная щелчком серия диаграммы: вкладка «Серии» правит только её, как у Keynote. */
  selectedSeries: { object: string; index: number } | null;
  /** Выбранные вкладки «Формата», последняя — первой (logic/inspectorTabs). */
  formatTabs: string[];
  /** Только что вставленный текстовый блок: пока выделен он один, «Формат» открыт на «Тексте», как у Keynote. */
  insertedTextBox: string | null;
  editing: Editing;
  /** Объект, чей текст правится в строке «Вида › Структура»: холст обводит его серой рамкой, как Keynote. */
  outlineEditing: string | null;
  focus: FocusArea;
  /** Масштаб, с которым слайд показан сейчас, в точках, как у Keynote (при «По размеру окна» — подогнанный). */
  viewZoom: number;
  inspector: InspectorTab | null;
  /** Лента слайдов, пока её край тянут; потом вид берётся из документа. */
  navigatorDrag: { width: number; hidden: boolean } | null;
  guides: Guide[];
  themes: Theme[];
  fonts: string[];
  /** Сколько раз подряд вставили один и тот же буфер (для сдвига копий). */
  pasteCount: number;
  /** Окно режима макетов: удалить макет (с выбором замены) или переименовать. */
  layoutDialog: { kind: "delete" | "rename"; layout: string } | null;
  /** «Просмотреть» в панели «Анимация»: какие анимации слайда сейчас играют на холсте. */
  buildPreview: { slide: string; builds: string[]; nonce: number } | null;
  /** «Просмотреть» у перехода: предыдущий слайд сменяется текущим прямо на холсте. */
  transitionPreview: { slide: string; nonce: number } | null;
  /** Открыта панель «Ячейка › Выделение по условию» (кнопкой инспектора или пунктом «Формата»). */
  cellRulesOpen: boolean;
  /** «Просмотр движения» динамического фона: выключен — фон на холсте стоит. */
  motionPreview: boolean;
  /** Открытый стикер комментария на холсте. */
  openComment: string | null;
  /** Окно ссылки («Формат › Добавить ссылку», ⌘K) у значка этого объекта. */
  linkPopover: string | null;
  /** «Вид › Скрыть панель инструментов» (⌥⌘T). */
  toolbarHidden: boolean;
  /** Открыто окно «Выберите тему» («Файл › Изменить тему…», кнопка инспектора «Документ»). */
  themeChooserOpen: boolean;
  /** Открыто окно версий («Файл › Вернуть к версии › Просмотреть все версии…»). */
  versionsOpen: boolean;
  /** «Вид › Изменение масштаба › Автоцентрировать» (вне «По размеру окна»). */
  autoCenter: boolean;
  /** «Изменить масштаб до выбранного / под размер содержимого»: эта часть слайда займёт окно. */
  zoomTarget: { rect: Rect; nonce: number } | null;
  /** Открыта панель «Найти и заменить» (одна на приложение). */
  findPanelOpen: boolean;
  /** Найденное панелью в этом документе и номер текущего — плашки на холсте. */
  findResults: { matches: TextMatch[]; current: number | null } | null;
  /** Открыта панель «Запись звука» («Вставить › Запись звука»). */
  recordAudioOpen: boolean;
  /** Открыто окно «Добавление/Замена видео из интернета». */
  webVideoModal: { mode: "insert" } | { mode: "replace"; objectId: string } | null;
  set(patch: Partial<EditorState>): void;
  selectObjects(ids: string[]): void;
}

export const useEditor = create<EditorState>((set) => ({
  selectedSlides: [],
  slideAnchor: null,
  selectedObjects: [],
  activeCell: null,
  selectedReferenceLine: null,
  selectedSeries: null,
  formatTabs: [],
  insertedTextBox: null,
  editing: null,
  outlineEditing: null,
  focus: "canvas",
  viewZoom: 1,
  inspector: "format",
  navigatorDrag: null,
  guides: [],
  themes: [],
  fonts: [],
  pasteCount: 0,
  layoutDialog: null,
  motionPreview: true,
  cellRulesOpen: false,
  toolbarHidden: false,
  themeChooserOpen: false,
  versionsOpen: false,
  autoCenter: true,
  zoomTarget: null,
  findPanelOpen: false,
  findResults: null,
  recordAudioOpen: false,
  webVideoModal: null,
  buildPreview: null,
  transitionPreview: null,
  openComment: null,
  linkPopover: null,
  set: (patch) => set(patch),
  selectObjects: (ids) => set({ selectedObjects: ids, activeCell: null, selectedReferenceLine: null, selectedSeries: null, focus: "canvas", cellRulesOpen: false }),
}));
