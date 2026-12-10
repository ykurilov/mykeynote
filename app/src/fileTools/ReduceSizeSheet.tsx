// Лист «Уменьшение размера файла», как у Keynote 14.5: нынешний и прогнозируемый размер,
// флажки «Уменьшать крупные изображения» и «Удалять обрезанное из фильмов и аудиофайлов»,
// «Формат фильма» (H.264 / HEVC / Сохранить исходный формат) и «Качество фильма» (720p / 1080p / 2160p).
// «Уменьшить этот файл» — правка документа одним шагом отмены; «Уменьшить копию…» —
// уменьшенная копия в выбранном месте открывается своим окном, документ не тронут.
import { useEffect, useRef, useState } from "react";

import type { FileSizeEstimate } from "../bindings/FileSizeEstimate";
import type { MovieReduceQuality } from "../bindings/MovieReduceQuality";
import type { ReduceFileSizeOptions } from "../bindings/ReduceFileSizeOptions";
import {
  DEFAULT_REDUCE_OPTIONS,
  MOVIE_REDUCE_FORMAT_OPTIONS,
  MOVIE_REDUCE_QUALITY_OPTIONS,
  canReduce,
  estimateLine,
} from "./logic";

export type ReduceSizeActions = {
  estimate(options: ReduceFileSizeOptions): Promise<FileSizeEstimate>;
  reduceThis(options: ReduceFileSizeOptions): Promise<void>;
  reduceCopy(options: ReduceFileSizeOptions): Promise<void>;
};

export function ReduceSizeSheet({ actions, onClose }: { actions: ReduceSizeActions; onClose: () => void }) {
  const [options, setOptions] = useState<ReduceFileSizeOptions>(DEFAULT_REDUCE_OPTIONS);
  const [estimate, setEstimate] = useState<FileSizeEstimate | null>(null);
  const [detailsOpen, setDetailsOpen] = useState(false);
  const reqId = useRef(0);

  useEffect(() => {
    const id = ++reqId.current;
    void actions.estimate(options).then(
      (e) => {
        if (reqId.current === id) setEstimate(e);
      },
      () => {
        if (reqId.current === id) setEstimate(null);
      },
    );
  }, [actions, options]);

  // Кнопка по умолчанию неактивна, пока считается размер, — фокус может остаться вне листа.
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      e.preventDefault();
      e.stopPropagation();
      onClose();
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  const patch = (next: Partial<ReduceFileSizeOptions>) => setOptions((prev) => ({ ...prev, ...next }));
  const qualityDisabled = options.movieFormat === "original";
  const ready = canReduce(estimate, options);
  const run = (job: (opts: ReduceFileSizeOptions) => Promise<void>) => {
    const snapshot = options;
    onClose();
    void job(snapshot);
  };

  return (
    <div className="pw-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <form
        className="rs-sheet"
        role="dialog"
        aria-modal
        aria-label="Уменьшение размера файла"
        onSubmit={(e) => {
          e.preventDefault();
          if (ready) run(actions.reduceCopy);
        }}
      >
        <p className="rs-sheet__title">Уменьшение размера файла</p>
        <p className="rs-sheet__info">{estimateLine(estimate, options)}</p>
        <div className="rs-sheet__body">
          <span className="rs-sheet__label">Основные:</span>
          <div className="rs-sheet__group">
            <label className="pw-check">
              <input
                type="checkbox"
                checked={options.shrinkImages}
                onChange={(e) => patch({ shrinkImages: e.target.checked })}
              />
              Уменьшать крупные изображения
            </label>
            <label className="pw-check">
              <input
                type="checkbox"
                checked={options.trimMedia}
                onChange={(e) => patch({ trimMedia: e.target.checked })}
              />
              Удалять обрезанное из фильмов и аудиофайлов
            </label>
          </div>

          <span className="rs-sheet__label rs-sheet__section">Формат фильма:</span>
          <div className="rs-sheet__group rs-sheet__section" role="radiogroup" aria-label="Формат фильма">
            {MOVIE_REDUCE_FORMAT_OPTIONS.map((opt) => (
              <label key={opt.value} className="rs-radio">
                <input
                  type="radio"
                  name="rs-movie-format"
                  checked={options.movieFormat === opt.value}
                  onChange={() => patch({ movieFormat: opt.value })}
                />
                {opt.label}
              </label>
            ))}
          </div>

          <span className="rs-sheet__label rs-sheet__section rs-sheet__label--popup">Качество фильма:</span>
          <div className="rs-sheet__group rs-sheet__section">
            <span className={`rs-popup${qualityDisabled ? " rs-popup--disabled" : ""}`}>
              <select
                aria-label="Качество фильма"
                disabled={qualityDisabled}
                value={options.movieQuality}
                onChange={(e) => patch({ movieQuality: e.target.value as MovieReduceQuality })}
              >
                {MOVIE_REDUCE_QUALITY_OPTIONS.map((opt) => (
                  <option key={opt.value} value={opt.value}>
                    {opt.label}
                  </option>
                ))}
              </select>
              <span className="rs-popup__arrows" aria-hidden>
                <svg width="9" height="12" viewBox="0 0 9 12">
                  <path
                    d="M1.5 4.5 4.5 1.5 7.5 4.5M1.5 7.5 4.5 10.5 7.5 7.5"
                    fill="none"
                    stroke="currentColor"
                    strokeWidth="1.5"
                    strokeLinecap="round"
                    strokeLinejoin="round"
                  />
                </svg>
              </span>
            </span>
            <p className="rs-sheet__hint">
              Фильмы в формате HEVC могут не воспроизводиться на более старых моделях Mac, iPhone и iPad.
            </p>
            <button
              type="button"
              className="rs-sheet__more-link"
              aria-expanded={detailsOpen}
              onClick={() => setDetailsOpen((v) => !v)}
            >
              Подробнее…
            </button>
            {detailsOpen && (
              <p className="rs-sheet__hint rs-sheet__hint--details">
                H.264 воспроизводится на всех Mac, iPhone, iPad и Windows. HEVC даёт файлы меньшего размера и требует macOS High Sierra, iOS 11 или новее.
              </p>
            )}
          </div>
        </div>
        <div className="rs-sheet__buttons">
          <button
            type="button"
            className="pw-btn rs-sheet__this"
            disabled={!ready}
            onClick={() => run(actions.reduceThis)}
          >
            Уменьшить этот файл
          </button>
          <button type="button" className="pw-btn" onClick={onClose}>
            Отменить
          </button>
          <button type="submit" className="pw-btn pw-btn--default" disabled={!ready} autoFocus>
            Уменьшить копию
          </button>
        </div>
      </form>
    </div>
  );
}
