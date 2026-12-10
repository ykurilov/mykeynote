import { describe, expect, it } from "vitest";

import {
  DEFAULT_REDUCE_OPTIONS,
  MOVIE_REDUCE_FORMAT_OPTIONS,
  MOVIE_REDUCE_QUALITY_OPTIONS,
  canReduce,
  estimateLine,
  formatFileSize,
  reduceFailureWarning,
  reducedCopyName,
  themeFileName,
} from "./logic";

describe("размер файла, как в Keynote", () => {
  it("КБ целыми, МБ с одной цифрой, по тысяче", () => {
    expect(formatFileSize(512)).toBe("512 байт");
    expect(formatFileSize(835_200)).toBe("835 КБ");
    expect(formatFileSize(1_000_000)).toBe("1 МБ");
    expect(formatFileSize(1_240_000)).toBe("1,2 МБ");
    expect(formatFileSize(999_700)).toBe("1 МБ");
    expect(formatFileSize(2_500_000_000)).toBe("2,5 ГБ");
  });

  it("списки форматов и качества фильма совпадают с Keynote 14.5", () => {
    expect(MOVIE_REDUCE_FORMAT_OPTIONS.map((o) => o.label)).toEqual([
      "Наиболее совместимый (H.264)",
      "Видео высокой эффективности (HEVC)",
      "Сохранить исходный формат",
    ]);
    expect(MOVIE_REDUCE_QUALITY_OPTIONS.map((o) => o.label)).toEqual(["2160p (4K)", "1080p", "720p"]);
  });

  it("строка под заголовком следует за настройками", () => {
    const e = { current: 1_000_000, reduced: 835_000, images: 2, movies: 0, audio: 0 };
    expect(estimateLine(e, DEFAULT_REDUCE_OPTIONS)).toBe("Текущий размер: 1 МБ, прогнозируемый размер: 835 КБ");
    expect(
      estimateLine(e, { shrinkImages: false, trimMedia: false, movieFormat: "original", movieQuality: "1080p" }),
    ).toBe("Текущий размер: 1 МБ, прогнозируемый размер: 1 МБ");
    expect(estimateLine(null, DEFAULT_REDUCE_OPTIONS)).toBe("Вычисление размера…");
  });

  it("уменьшать нечего — кнопки неактивны; фильмы и аудио тоже включают кнопки", () => {
    const off = { shrinkImages: false, trimMedia: false, movieFormat: "original" as const, movieQuality: "1080p" as const };
    expect(canReduce({ current: 10, reduced: 10, images: 0, movies: 0, audio: 0 }, DEFAULT_REDUCE_OPTIONS)).toBe(false);
    expect(canReduce({ current: 10, reduced: 5, images: 1, movies: 0, audio: 0 }, off)).toBe(false);
    expect(canReduce({ current: 10, reduced: 5, images: 1, movies: 0, audio: 0 }, DEFAULT_REDUCE_OPTIONS)).toBe(true);
    expect(canReduce({ current: 10, reduced: 5, images: 0, movies: 1, audio: 0 }, DEFAULT_REDUCE_OPTIONS)).toBe(true);
    expect(canReduce({ current: 10, reduced: 5, images: 0, movies: 0, audio: 1 }, DEFAULT_REDUCE_OPTIONS)).toBe(true);
    expect(canReduce(null, DEFAULT_REDUCE_OPTIONS)).toBe(false);
  });

  it("имена файлов по имени презентации", () => {
    expect(themeFileName({ path: "/a/План.mykey", title: "x" })).toBe("План.mykeytheme");
    expect(themeFileName({ path: null, title: "Отчёт" })).toBe("Отчёт.mykeytheme");
    expect(reducedCopyName({ path: "/a/План.mykey", title: "x" })).toBe("План (уменьшенная).mykey");
  });

  it("предупреждение о фильмах и аудио, которые не удалось уменьшить", () => {
    expect(reduceFailureWarning({ images: 1, movies: 1, audio: 0, failedMovies: 0, failedAudio: 0 })).toBeNull();
    expect(reduceFailureWarning({ images: 0, movies: 0, audio: 0, failedMovies: 1, failedAudio: 0 })).toContain(
      "1 фильм не удалось уменьшить",
    );
    expect(reduceFailureWarning({ images: 0, movies: 0, audio: 0, failedMovies: 2, failedAudio: 0 })).toContain(
      "2 фильма не удалось уменьшить",
    );
    expect(reduceFailureWarning({ images: 0, movies: 0, audio: 0, failedMovies: 5, failedAudio: 0 })).toContain(
      "5 фильмов не удалось уменьшить",
    );
    expect(reduceFailureWarning({ images: 0, movies: 0, audio: 0, failedMovies: 1, failedAudio: 2 })).toContain(
      "1 фильм и 2 аудиофайла не удалось уменьшить",
    );
  });
});
