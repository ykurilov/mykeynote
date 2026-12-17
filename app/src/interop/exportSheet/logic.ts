// Лист «Экспорт презентации»: вкладки, параметры и что уходит в экспорт.
// Чистые функции — без DOM. Типы фильма берутся из сгенерированных ts-rs биндингов.
import type { MovieCodec } from "../../bindings/MovieCodec";
import type { MovieColorSpace } from "../../bindings/MovieColorSpace";
import type { MovieFrameRate } from "../../bindings/MovieFrameRate";
import type { MovieOptions } from "../../bindings/MovieOptions";
import type { MoviePlayback } from "../../bindings/MoviePlayback";
import type { MovieResolution } from "../../bindings/MovieResolution";
import type { ImagesFormat } from "../../bindings/ImagesFormat";
import type { ImagesOptions } from "../../bindings/ImagesOptions";
import type { SlideRange } from "../../bindings/SlideRange";
import type { Slide } from "../../core/types";
import { pdfBuildStages } from "../../show/pdfStages";

export type { ImagesFormat, ImagesOptions, MovieCodec, MovieColorSpace, MovieFrameRate, MovieOptions, MoviePlayback, MovieResolution, SlideRange };

export type ExportTab = "pdf" | "pptx" | "movie" | "gif" | "images" | "html" | "keynote09";

/** Вкладки в порядке Keynote; ширины — замер Keynote 14 (точки). */
export const EXPORT_TABS: readonly { id: ExportTab; label: string; width: number }[] = [
  { id: "pdf", label: "PDF", width: 53 },
  { id: "pptx", label: "PowerPoint", width: 95 },
  { id: "movie", label: "Фильм", width: 69 },
  { id: "gif", label: "GIF-анимация", width: 115 },
  { id: "images", label: "Изображения", width: 113 },
  { id: "html", label: "HTML", width: 63 },
  { id: "keynote09", label: "Keynote ’09", width: 100 },
];

/** Вкладки, которые уже сохраняют файл. Остальные — следующие этапы. */
const READY: ReadonlySet<ExportTab> = new Set(["pdf", "pptx", "movie", "images"]);

export type MoviePlaybackKind = MoviePlayback["type"];
export type MovieSlideScope = SlideRange["type"];
export type MovieResolutionKind = "720p" | "1080p" | "4k" | "custom";

export const MOVIE_RESOLUTION_OPTIONS: readonly { value: MovieResolutionKind; label: string }[] = [
  { value: "720p", label: "720p" },
  { value: "1080p", label: "1080p" },
  { value: "4k", label: "4K" },
  { value: "custom", label: "Пользовательское" },
];

export const MOVIE_FPS_OPTIONS: readonly { value: MovieFrameRate; label: string }[] = [
  { value: "12", label: "12 кадр/с" },
  { value: "15", label: "15 кадр/с" },
  { value: "23.98", label: "23,98 кадр/с" },
  { value: "24", label: "24 кадр/с" },
  { value: "25", label: "25 кадр/с" },
  { value: "29.97", label: "29,97 кадр/с" },
  { value: "30", label: "30 кадр/с" },
  { value: "50", label: "50 кадр/с" },
  { value: "59.94", label: "59,94 кадр/с" },
  { value: "60", label: "60 кадр/с" },
];

export const MOVIE_CODEC_OPTIONS: readonly { value: MovieCodec; label: string }[] = [
  { value: "h264", label: "H.264" },
  { value: "hevc", label: "HEVC" },
  { value: "proRes422", label: "Apple ProRes 422" },
  { value: "proRes4444", label: "Apple ProRes 4444" },
];

export const MOVIE_COLOR_SPACE_OPTIONS: readonly { value: MovieColorSpace; label: string }[] = [
  { value: "sdr", label: "SDR" },
  { value: "hdrPq", label: "PQ (HDR)" },
  { value: "hdrHlg", label: "Dolby Vision 8.4 (HDR)" },
];

export interface MovieSettings {
  playback: MoviePlaybackKind;
  slideScope: MovieSlideScope;
  fromSlide: number;
  toSlide: number;
  slideDelay: number;
  buildDelay: number;
  resolution: MovieResolutionKind;
  customWidth: number;
  customHeight: number;
  fps: MovieFrameRate;
  codec: MovieCodec;
  colorSpace: MovieColorSpace;
  transparentBackground: boolean;
}

/** «Формат» вкладки «Изображения» — порядок и подписи Keynote 14.5. */
export const IMAGES_FORMAT_OPTIONS: readonly { value: ImagesFormat; label: string }[] = [
  { value: "heic", label: "HEIC" },
  { value: "jpegHigh", label: "JPEG (более высокое качество)" },
  { value: "jpegSmaller", label: "JPEG (меньший размер файла)" },
  { value: "png", label: "PNG" },
  { value: "tiff", label: "TIFF" },
];

export interface ImagesSettings {
  slideScope: MovieSlideScope;
  fromSlide: number;
  toSlide: number;
  /** «Создать изображение для каждой стадии анимации». */
  eachBuildStage: boolean;
  format: ImagesFormat;
}

export interface ExportContext {
  slideCount?: number;
  slideSize?: { width: number; height: number };
  hasRecording?: boolean;
}

export function movieSupportsAlpha(codec: MovieCodec, colorSpace: MovieColorSpace = "sdr"): boolean {
  return colorSpace === "sdr" && (codec === "hevc" || codec === "proRes4444");
}

export function movieSupportsHdr(codec: MovieCodec): boolean {
  return codec === "hevc" || codec === "proRes422" || codec === "proRes4444";
}

export function movieSupportsDolbyVision(codec: MovieCodec): boolean {
  return codec === "hevc";
}

export function movieColorSpaceOptions(codec: MovieCodec): readonly { value: MovieColorSpace; label: string }[] {
  if (codec === "hevc") return MOVIE_COLOR_SPACE_OPTIONS;
  if (movieSupportsHdr(codec)) return MOVIE_COLOR_SPACE_OPTIONS.filter((o) => o.value !== "hdrHlg");
  return MOVIE_COLOR_SPACE_OPTIONS.filter((o) => o.value === "sdr");
}

export function normalizeMovieColorSpace(codec: MovieCodec, colorSpace: MovieColorSpace): MovieColorSpace {
  if (!movieSupportsHdr(codec)) return "sdr";
  if (colorSpace === "hdrHlg" && !movieSupportsDolbyVision(codec)) return "sdr";
  return colorSpace;
}

export function movieExtension(m: MovieSettings): "m4v" | "mov" {
  if (m.codec === "proRes422" || m.codec === "proRes4444") return "mov";
  if (m.codec === "hevc" && m.transparentBackground) return "mov";
  return "m4v";
}

/** Отображение задержки в полях вкладки «Фильм» как в русском Keynote: «5,0», «2,0». */
export function formatMovieDelay(seconds: number): string {
  const safe = Number.isFinite(seconds) && seconds >= 0 ? seconds : 0;
  return safe.toFixed(1).replace(".", ",");
}

export type ImageQuality = "good" | "better" | "best";
export const QUALITY_OPTIONS: readonly { value: ImageQuality; label: string }[] = [
  { value: "good", label: "Хорошее" },
  { value: "better", label: "Лучшее" },
  { value: "best", label: "Наилучшее" },
];

export type Accessibility = "default" | "on" | "off";
export const ACCESSIBILITY_OPTIONS: readonly { value: Accessibility; label: string }[] = [
  { value: "default", label: "По умолчанию" },
  { value: "on", label: "Вкл." },
  { value: "off", label: "Выкл." },
];

export interface PdfSettings {
  notes: boolean;
  builds: boolean;
  skipped: boolean;
  comments: boolean;
  quality: ImageQuality;
  accessibility: Accessibility;
}

export interface PasswordSettings {
  on: boolean;
  password: string;
  confirm: string;
  hint: string;
}

export interface ExportState {
  tab: ExportTab;
  pdf: PdfSettings;
  movie: MovieSettings;
  images: ImagesSettings;
  password: PasswordSettings;
  /** Раскрыты «Дополнительные параметры». */
  moreOpen: boolean;
  /** Сведения о презентации (для вкладки «Фильм»: число слайдов и наличие записи показа). */
  slideCount: number;
  hasRecording: boolean;
}

export function initialExport(tab: ExportTab, ctx?: ExportContext): ExportState {
  const slideCount = Math.max(1, ctx?.slideCount ?? 1);
  const hasRecording = Boolean(ctx?.hasRecording);
  const w = Math.round(ctx?.slideSize?.width ?? 1920);
  const h = Math.round(ctx?.slideSize?.height ?? 1080);
  return {
    tab,
    pdf: { notes: false, builds: false, skipped: false, comments: false, quality: "good", accessibility: "default" },
    movie: {
      playback: hasRecording ? "recording" : "selfPlaying",
      slideScope: "all",
      fromSlide: 1,
      toSlide: slideCount,
      slideDelay: 5,
      buildDelay: 2,
      resolution: "1080p",
      customWidth: w > 0 ? w : 1920,
      customHeight: h > 0 ? h : 1080,
      fps: "30",
      codec: "h264",
      colorSpace: "sdr",
      transparentBackground: false,
    },
    images: { slideScope: "all", fromSlide: 1, toSlide: slideCount, eachBuildStage: false, format: "jpegHigh" },
    password: { on: false, password: "", confirm: "", hint: "" },
    moreOpen: false,
    slideCount,
    hasRecording,
  };
}

/** Расширение файла для текущей вкладки и её настроек. */
export function exportExtension(s: ExportState): string | null {
  if (s.tab === "pdf") return "pdf";
  if (s.tab === "pptx") return "pptx";
  if (s.tab === "movie") return movieExtension(s.movie);
  // Картинки ложатся в папку — у неё расширения нет.
  if (s.tab === "images") return "";
  return null;
}

/** Имя файла в окне сохранения: имя документа (как в заголовке окна) и расширение формата. */
export function exportFileName(doc: { path: string | null | undefined; title: string | null | undefined }, extension: string): string {
  const file = doc.path?.split("/").pop()?.replace(/\.mykey$/i, "").trim();
  const name = file || doc.title?.trim() || "Презентация";
  return extension ? `${name}.${extension}` : name;
}

/** Папка, в которой открывается окно «Экспортировать»: папка презентации, как у Keynote.
 *  Без неё панель открывалась там, куда сохраняли в прошлый раз, и файл уезжал туда. */
export function exportDirectory(doc: { path: string | null | undefined; draft: boolean | undefined }): string | undefined {
  // Черновик «Без названия N» лежит в служебной папке приложения — её не предлагаем.
  if (doc.draft || !doc.path) return undefined;
  const slash = doc.path.lastIndexOf("/");
  return slash > 0 ? doc.path.slice(0, slash) : undefined;
}

/** Кнопки «Сохранить…» и «Отправить копию» активны и при пустом пароле, как у Keynote. */
export function canTrySave(s: ExportState): boolean {
  return READY.has(s.tab);
}

export type PasswordProblem = { field: "password" | "confirm"; message: string };

/** Что не так с паролем по нажатию «Сохранить…». Keynote пишет красным под полем «Пароль»
 * (и при несовпадении тоже), выделяет пароль и убирает надпись, как только печатаешь. */
export function passwordProblem(s: ExportState): PasswordProblem | null {
  if (s.tab === "movie" || s.tab === "images") return null;
  const p = s.password;
  if (!p.on) return null;
  if (p.password === "") return { field: "password", message: "Введите пароль." };
  if (p.password !== p.confirm) return { field: "password", message: "Пароли не совпадают." };
  return null;
}

export function canSave(s: ExportState): boolean {
  if (!READY.has(s.tab)) return false;
  if (s.tab === "images") {
    const m = s.images;
    return m.slideScope === "all" || rangeFits(m.fromSlide, m.toSlide, s.slideCount);
  }
  if (s.tab === "movie") {
    const m = s.movie;
    if (m.playback === "recording" && !s.hasRecording) return false;
    if (m.playback === "selfPlaying" && m.slideScope === "range") {
      if (
        !Number.isFinite(m.fromSlide) ||
        !Number.isFinite(m.toSlide) ||
        m.fromSlide < 1 ||
        m.toSlide < m.fromSlide ||
        m.fromSlide > s.slideCount ||
        m.toSlide > s.slideCount
      ) {
        return false;
      }
    }
    if (m.resolution === "custom") {
      if (
        !Number.isFinite(m.customWidth) ||
        !Number.isFinite(m.customHeight) ||
        m.customWidth < 16 ||
        m.customHeight < 16 ||
        m.customWidth > 7680 ||
        m.customHeight > 7680
      ) {
        return false;
      }
    }
    return true;
  }
  const p = s.password;
  return !p.on || (p.password !== "" && p.password === p.confirm);
}

function rangeFits(from: number, to: number, slideCount: number): boolean {
  return Number.isFinite(from) && Number.isFinite(to) && from >= 1 && from <= to && to <= slideCount;
}

function requiredPassword(s: ExportState): string | null {
  return s.password.on && s.password.password ? s.password.password : null;
}

/** Аргументы команды `show_export_pdf`; `slides` — для стадий анимаций. */
export function pdfRequest(s: ExportState, slides: Slide[] = []) {
  return {
    withNotes: s.pdf.notes,
    includeSkipped: s.pdf.skipped,
    quality: s.pdf.quality,
    password: requiredPassword(s),
    buildStages: s.pdf.builds ? pdfBuildStages(slides) : {},
    // «По умолчанию» — с разметкой, как «Вкл.».
    tagged: s.pdf.accessibility !== "off",
  };
}

/** Аргументы команды `show_export_pptx`. */
export function pptxRequest(s: ExportState) {
  return { password: requiredPassword(s) };
}

/** Аргументы команды `show_export_movie` (строго соответствует ts-rs `MovieOptions`). */
export function movieRequest(s: ExportState, slides: Slide[] = []): MovieOptions {
  const m = s.movie;
  const playback: MoviePlayback =
    m.playback === "recording"
      ? { type: "recording" }
      : {
          type: "selfPlaying",
          slideDelayS: Math.max(0, Number.isFinite(m.slideDelay) ? m.slideDelay : 5),
          buildDelayS: Math.max(0, Number.isFinite(m.buildDelay) ? m.buildDelay : 2),
        };
  const slideRange: SlideRange =
    m.playback === "selfPlaying" && m.slideScope === "range"
      ? { type: "range", from: Math.max(1, Math.round(m.fromSlide)), to: Math.max(1, Math.round(m.toSlide)) }
      : { type: "all" };
  const resolution: MovieResolution =
    m.resolution === "720p"
      ? { type: "p720" }
      : m.resolution === "1080p"
        ? { type: "p1080" }
        : m.resolution === "4k"
          ? { type: "4k" }
          : {
              type: "custom",
              width: Math.max(16, Math.min(7680, Math.round(m.customWidth))),
              height: Math.max(16, Math.min(7680, Math.round(m.customHeight))),
            };
  const colorSpace = normalizeMovieColorSpace(m.codec, m.colorSpace);
  return {
    playback,
    slides: slideRange,
    resolution,
    frameRate: m.fps,
    codec: m.codec,
    colorSpace,
    transparentBackground: movieSupportsAlpha(m.codec, colorSpace) && m.transparentBackground,
    buildStages: pdfBuildStages(slides),
  };
}

/** Аргументы команды `show_export_images` (строго соответствует ts-rs `ImagesOptions`). */
export function imagesRequest(s: ExportState, slides: Slide[] = []): ImagesOptions {
  const m = s.images;
  return {
    slides: m.slideScope === "range" ? { type: "range", from: Math.max(1, Math.round(m.fromSlide)), to: Math.max(1, Math.round(m.toSlide)) } : { type: "all" },
    format: m.format,
    eachBuildStage: m.eachBuildStage,
    buildStages: m.eachBuildStage ? pdfBuildStages(slides) : {},
  };
}
