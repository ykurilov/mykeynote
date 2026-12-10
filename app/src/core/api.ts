// Команды ядра (этап 0). Все изменения документа — только через `execute`:
// так у интерфейса, агента и импорта одна история отмены и одни события.
import { invoke } from "@tauri-apps/api/core";

import type { Fill } from "../bindings/Fill";
import type { Slide } from "../bindings/Slide";
import type { SlideObject } from "../bindings/SlideObject";
import type { FontFace } from "../bindings/FontFace";
import type { EditingText } from "../bindings/EditingText";
import type { LiftedLines } from "../bindings/LiftedLines";
import type { MediaInsertOptions } from "../bindings/MediaInsertOptions";
import type { OptimizeMoviesResult } from "../bindings/OptimizeMoviesResult";
import type { SearchQuery } from "../bindings/SearchQuery";
import type { TextMatch } from "../bindings/TextMatch";
import type { UsedFont } from "../bindings/UsedFont";
import { currentMediaInsertOptions } from "../prefs/appSettings";
import type { Command, CommandResult, DocId, DocumentSummary, MediaInfo, ObjectId, Presentation, SlideId } from "./types";

export const core = {
  listDocuments: () => invoke<DocumentSummary[]>("doc_list"),
  newDocument: () => invoke<DocId>("doc_new"),
  /** «Файл › Дублировать»: копия — новый черновик в своём окне. */
  open: (path: string) => invoke<DocId>("doc_open", { path }),
  /** Сохранить; `path` — «Сохранить как». Возвращает путь файла. */
  save: (doc: DocId, path?: string) => invoke<string>("doc_save", { doc, path: path ?? null }),
  close: (doc: DocId) => invoke<void>("doc_close", { doc }),
  summary: (doc: DocId) => invoke<DocumentSummary>("doc_summary", { doc }),
  /** «Файл › Дополнения › Изменить тип файла»: пакет или один файл (со следующего сохранения). */
  setFileKind: (doc: DocId, isPackage: boolean) => invoke<void>("doc_set_file_kind", { doc, package: isPackage }),
  presentation: (doc: DocId) => invoke<Presentation>("doc_presentation", { doc }),
  /** `coalesceKey` склеивает серию правок (перетаскивание, ввод) в один шаг отмены. */
  execute: (doc: DocId, command: Command, coalesceKey?: string) =>
    invoke<CommandResult>("doc_execute", { doc, command, coalesceKey: coalesceKey ?? null }),
  /** Вставка из буфера: недостающие медиафайлы скопированного приходят в документ вместе с правкой. */
  executePaste: (doc: DocId, command: Command) => invoke<CommandResult>("doc_execute_paste", { doc, command }),
  /** «Скопировать»: запомнить медиафайлы слайдов и объектов для вставки в любой документ. */
  copyClipboardMedia: (doc: DocId, slides: Slide[], objects: SlideObject[]) =>
    invoke<void>("doc_copy_clipboard_media", { doc, slides, objects }),
  /** Картинка скопированного в системный буфер рядом со своим типом, как у Keynote: без `objects` — слайд целиком. */
  clipboardAddPicture: (doc: DocId, slide: SlideId, objects: ObjectId[]) => invoke<void>("window_clipboard_add_picture", { doc, slide, objects }),
  undo: (doc: DocId) => invoke<CommandResult | null>("doc_undo", { doc }),
  redo: (doc: DocId) => invoke<CommandResult | null>("doc_redo", { doc }),
  /** Закончить склейку правок (отпустили мышь, ушли из текста). */
  seal: (doc: DocId) => invoke<void>("doc_seal", { doc }),
  addMedia: (doc: DocId, path: string, options: MediaInsertOptions = currentMediaInsertOptions()) =>
    invoke<AddedMedia>("doc_add_media", { doc, path, options }),
  addVideo: (doc: DocId, path: string, options: MediaInsertOptions = currentMediaInsertOptions(), jobId?: string) =>
    invoke<{ media: MediaInfo; poster?: MediaInfo; conversionNote?: string; conversionAlert?: boolean }>("doc_add_video", {
      doc,
      path,
      options,
      jobId: jobId ?? null,
    }),
  addSlideAudio: (doc: DocId, path: string, options: MediaInsertOptions = currentMediaInsertOptions(), jobId?: string) =>
    invoke<AddedMedia>("doc_add_slide_audio", { doc, path, options, jobId: jobId ?? null }),
  optimizeMovies: (doc: DocId, objectIds: ObjectId[], jobId?: string) =>
    invoke<OptimizeMoviesResult>("doc_optimize_movies", { doc, objectIds, jobId: jobId ?? null }),
  cancelMediaTranscode: (jobId: string) => invoke<boolean>("doc_cancel_media_transcode", { jobId }),
  extractVideoPoster: (doc: DocId, media: string, timeMs: number) =>
    invoke<MediaInfo | null>("doc_extract_video_poster", { doc, media, timeMs }),
  prepareWebVideo: (doc: DocId, url: string) =>
    invoke<import("../bindings/PreparedWebVideo").PreparedWebVideo>("doc_prepare_web_video", { doc, url }),
  previewWebVideo: (url: string) =>
    invoke<import("../bindings/WebVideoPreview").WebVideoPreview>("doc_preview_web_video", { url }),
  /** SVG слайда. `idPrefix` различает слайды на одной странице.
   *  `prompts` — подсказки пустых заполнителей (помечены `data-prompt`); нужны только редактору.
   *  `lifted` — строки или столбцы таблицы, которые сейчас тянут: таблица рисуется без них.
   *  Только для холста на время протяжки: в запас картинок слайдов и миниатюр такой рисунок не кладут.
   *  `transparentBackground` — без фона слайда: окно съёмки фильма с прозрачным фоном.
   *  `editing` — слой холста под полем ввода или над ним (объект остаётся на своём месте в порядке объектов). */
  renderSlideSvg: (doc: DocId, slide: SlideId, idPrefix: string, hidden?: ObjectId[], prompts = false, lifted?: LiftedLines, transparentBackground = false, editing?: EditingText) =>
    invoke<string>("render_slide_svg", { doc, slide, idPrefix, hidden: hidden ?? null, prompts, lifted: lifted ?? null, transparentBackground, editing: editing ?? null }),
  /** Образцы динамических фонов: заливка и её картинка нашим рендером. */
  dynamicBackgrounds: () => invoke<DynamicBackgroundPicture[]>("dynamic_backgrounds_list"),
  /** Картинка своего динамического фона (страница «Свои»). */
  dynamicBackgroundSvg: (fill: Fill, idPrefix: string) => invoke<string>("dynamic_background_svg", { fill, idPrefix }),
  fonts: () => invoke<string[]>("fonts_list"),
  /** Начертания шрифта, реально доступные в системе (Regular, Medium, Bold…). */
  fontFaces: (family: string) => invoke<FontFace[]>("fonts_faces", { family }),
  usedFonts: (doc: DocId) => invoke<UsedFont[]>("doc_used_fonts", { doc }),
  /** «Правка › Поиск»: совпадения по всему документу. */
  find: (doc: DocId, query: SearchQuery) => invoke<TextMatch[]>("doc_find", { doc, query }),
  /** «Заменить» (`only`) или «Заменить все»; сколько заменено. */
  replace: (doc: DocId, query: SearchQuery, withText: string, only?: TextMatch) =>
    invoke<number>("doc_replace", { doc, query, with: withText, only: only ?? null }),
};

export type AddedMedia = { media: MediaInfo; conversionNote?: string; conversionAlert?: boolean };

export type DynamicBackgroundPicture = { id: string; name: string; fill: Extract<Fill, { type: "dynamic" }>; svg: string };
