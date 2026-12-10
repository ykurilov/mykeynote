// Команды Tauri этапа A (app/src-tauri/src/editor). Документ меняется
// только через core.execute; здесь — чтение и расчёты в ядре.
import { invoke } from "@tauri-apps/api/core";

import type { CellFormat } from "../bindings/CellFormat";
import type { CombinedShape } from "../bindings/CombinedShape";
import type { ImageAdjustments } from "../bindings/ImageAdjustments";
import type { LineBoxQuery } from "../bindings/LineBoxQuery";
import type { MediaId } from "../bindings/MediaId";
import type { MediaInfo } from "../bindings/MediaInfo";
import type { TextDirectionAnswer } from "./logic/textDirections";
import type { ParagraphLineBoxes } from "../bindings/ParagraphLineBoxes";
import type { ShapeCombine } from "../bindings/ShapeCombine";
import type { Size } from "../bindings/Size";
import type { SlideObject } from "../bindings/SlideObject";
import type { TableObject } from "../bindings/TableObject";
import type { TextContent } from "../bindings/TextContent";
import type { Theme } from "../bindings/Theme";
import type { UserShape } from "../bindings/UserShape";
import type { UserTheme } from "../bindings/UserTheme";
import type { DocId } from "../core/types";

/** Что показывают ячейки таблицы по сетке и почему формулы не посчитались. */
export type TableValuesView = { values: string[][]; errors: (string | null)[][] };

import { currentMediaInsertOptions } from "../prefs/appSettings";

function mediaHeaders(doc: DocId): Record<string, string> {
  const opts = currentMediaInsertOptions();
  return {
    doc,
    ...(opts.optimizeForOlderDevices ? { "x-optimize-older": "1" } : {}),
    ...(opts.optimizeForIos ? { "x-optimize-ios": "1" } : {}),
  };
}

export const editorApi = {
  themes: () => invoke<Theme[]>("editor_themes"),
  /** Миниатюры тем (титульный слайд в размере `size`): пары «id темы → SVG». */
  /** Разделы окна «Выбрать тему» по порядку Keynote: название и id тем. */
  themeCatalog: () => invoke<[string, string[]][]>("editor_theme_catalog"),
  themePreviews: (size: Size) => invoke<[string, string][]>("editor_theme_previews", { size }),
  customThemePreview: (theme: Theme, size: Size) => invoke<string>("editor_custom_theme_preview", { theme, size }),
  /** Свои темы («Файл › Сохранить тему…»): раздел «Мои темы». */
  userThemes: () => invoke<UserTheme[]>("window_user_themes"),
  /** «Мои фигуры»: личная библиотека фигур программы, общая для всех документов. */
  userShapes: () => invoke<UserShape[]>("editor_user_shapes"),
  saveUserShape: (doc: DocId, slide: string, object: string, name?: string) => invoke<UserShape>("editor_save_user_shape", { doc, slide, object, name: name ?? null }),
  renameUserShape: (id: string, name: string) => invoke<UserShape>("editor_rename_user_shape", { id, name }),
  deleteUserShape: (id: string) => invoke<void>("editor_delete_user_shape", { id }),
  /** Фигура для вставки: картинки её заливки уже в документе, id новый. */
  prepareUserShape: (doc: DocId, id: string) => invoke<SlideObject>("editor_prepare_user_shape", { doc, id }),
  /** Поставить свою тему вместо темы документа (с картинками её макетов). */
  /** «Изменить тему…»: `keepStyleChanges` — флажок «Сохранить изменения стиля», `wide` — размер из листа (`null` — прежний). */
  changeTheme: (doc: DocId, id: string, opts: { keepStyleChanges: boolean; wide: boolean | null } = { keepStyleChanges: true, wide: null }) =>
    invoke<void>("editor_change_theme", { doc, id, keepStyleChanges: opts.keepStyleChanges, wide: opts.wide }),
  /** Высота текста при ширине `width` (без внутренних отступов). */
  /** Строки абзацев поля ввода по формуле вёрстки слайда (по запросу на каждый стиль). */
  lineBoxes: (queries: LineBoxQuery[]) => invoke<ParagraphLineBoxes[]>("editor_line_boxes", { queries }),
  /** Направление письма текстов абзацев без своего направления (по первой букве, как вёрстка слайда). */
  textDirections: (texts: string[]) => invoke<TextDirectionAnswer[]>("editor_text_directions", { texts }),
  measureText: (doc: DocId, content: TextContent, width: number) => invoke<number>("editor_measure_text", { doc, content, width }),
  /** Высота текста ячейки таблицы: без зазора под последней строкой, как при подгонке строки в Keynote. */
  measureCellText: (doc: DocId, content: TextContent, width: number) => invoke<number>("editor_measure_text", { doc, content, width, cell: true }),
  /** Строки таблиц с формулами дорастают под показанный результат (`slide` — только на нём). */
  growFormulaRows: (doc: DocId, slide: string | null, coalesceKey?: string) => invoke<boolean>("editor_grow_formula_rows", { doc, slide, coalesceKey }),
  /** Во сколько раз ядро уменьшает текст автоподбором в поле `width`×`height` (без отступов). */
  textFitScale: (doc: DocId, content: TextContent, width: number, height: number) =>
    invoke<number>("editor_text_fit_scale", { doc, content, width, height }),
  /** Общий контур фигур (снизу вверх по слою); `null` — ничего не осталось. */
  combineShapes: (objects: SlideObject[], op: ShapeCombine) => invoke<CombinedShape>("editor_combine_shapes", { objects, op }),
  /** «Разъединить»: контуры частей фигуры по отдельности. */
  breakApart: (object: SlideObject) => invoke<CombinedShape[]>("editor_break_apart", { object }),
  addMediaBytes: (doc: DocId, bytes: Uint8Array) =>
    invoke<import("../core/api").AddedMedia>("editor_add_media_bytes", bytes, { headers: mediaHeaders(doc) }),
  /** Записанный с микрофона звук (WAV/M4A) в библиотеку документа. */
  addSlideAudioBytes: (doc: DocId, bytes: Uint8Array) =>
    invoke<import("../core/api").AddedMedia>("editor_add_slide_audio_bytes", bytes, { headers: mediaHeaders(doc) }),
  /** Сведения о файле картинки (размер для строки «Файл»). */
  mediaInfo: (doc: DocId, media: MediaId) => invoke<MediaInfo>("editor_media_info", { doc, media }),
  /** Что показывают ячейки таблицы (результаты формул) по сетке: `[строка][столбец]`. */
  /** Формулы видят другие таблицы слайда объекта `object` («Таблица 2::B1»). */
  tableValues: (table: TableObject, doc?: DocId, object?: string) =>
    invoke<TableValuesView>("editor_table_values", { table, doc: doc ?? null, object: object ?? null }),
  /** Как ячейка покажет `raw` в формате `format` — по языку документа. */
  formatPreview: (format: CellFormat, raw: string, doc?: DocId) => invoke<string>("editor_format_preview", { format, raw, doc: doc ?? null }),
  /** Гистограмма яркости (256 полос) для «Уровней»; пусто — не растровая. */
  imageHistogram: (doc: DocId, media: MediaId) => invoke<number[]>("editor_image_histogram", { doc, media }),
  /** Регулировки «Улучшить» для картинки; null — не растровая. */
  imageEnhance: (doc: DocId, media: MediaId) => invoke<ImageAdjustments | null>("editor_image_enhance", { doc, media }),
  /** «Удалить фон»: вырез предмета новым файлом PNG (Vision). */
  imageRemoveBackground: (doc: DocId, media: MediaId) => invoke<MediaInfo>("editor_image_remove_background", { doc, media }),
  backgroundRemovalAvailable: () => invoke<boolean>("editor_background_removal_available"),
};
