// Лист «Экспорт презентации» в окне документа, как у Keynote: вкладки форматов,
// параметры выбранного формата, «Отменить», «Отправить копию» и «Сохранить…».
// «Сохранить…» открывает системное окно сохранения листом с кнопкой «Экспортировать»,
// «Отправить копию» — системное меню «Поделиться» с копией файла.
import { useEffect, useRef, useState, type ReactNode } from "react";

import {
  ACCESSIBILITY_OPTIONS,
  EXPORT_TABS,
  IMAGES_FORMAT_OPTIONS,
  MOVIE_CODEC_OPTIONS,
  MOVIE_FPS_OPTIONS,
  MOVIE_RESOLUTION_OPTIONS,
  QUALITY_OPTIONS,
  canSave,
  canTrySave,
  formatMovieDelay,
  movieColorSpaceOptions,
  movieSupportsAlpha,
  movieSupportsHdr,
  normalizeMovieColorSpace,
  passwordProblem,
  type ExportState,
  type ExportTab,
  type ImagesSettings,
  type MovieSettings,
  type PasswordProblem,
  type PasswordSettings,
  type PdfSettings,
} from "./logic";

export function ExportSheet({
  initial,
  exportProgress = null,
  onCancel,
  onSave,
  onShare,
}: {
  initial: ExportState;
  /** Прогресс активного экспорта фильма (`0..1`), либо `null`, если запись не идёт. */
  exportProgress?: number | null;
  onCancel: () => void;
  onSave: (s: ExportState) => void;
  /** «Отправить копию»: место кнопки — для меню «Поделиться». */
  onShare: (s: ExportState, button: DOMRect) => Promise<void>;
}) {
  const [s, setS] = useState(initial);
  const [sharing, setSharing] = useState(false);
  const [problem, setProblem] = useState<PasswordProblem | null>(null);
  const fieldRefs = useRef<Partial<Record<PasswordProblem["field"], HTMLInputElement | null>>>({});
  const busy = exportProgress !== null;
  // Пароль не годится — как у Keynote: красная строка под полем и курсор в нём, лист не закрывается.
  const ready = () => {
    const found = passwordProblem(s);
    if (found) {
      setProblem(found);
      const input = fieldRefs.current[found.field];
      input?.focus();
      input?.select();
    }
    return !found && canSave(s);
  };
  const share = (button: DOMRect) => {
    if (sharing || !ready()) return;
    setSharing(true);
    void onShare(s, button).finally(() => setSharing(false));
  };
  const pdf = (patch: Partial<PdfSettings>) => setS((v) => ({ ...v, pdf: { ...v.pdf, ...patch } }));
  const movie = (patch: Partial<MovieSettings>) => setS((v) => ({ ...v, movie: { ...v.movie, ...patch } }));
  const images = (patch: Partial<ImagesSettings>) => setS((v) => ({ ...v, images: { ...v.images, ...patch } }));
  const password = (patch: Partial<PasswordSettings>) => {
    setProblem(null);
    setS((v) => ({ ...v, password: { ...v.password, ...patch } }));
  };
  const save = () => ready() && onSave(s);

  const passwordBlock = (
    <>
      <Check checked={s.password.on} onChange={(on) => password({ on })} className="ex-sheet__password">
        Требовать пароль для открытия
      </Check>
      {s.password.on && <PasswordFields format={s.tab === "pptx" ? "PowerPoint" : "PDF"} value={s.password} onChange={password} error={problem} fieldRefs={fieldRefs.current} />}
    </>
  );

  return (
    <div className="pw-overlay ex-overlay" onKeyDown={(e) => e.stopPropagation()} onKeyUp={(e) => e.stopPropagation()}>
      <form
        className={`ex-sheet${s.tab === "movie" ? " ex-sheet--movie" : ""}`}
        role="dialog"
        aria-modal
        aria-label="Экспорт презентации"
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
        onKeyDown={(e) => e.key === "Escape" && onCancel()}
      >
        <p className="ex-sheet__title">Экспорт презентации</p>
        <Tabs value={s.tab} onChange={(tab) => setS((v) => ({ ...v, tab, moreOpen: false }))} />

        <div className="ex-sheet__body">
          {s.tab === "pdf" && (
            <>
              <p className="ex-sheet__info">Чтобы создать файл PDF с собственными параметрами макета, нажмите «Файл» &gt; «Напечатать».</p>
              <div className="ex-sheet__grid">
                <Check checked={s.pdf.notes} onChange={(notes) => pdf({ notes })}>Включить заметки докладчика</Check>
                <Check checked={s.pdf.skipped} onChange={(skipped) => pdf({ skipped })}>Включить пропущенные слайды</Check>
                <Check checked={s.pdf.builds} onChange={(builds) => pdf({ builds })}>Включать каждую стадию анимаций</Check>
                <Check checked={s.pdf.comments} onChange={(comments) => pdf({ comments })}>Включить комментарии</Check>
              </div>
              <label className="ex-sheet__quality">
                <span>Качество изображений:</span>
                <Popup value={s.pdf.quality} options={QUALITY_OPTIONS} onChange={(quality) => pdf({ quality })} label="Качество изображений" width={116} />
              </label>
              {passwordBlock}
              <button type="button" className="ex-disclosure" aria-expanded={s.moreOpen} onClick={() => setS((v) => ({ ...v, moreOpen: !v.moreOpen }))}>
                <svg className="ex-disclosure__chevron" width="15" height="15" viewBox="0 0 15 15" aria-hidden>
                  <path d="M5.5 3.5 9.5 7.5 5.5 11.5" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
                </svg>
                Дополнительные параметры
              </button>
              {s.moreOpen && (
                <div className="ex-more">
                  <label className="ex-more__row">
                    <span>Универсальный доступ:</span>
                    <Popup value={s.pdf.accessibility} options={ACCESSIBILITY_OPTIONS} onChange={(accessibility) => pdf({ accessibility })} label="Универсальный доступ" width={128} />
                  </label>
                  <p className="ex-more__note">
                    Добавлять теги к презентации, если количество ячеек таблиц, содержащихся в ней, не превышает 10.000. Добавление тегов увеличивает время экспорта и размер файла.
                  </p>
                </div>
              )}
            </>
          )}
          {s.tab === "pptx" && <div className="ex-sheet__pptx">{passwordBlock}</div>}
          {s.tab === "movie" && (
            <MovieTab
              value={s.movie}
              slideCount={s.slideCount}
              hasRecording={s.hasRecording}
              moreOpen={s.moreOpen}
              onToggleMore={() => setS((v) => ({ ...v, moreOpen: !v.moreOpen }))}
              onChange={movie}
            />
          )}
          {s.tab === "images" && <ImagesTab value={s.images} slideCount={s.slideCount} onChange={images} />}
        </div>

        <div className="ex-sheet__footer">
          {busy ? (
            <div className="ex-progress" role="progressbar" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(exportProgress * 100)}>
              <span className="ex-progress__label">Экспорт фильма… {Math.round(exportProgress * 100)}%</span>
              <span className="ex-progress__track">
                <span className="ex-progress__fill" style={{ width: `${Math.round(exportProgress * 100)}%` }} />
              </span>
            </div>
          ) : (
            <span className="ex-help" aria-hidden>?</span>
          )}
          <button type="button" className="ex-btn ex-btn--cancel" onClick={onCancel}>Отменить</button>
          <button type="button" className="ex-btn ex-btn--share" aria-haspopup="menu" disabled={busy || !canTrySave(s)} onClick={(e) => share(e.currentTarget.getBoundingClientRect())}>
            Отправить копию
            <svg className="ex-btn__chevron" width="7" height="5" viewBox="0 0 7 5" aria-hidden>
              <path d="M0.9 0.9L3.5 3.6L6.1 0.9" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
            </svg>
          </button>
          <button type="submit" className="ex-btn ex-btn--default" disabled={busy || !canTrySave(s)}>Сохранить…</button>
        </div>
      </form>
    </div>
  );
}

/** Вкладка «Изображения» (замер Keynote 14.5, k46/k47: ось контролов x=211 от края листа,
 *  «Все» на 49 пт ниже середины вкладок (k48), «С:» +21, поля «С … по …» с 269 и 349 пт, флажок +33, «Формат» +31, меню 233 пт). */
function ImagesTab({ value: m, slideCount, onChange }: { value: ImagesSettings; slideCount: number; onChange: (patch: Partial<ImagesSettings>) => void }) {
  const slideNumber = (raw: string, fallback: number) => {
    const n = Math.round(Number(raw));
    return Math.max(1, Math.min(slideCount, Number.isFinite(n) ? n : fallback));
  };
  return (
    <div className="ex-images">
      <div className="ex-images__row ex-images__row--top">
        <span className="ex-images__label">Слайды:</span>
        <div className="ex-movie__radios" role="radiogroup" aria-label="Слайды">
          <label className="ex-radio">
            <input type="radio" name="ex-images-slides" checked={m.slideScope === "all"} onChange={() => onChange({ slideScope: "all" })} />
            Все
          </label>
          <div className="ex-movie__inline">
            <label className="ex-radio">
              <input type="radio" name="ex-images-slides" checked={m.slideScope === "range"} onChange={() => onChange({ slideScope: "range" })} />
              С:
            </label>
            <input
              className="pw-field ex-movie__num ex-movie__num--slide"
              type="number"
              min={1}
              max={slideCount}
              disabled={m.slideScope !== "range"}
              aria-label="С какого слайда"
              value={m.fromSlide}
              onChange={(e) => onChange({ fromSlide: slideNumber(e.target.value, 1) })}
            />
            <span className="ex-movie__unit">по</span>
            <input
              className="pw-field ex-movie__num ex-movie__num--slide"
              type="number"
              min={1}
              max={slideCount}
              disabled={m.slideScope !== "range"}
              aria-label="По какой слайд"
              value={m.toSlide}
              onChange={(e) => onChange({ toSlide: slideNumber(e.target.value, slideCount) })}
            />
          </div>
        </div>
      </div>
      <Check checked={m.eachBuildStage} onChange={(eachBuildStage) => onChange({ eachBuildStage })} className="ex-images__stages">
        Создать изображение для каждой стадии анимации
      </Check>
      <div className="ex-images__row ex-images__row--format">
        <span className="ex-images__label">Формат:</span>
        <Popup value={m.format} options={IMAGES_FORMAT_OPTIONS} onChange={(format) => onChange({ format })} label="Формат" width={233} />
      </div>
    </div>
  );
}

function Tabs({ value, onChange }: { value: ExportTab; onChange: (t: ExportTab) => void }) {
  return (
    <div className="ex-tabs" role="tablist">
      {EXPORT_TABS.map((t) => (
        <button
          key={t.id}
          type="button"
          role="tab"
          aria-selected={t.id === value}
          className={`ex-tabs__tab${t.id === value ? " ex-tabs__tab--on" : ""}`}
          style={{ width: t.width }}
          onClick={() => onChange(t.id)}
        >
          {t.label}
        </button>
      ))}
    </div>
  );
}

function Check({
  checked,
  onChange,
  children,
  className,
  disabled,
}: {
  checked: boolean;
  onChange: (v: boolean) => void;
  children: ReactNode;
  className?: string;
  disabled?: boolean;
}) {
  return (
    <label className={`ex-check${disabled ? " ex-check--disabled" : ""}${className ? ` ${className}` : ""}`}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      {children}
    </label>
  );
}

const RESOLUTION_HINTS: Record<MovieSettings["resolution"], string | null> = {
  "720p": "Подходит для создания файлов меньшего размера.",
  "1080p": "Подходит для создания файлов в высоком качестве.",
  "4k": "Подходит для экранов сверхвысокой чёткости.",
  custom: null,
};

function MovieTab({
  value: m,
  slideCount,
  hasRecording,
  moreOpen,
  onToggleMore,
  onChange,
}: {
  value: MovieSettings;
  slideCount: number;
  hasRecording: boolean;
  moreOpen: boolean;
  onToggleMore: () => void;
  onChange: (patch: Partial<MovieSettings>) => void;
}) {
  const playbackOptions = hasRecording
    ? ([
        { value: "selfPlaying", label: "Автовоспроизведение" },
        { value: "recording", label: "Запись слайд-шоу" },
      ] as const)
    : ([{ value: "selfPlaying", label: "Автовоспроизведение" }] as const);

  const hdrAllowed = movieSupportsHdr(m.codec);
  const effectiveColorSpace = normalizeMovieColorSpace(m.codec, m.colorSpace);
  const colorSpaceOptions = movieColorSpaceOptions(m.codec);
  const alphaAllowed = movieSupportsAlpha(m.codec, effectiveColorSpace);
  const resHint = RESOLUTION_HINTS[m.resolution];
  const [slideDelayText, setSlideDelayText] = useState(() => formatMovieDelay(m.slideDelay));
  const [buildDelayText, setBuildDelayText] = useState(() => formatMovieDelay(m.buildDelay));
  const num = (raw: string, fallback: number) => {
    const n = Number(raw.replace(",", "."));
    return Number.isFinite(n) ? n : fallback;
  };
  const commitDelay = (raw: string, fallback: number, key: "slideDelay" | "buildDelay", setText: (t: string) => void) => {
    const val = Math.max(0, Math.min(3600, num(raw, fallback)));
    onChange({ [key]: val });
    setText(formatMovieDelay(val));
  };

  return (
    <div className="ex-movie">
      <div className="ex-movie__row">
        <span className="ex-movie__label">Воспроизведение:</span>
        <Popup
          value={m.playback}
          options={playbackOptions}
          onChange={(playback) => onChange({ playback })}
          label="Воспроизведение"
          width={184}
        />
      </div>

      {m.playback === "selfPlaying" && (
        <>
          <div className="ex-movie__row ex-movie__row--top">
            <span className="ex-movie__label">Слайды:</span>
            <div className="ex-movie__radios" role="radiogroup" aria-label="Слайды">
              <label className="ex-radio">
                <input
                  type="radio"
                  name="ex-movie-slides"
                  checked={m.slideScope === "all"}
                  onChange={() => onChange({ slideScope: "all" })}
                />
                Все
              </label>
              <div className="ex-movie__inline">
                <label className="ex-radio">
                  <input
                    type="radio"
                    name="ex-movie-slides"
                    checked={m.slideScope === "range"}
                    onChange={() => onChange({ slideScope: "range" })}
                  />
                  С:
                </label>
                <input
                  className="pw-field ex-movie__num ex-movie__num--slide"
                  type="number"
                  min={1}
                  max={slideCount}
                  disabled={m.slideScope !== "range"}
                  aria-label="С какого слайда"
                  value={m.fromSlide}
                  onChange={(e) => onChange({ slideScope: "range", fromSlide: Math.max(1, Math.min(slideCount, Math.round(num(e.target.value, 1)))) })}
                />
                <span className="ex-movie__unit">по</span>
                <input
                  className="pw-field ex-movie__num ex-movie__num--slide"
                  type="number"
                  min={1}
                  max={slideCount}
                  disabled={m.slideScope !== "range"}
                  aria-label="По какой слайд"
                  value={m.toSlide}
                  onChange={(e) => onChange({ slideScope: "range", toSlide: Math.max(1, Math.min(slideCount, Math.round(num(e.target.value, slideCount)))) })}
                />
              </div>
            </div>
          </div>

          <div className="ex-movie__row ex-movie__row--slide-delay">
            <span className="ex-movie__label">Переходить к следующему слайду после:</span>
            <div className="ex-movie__inline">
              <input
                className="pw-field ex-movie__num"
                type="text"
                inputMode="decimal"
                aria-label="Переходить к следующему слайду после"
                value={slideDelayText}
                onChange={(e) => {
                  setSlideDelayText(e.target.value);
                  const parsed = Number(e.target.value.replace(",", "."));
                  if (Number.isFinite(parsed) && parsed >= 0) onChange({ slideDelay: Math.min(3600, parsed) });
                }}
                onBlur={() => commitDelay(slideDelayText, m.slideDelay, "slideDelay", setSlideDelayText)}
              />
              <span className="ex-movie__unit">с</span>
            </div>
          </div>

          <div className="ex-movie__row ex-movie__row--build-delay">
            <span className="ex-movie__label">Переходить к следующей анимации после:</span>
            <div className="ex-movie__inline">
              <input
                className="pw-field ex-movie__num"
                type="text"
                inputMode="decimal"
                aria-label="Переходить к следующей анимации после"
                value={buildDelayText}
                onChange={(e) => {
                  setBuildDelayText(e.target.value);
                  const parsed = Number(e.target.value.replace(",", "."));
                  if (Number.isFinite(parsed) && parsed >= 0) onChange({ buildDelay: Math.min(3600, parsed) });
                }}
                onBlur={() => commitDelay(buildDelayText, m.buildDelay, "buildDelay", setBuildDelayText)}
              />
              <span className="ex-movie__unit">с</span>
            </div>
          </div>

          <p className="ex-movie__hint ex-movie__hint--strong">Настройки времени относятся только к событиям по нажатию мышью.</p>
        </>
      )}

      <div className="ex-movie__row ex-movie__row--section">
        <span className="ex-movie__label">Разрешение:</span>
        <div className="ex-movie__inline">
          <Popup
            value={m.resolution}
            options={MOVIE_RESOLUTION_OPTIONS}
            onChange={(resolution) => onChange({ resolution })}
            label="Разрешение"
            width={184}
          />
          {m.resolution === "custom" && (
            <>
              <input
                className="pw-field ex-movie__dim"
                type="number"
                min={16}
                max={7680}
                aria-label="Ширина фильма"
                value={m.customWidth}
                onChange={(e) => onChange({ customWidth: Math.max(16, Math.min(7680, Math.round(num(e.target.value, 1920)))) })}
              />
              <span className="ex-movie__unit">×</span>
              <input
                className="pw-field ex-movie__dim"
                type="number"
                min={16}
                max={7680}
                aria-label="Высота фильма"
                value={m.customHeight}
                onChange={(e) => onChange({ customHeight: Math.max(16, Math.min(7680, Math.round(num(e.target.value, 1080)))) })}
              />
            </>
          )}
        </div>
      </div>

      {resHint && <p className="ex-movie__hint">{resHint}</p>}

      <button type="button" className="ex-disclosure ex-movie__disclosure" aria-expanded={moreOpen} onClick={onToggleMore}>
        <svg className="ex-disclosure__chevron" width="15" height="15" viewBox="0 0 15 15" aria-hidden>
          <path d="M5.5 3.5 9.5 7.5 5.5 11.5" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
        Дополнительные параметры
      </button>

      {moreOpen && (
        <div className="ex-movie__more">
          <div className="ex-movie__row">
            <span className="ex-movie__label ex-movie__label--more">Частота кадров:</span>
            <Popup
              value={m.fps}
              options={MOVIE_FPS_OPTIONS}
              onChange={(fps) => onChange({ fps })}
              label="Частота кадров"
              width={184}
            />
          </div>

          <div className="ex-movie__row">
            <span className="ex-movie__label ex-movie__label--more">Формат:</span>
            <Popup
              value={m.codec}
              options={MOVIE_CODEC_OPTIONS}
              onChange={(codec) => {
                const nextColorSpace = normalizeMovieColorSpace(codec, m.colorSpace);
                onChange({
                  codec,
                  colorSpace: nextColorSpace,
                  transparentBackground: movieSupportsAlpha(codec, nextColorSpace) ? m.transparentBackground : false,
                });
              }}
              label="Формат"
              width={184}
            />
          </div>

          <div className="ex-movie__row">
            <span className="ex-movie__label ex-movie__label--more">Цветовое пространство:</span>
            <MenuPopup
              value={effectiveColorSpace}
              options={colorSpaceOptions}
              disabled={!hdrAllowed}
              onChange={(colorSpace) =>
                onChange({
                  colorSpace,
                  transparentBackground: movieSupportsAlpha(m.codec, colorSpace) ? m.transparentBackground : false,
                })
              }
              label="Цветовое пространство"
              width={184}
            />
          </div>

          <div className="ex-movie__row ex-movie__row--alpha">
            <span className="ex-movie__label ex-movie__label--more" />
            <Check
              checked={alphaAllowed && m.transparentBackground}
              disabled={!alphaAllowed}
              onChange={(transparentBackground) => onChange({ transparentBackground })}
            >
              Экспортировать с прозрачным фоном
            </Check>
          </div>

          <p className="ex-movie__hint ex-movie__hint--more">
            Применимо, когда для фона слайда задан параметр «Нет» либо когда фон{"\u00A0"}прозрачен.
          </p>
        </div>
      )}
    </div>
  );
}

function Popup<T extends string>({
  value,
  options,
  onChange,
  label,
  width,
  disabled,
}: {
  value: T;
  options: readonly { value: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
  width: number;
  disabled?: boolean;
}) {
  return (
    <span className={`ex-popup${disabled ? " ex-popup--disabled" : ""}`} style={{ width }}>
      <select aria-label={label} value={value} disabled={disabled} onChange={(e) => onChange(e.target.value as T)}>
        {options.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
      <span className="ex-popup__arrows" aria-hidden>
        <svg width="9" height="12" viewBox="0 0 9 12">
          <path d="M1.5 4.5 4.5 1.5 7.5 4.5M1.5 7.5 4.5 10.5 7.5 7.5" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </span>
    </span>
  );
}

function MenuPopup<T extends string>({
  value,
  options,
  onChange,
  label,
  width,
  disabled,
}: {
  value: T;
  options: readonly { value: T; label: string }[];
  onChange: (v: T) => void;
  label: string;
  width: number;
  disabled?: boolean;
}) {
  const [open, setOpen] = useState(false);
  const [activeIdx, setActiveIdx] = useState(0);
  const wrapRef = useRef<HTMLSpanElement | null>(null);
  const current = options.find((o) => o.value === value) ?? options[0];

  useEffect(() => {
    if (!open) return;
    const onPointerDown = (e: MouseEvent) => {
      if (wrapRef.current && !wrapRef.current.contains(e.target as Node)) setOpen(false);
    };
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        setOpen(false);
      } else if (e.key === "ArrowDown") {
        e.preventDefault();
        setActiveIdx((i) => Math.min(options.length - 1, i + 1));
      } else if (e.key === "ArrowUp") {
        e.preventDefault();
        setActiveIdx((i) => Math.max(0, i - 1));
      } else if (e.key === "Enter") {
        e.preventDefault();
        const picked = options[activeIdx];
        if (picked) onChange(picked.value);
        setOpen(false);
      }
    };
    document.addEventListener("mousedown", onPointerDown, true);
    window.addEventListener("keydown", onKeyDown, true);
    return () => {
      document.removeEventListener("mousedown", onPointerDown, true);
      window.removeEventListener("keydown", onKeyDown, true);
    };
  }, [open, activeIdx, options, onChange]);

  const toggle = () => {
    if (disabled) return;
    if (!open) {
      const idx = Math.max(0, options.findIndex((o) => o.value === value));
      setActiveIdx(idx);
    }
    setOpen((v) => !v);
  };

  return (
    <span ref={wrapRef} className={`ex-popup ex-popup--menu${disabled ? " ex-popup--disabled" : ""}`} style={{ width }}>
      <button
        type="button"
        className="ex-popup__trigger"
        aria-label={label}
        aria-haspopup="listbox"
        aria-expanded={open}
        disabled={disabled}
        onClick={toggle}
      >
        <span className="ex-popup__value">{current?.label ?? ""}</span>
      </button>
      <span className="ex-popup__arrows" aria-hidden>
        <svg width="9" height="12" viewBox="0 0 9 12">
          <path d="M1.5 4.5 4.5 1.5 7.5 4.5M1.5 7.5 4.5 10.5 7.5 7.5" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </span>
      {open && !disabled && (
        <div className="ex-popup__menu" role="listbox" aria-label={label}>
          {options.map((o, idx) => {
            const selected = o.value === value;
            const highlighted = idx === activeIdx;
            return (
              <button
                key={o.value}
                type="button"
                role="option"
                aria-selected={selected}
                className={`ex-popup__item${highlighted ? " ex-popup__item--active" : ""}`}
                onMouseEnter={() => setActiveIdx(idx)}
                onClick={() => {
                  onChange(o.value);
                  setOpen(false);
                }}
              >
                <span className="ex-popup__check" aria-hidden>
                  {selected && (
                    <svg width="11" height="10" viewBox="0 0 11 10">
                      <path d="M1.5 5.4 4.2 8.2 9.5 1.8" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round" />
                    </svg>
                  )}
                </span>
                <span>{o.label}</span>
              </button>
            );
          })}
        </div>
      )}
    </span>
  );
}

function PasswordFields({
  format,
  value,
  onChange,
  error,
  fieldRefs,
}: {
  format: string;
  value: PasswordSettings;
  onChange: (p: Partial<PasswordSettings>) => void;
  error: PasswordProblem | null;
  fieldRefs: Partial<Record<PasswordProblem["field"], HTMLInputElement | null>>;
}) {
  const field = (key: "password" | "confirm", label: string) => (
    <>
      <label className="ex-pass__row">
        <span>{label}</span>
        <input
          ref={(el) => {
            fieldRefs[key] = el;
          }}
          className="pw-field"
          type="password"
          value={value[key]}
          onChange={(e) => onChange({ [key]: e.target.value })}
        />
      </label>
      {error?.field === key && <p className="ex-pass__error">{error.message}</p>}
    </>
  );
  return (
    <div className="ex-pass">
      <p className="ex-pass__note">Задайте пароль для файла {format}. Это не повлияет на оригинал презентации.</p>
      {field("password", "Пароль:")}
      {field("confirm", "Подтверждение:")}
      <label className="ex-pass__row ex-pass__row--hint">
        <span>
          Подсказка:
          <br />
          (рекомендуется)
        </span>
        <textarea className="pw-field" value={value.hint} onChange={(e) => onChange({ hint: e.target.value })} />
      </label>
    </div>
  );
}
