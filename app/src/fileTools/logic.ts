// «Файл › Уменьшить размер файла…» и «Файл › Сохранить тему…»: чистая логика листа.
import type { FileSizeEstimate } from "../bindings/FileSizeEstimate";
import type { MovieReduceFormat } from "../bindings/MovieReduceFormat";
import type { MovieReduceQuality } from "../bindings/MovieReduceQuality";
import type { ReduceFileSizeCounts } from "../bindings/ReduceFileSizeCounts";
import type { ReduceFileSizeOptions } from "../bindings/ReduceFileSizeOptions";

export const DEFAULT_REDUCE_OPTIONS: ReduceFileSizeOptions = {
  shrinkImages: true,
  trimMedia: true,
  movieFormat: "h264",
  movieQuality: "1080p",
};

export const MOVIE_REDUCE_FORMAT_OPTIONS: readonly { value: MovieReduceFormat; label: string }[] = [
  { value: "h264", label: "Наиболее совместимый (H.264)" },
  { value: "hevc", label: "Видео высокой эффективности (HEVC)" },
  { value: "original", label: "Сохранить исходный формат" },
];

export const MOVIE_REDUCE_QUALITY_OPTIONS: readonly { value: MovieReduceQuality; label: string }[] = [
  { value: "2160p", label: "2160p (4K)" },
  { value: "1080p", label: "1080p" },
  { value: "720p", label: "720p" },
];

/** Размер файла, как пишет macOS в Finder и Keynote: тысячные доли, «835 КБ», «1,2 МБ». */
export function formatFileSize(bytes: number): string {
  if (bytes < 1000) return `${bytes} байт`;
  const units = ["КБ", "МБ", "ГБ"];
  let value = bytes / 1000;
  let unit = 0;
  while (value >= 999.5 && unit < units.length - 1) {
    value /= 1000;
    unit += 1;
  }
  // КБ — целыми, МБ — с одной цифрой после запятой, ГБ — с двумя; нули в конце не пишутся.
  const digits = unit === 0 ? 0 : unit;
  const text = Number(value.toFixed(digits)).toLocaleString("ru-RU", { maximumFractionDigits: digits });
  return `${text} ${units[unit]}`;
}

/** Включён ли хоть один способ уменьшения файла. */
export function anyReduceOptionOn(options: ReduceFileSizeOptions): boolean {
  return options.shrinkImages || options.trimMedia || options.movieFormat !== "original";
}

/** Подзаголовок листа: пока считается — только нынешний размер неизвестен. */
export function estimateLine(estimate: FileSizeEstimate | null, options: ReduceFileSizeOptions | boolean): string {
  if (!estimate) return "Вычисление размера…";
  const enabled = typeof options === "boolean" ? options : anyReduceOptionOn(options);
  const after = enabled ? estimate.reduced : estimate.current;
  return `Текущий размер: ${formatFileSize(estimate.current)}, прогнозируемый размер: ${formatFileSize(after)}`;
}

/** Уменьшать есть что: выбран хотя бы один способ и нашлись подходящие картинки, фильмы или аудио. */
export function canReduce(estimate: FileSizeEstimate | null, options: ReduceFileSizeOptions | boolean): boolean {
  if (!estimate) return false;
  const enabled = typeof options === "boolean" ? options : anyReduceOptionOn(options);
  if (!enabled) return false;
  return estimate.images + estimate.movies + estimate.audio > 0;
}

/** Предупреждение, если часть фильмов или аудиофайлов не удалось перекодировать/обрезать. */
export function reduceFailureWarning(counts: ReduceFileSizeCounts): string | null {
  const plural = (n: number, one: string, few: string, many: string): string => {
    const mod100 = n % 100;
    const mod10 = n % 10;
    if (mod100 >= 11 && mod100 <= 14) return `${n} ${many}`;
    if (mod10 === 1) return `${n} ${one}`;
    if (mod10 >= 2 && mod10 <= 4) return `${n} ${few}`;
    return `${n} ${many}`;
  };
  const parts: string[] = [];
  if (counts.failedMovies > 0) parts.push(plural(counts.failedMovies, "фильм", "фильма", "фильмов"));
  if (counts.failedAudio > 0) parts.push(plural(counts.failedAudio, "аудиофайл", "аудиофайла", "аудиофайлов"));
  if (parts.length === 0) return null;
  return `${parts.join(" и ")} не удалось уменьшить. Исходные файлы сохранены без изменений.`;
}

/** Имя файла темы по умолчанию: имя презентации. */
export function themeFileName(doc: { path: string | null | undefined; title: string | null | undefined }): string {
  const file = doc.path?.split("/").pop()?.replace(/\.mykey$/i, "").trim();
  return `${file || doc.title?.trim() || "Моя тема"}.mykeytheme`;
}

/** Имя уменьшенной копии по умолчанию, как у Keynote: «<имя> (уменьшенная)». */
export function reducedCopyName(doc: { path: string | null | undefined; title: string | null | undefined }): string {
  const file = doc.path?.split("/").pop()?.replace(/\.mykey$/i, "").trim();
  return `${file || doc.title?.trim() || "Презентация"} (уменьшенная).mykey`;
}
