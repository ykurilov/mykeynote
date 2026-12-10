// Окно «Настройки» («MyKeynote › Настройки…», ⌘,) по живому замеру Keynote 14.5: вкладка «Основные» —
// секции «Правка», «Сохранение» и «Добавление медиафайла» (форматы фильмов и картинок при вставке);
// вкладка «Линейки» — ярлычок размеров и позиции и флажки направляющих выравнивания (замер k81).
import { useEffect, useRef, useState, type ReactNode } from "react";
import { invoke } from "@tauri-apps/api/core";
import { closeAppSettings, useAppSettings, type AppSettings } from "./appSettings";
import { DEFAULT_SLIDESHOW_PREFS, saveSlideshowPrefs, watchSlideshowPrefs, type SlideshowPrefs } from "./slideshowPrefs";
import { Select } from "../editor/ui/controls";
import { attachColorPanel } from "../editor/colorPanel";
import type { RulerUnits } from "../editor/logic/rulerUnits";
import "./settingsModal.css";

export interface SettingsModalProps {
  settings: AppSettings;
  onChange: (patch: Partial<AppSettings>) => void;
  onClose: () => void;
}

/** Динамическая подпись под флажками «Добавление медиафайла», как в Keynote 14.5. */
export function mediaCompatibilityHint(settings: Pick<AppSettings, "optimizeForOlderDevices" | "optimizeForIos">): string {
  if (settings.optimizeForOlderDevices) {
    return "Некоторые фильмы и изображения будут преобразованы в форматы с более широкой совместимостью, чтобы их можно было просматривать на всех устройствах.";
  }
  if (settings.optimizeForIos) {
    return "Неподдерживаемые фильмы будут преобразованы в формат H.264, чтобы их можно было воспроизводить на iPhone, iPad и Apple Vision Pro. Фильмы HEVC могут не воспроизводиться на устройствах с более старыми версиями macOS, iOS и iPadOS.";
  }
  return "Формат фильмов и изображений будет сохранен, но они могут не отображаться на некоторых устройствах или в некоторых версиях macOS, iOS, iPadOS и visionOS.";
}

export function SettingsModalHost() {
  const { open, update, setOpen: _setOpen, reset: _reset, ...settings } = useAppSettings();
  if (!open) return null;
  return <SettingsModal settings={settings} onChange={update} onClose={closeAppSettings} />;
}

type Tab = "general" | "slideshow" | "rulers";

const TABS: { id: Tab; title: string; icon: ReactNode }[] = [
  { id: "general", title: "Основные", icon: <GearIcon /> },
  { id: "slideshow", title: "Слайд‑шоу", icon: <PlayIcon /> },
  { id: "rulers", title: "Линейки", icon: <RulerIcon /> },
];

export function SettingsModal({ settings, onChange, onClose }: SettingsModalProps) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [onClose]);

  const [tab, setTab] = useState<Tab>("general");
  const title = TABS.find((t) => t.id === tab)!.title;

  return (
    <div
      className="settings-backdrop"
      onMouseDown={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="settings-win" role="dialog" aria-modal="true" aria-label={title}>
        <div className="settings-win__header">
          <div className="settings-win__titlebar">
            {/* Как у Keynote 14.5: «Свернуть» и «Увеличить» у окна настроек есть, но серые. */}
            <div className="settings-win__buttons">
              <button type="button" className="settings-win__close" aria-label="Закрыть настройки" onClick={onClose} />
              <button type="button" className="settings-win__inactive" aria-label="Свернуть" disabled />
              <button type="button" className="settings-win__inactive" aria-label="Увеличить" disabled />
            </div>
            <span className="settings-win__title">{title}</span>
          </div>
          <div className="settings-win__tabs" role="tablist" aria-label="Разделы настроек">
            {TABS.map((t) => (
              <button
                key={t.id}
                type="button"
                role="tab"
                aria-selected={t.id === tab}
                className={`settings-win__tab${t.id === tab ? " settings-win__tab--active" : ""}`}
                onClick={() => setTab(t.id)}
              >
                <span className="settings-win__tab-icon" aria-hidden="true">
                  {t.icon}
                </span>
                <span className="settings-win__tab-label">{t.title}</span>
              </button>
            ))}
          </div>
        </div>

        {tab === "general" ? <GeneralTab settings={settings} onChange={onChange} /> : tab === "slideshow" ? <SlideshowTab settings={settings} onChange={onChange} /> : <RulersTab settings={settings} onChange={onChange} />}
      </div>
    </div>
  );
}

type TabProps = Pick<SettingsModalProps, "settings" | "onChange">;

/** Флажок окна настроек с подсказкой при наведении. `disabled` — пункт Keynote, которого у нас ещё нет. */
function Check({ checked, onChange, title, disabled, children }: { checked: boolean; onChange: (checked: boolean) => void; title?: string; disabled?: boolean; children: string }) {
  return (
    <label className={`settings-check${disabled ? " settings-check--disabled" : ""}`} title={title}>
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(e) => onChange(e.target.checked)} />
      <span>{children}</span>
    </label>
  );
}

/** Колодец цвета, как у Keynote в настройках: прямоугольник 52×24 с образцом; щелчок открывает панель «Цвета». */
function Well({ label, value, onPick }: { label: string; value: string; onPick: (hex: string) => void }) {
  const pick = useRef(onPick);
  pick.current = onPick;
  const detach = useRef<(() => void) | null>(null);
  useEffect(() => () => detach.current?.(), []);
  return (
    <button
      type="button"
      className="settings-well"
      aria-label={label}
      onClick={() => {
        detach.current?.();
        detach.current = attachColorPanel(value, (hex) => pick.current(hex.slice(0, 7)), undefined, label);
      }}
    >
      <span className="settings-well__swatch" style={{ background: value }} />
    </button>
  );
}

// В Keynote единиц три, пикселей нет (замер k87).
const RULER_UNIT_OPTIONS: { value: RulerUnits; label: string }[] = [
  { value: "points", label: "Пункты" },
  { value: "inches", label: "Дюймы" },
  { value: "centimetres", label: "Сантиметры" },
];

/** Вкладка «Линейки», как в Keynote 14.5 (замеры k81, k86, k87). */
function RulersTab({ settings, onChange }: TabProps) {
  return (
    <div className="settings-win__body settings-win__body--rulers">
      <div className="settings-row">
        <span className="settings-row__label">Единицы линейки:</span>
        <div className="settings-row__controls">
          <Select<RulerUnits>
            label="Единицы линейки"
            value={settings.rulerUnits}
            options={RULER_UNIT_OPTIONS}
            onChange={(rulerUnits) => onChange({ rulerUnits })}
          />
          <Check checked={settings.showSizeAndPosition} onChange={(v) => onChange({ showSizeAndPosition: v })}>
            Показывать размеры и позицию при перемещении объектов
          </Check>
          <Check checked={settings.rulerOriginCentre} onChange={(v) => onChange({ rulerOriginCentre: v })}>
            Поместить начало в центр линейки
          </Check>
          <Check checked={settings.rulerPercent} onChange={(v) => onChange({ rulerPercent: v })}>
            Показывать единицы линейки в процентах
          </Check>
        </div>
      </div>

      <div className="settings-sep" />

      <div className="settings-row">
        <span className="settings-row__label">Направляющие:</span>
        <div className="settings-row__controls">
          <Well label="Цвет направляющих" value={settings.guideColour} onPick={(guideColour) => onChange({ guideColour })} />
          <Check checked={settings.guidesAtCentre} onChange={(v) => onChange({ guidesAtCentre: v })}>
            Показывать направляющие по центру объекта
          </Check>
          <Check checked={settings.guidesAtEdges} onChange={(v) => onChange({ guidesAtEdges: v })}>
            Показывать направляющие по краям объекта
          </Check>
          <Check checked={settings.guidesForSizes} onChange={(v) => onChange({ guidesForSizes: v })}>
            Показывать направляющие для согласованных размеров
          </Check>
          <Check checked={settings.guidesForSpacing} onChange={(v) => onChange({ guidesForSpacing: v })}>
            Показывать направляющие для согласованных интервалов
          </Check>
          <Check checked={settings.snapHaptics} onChange={(v) => onChange({ snapHaptics: v })}>
            Использовать тактильный отклик при привязке к направляющим
          </Check>
        </div>
      </div>

      <div className="settings-row">
        <span className="settings-row__label">Направляющие на макете слайда:</span>
        <div className="settings-row__controls">
          <Well
            label="Цвет направляющих на макете слайда"
            value={settings.layoutGuideColour}
            onPick={(layoutGuideColour) => onChange({ layoutGuideColour })}
          />
        </div>
      </div>
    </div>
  );
}

const noop = () => {};

/** Радиокнопка окна настроек (пока только бледная — указатель ещё не настраивается). */
function Radio({ checked, disabled, children }: { checked: boolean; disabled?: boolean; children: string }) {
  return (
    <label className={`settings-radio${disabled ? " settings-check--disabled" : ""}`}>
      <input type="radio" name="slideshow-pointer" checked={checked} disabled={disabled} onChange={noop} />
      <span>{children}</span>
    </label>
  );
}

/**
 * Вкладка «Слайд‑шоу», как у Keynote 14.5 (замер g3s-p1: окно 724 pt, флажки через 22 pt, три раздела).
 * Работают «Включить экран докладчика в полноэкранном режиме», «Открыть настройки дисплея» и
 * «Завершить презентацию после последнего слайда» (у нас выключен по умолчанию — требование автора).
 * Остальные пункты стоят в положении Keynote по умолчанию и пока бледные: их оживляют следующими ветками
 * (что из них уже делает показ — см. список отличий от Keynote, «Настройки › Слайд‑шоу»).
 */
function SlideshowTab({ settings, onChange }: TabProps) {
  // Пункты, которые читает и меняет агент (preferences), живут в настройках программы, а не окна.
  const [prefs, setPrefs] = useState<SlideshowPrefs>(DEFAULT_SLIDESHOW_PREFS);
  useEffect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void watchSlideshowPrefs(setPrefs).then((u) => (gone ? u() : (stop = u)));
    return () => {
      gone = true;
      stop?.();
    };
  }, []);
  const changePrefs = (patch: Partial<SlideshowPrefs>) => {
    const next = { ...prefs, ...patch };
    setPrefs(next);
    void saveSlideshowPrefs(next).catch((e) => console.error("Настройки показа:", e));
  };
  return (
    <div className="settings-win__body settings-win__body--slideshow">
      <div className="settings-row">
        <span className="settings-row__label">Отображение:</span>
        <div className="settings-row__controls">
          <Check checked={prefs.scaleSlidesToFit} onChange={(v) => changePrefs({ scaleSlidesToFit: v })}>
            Изменять масштаб слайдов по размеру экрана
          </Check>
          <Check checked={prefs.motionBlur} onChange={(v) => changePrefs({ motionBlur: v })}>
            Применить к анимациям размывание движения
          </Check>
          <Check checked={settings.presenterInFullscreen} onChange={(v) => onChange({ presenterInFullscreen: v })}>
            Включить экран докладчика в полноэкранном режиме
          </Check>
          <Check checked={prefs.presenterVisibleToOtherApps} onChange={(v) => changePrefs({ presenterVisibleToOtherApps: v })}>
            Показывать окно экрана докладчика в других приложениях
          </Check>
          <button type="button" className="settings-button" onClick={() => void invoke("show_open_display_settings").catch((e) => console.error(e))}>
            Открыть настройки дисплея
          </button>
        </div>
      </div>

      <div className="settings-sep" />

      <div className="settings-row">
        <span className="settings-row__label">Взаимодействие:</span>
        <div className="settings-row__controls">
          <Radio checked disabled>Показывать указатель только на слайдах со ссылками или фильмами</Radio>
          <Radio checked={false} disabled>Показывать указатель при использовании мыши или трекпада</Radio>
          <Check checked disabled onChange={noop}>Показать элементы управления слайд‑шоу, когда указатель у нижнего края экрана</Check>
          <Check checked disabled onChange={noop}>Показывать элементы управления, если указатель наведен на фильм</Check>
          <Check checked={false} disabled onChange={noop}>Показывать навигатор слайдов при прокрутке</Check>
          <Check checked={false} disabled onChange={noop}>Разрешить переключение между приложениями во время показа</Check>
        </div>
      </div>

      <div className="settings-sep" />

      <div className="settings-row">
        <span className="settings-row__label">Выход:</span>
        <div className="settings-row__controls">
          <Check checked={prefs.exitAfterLastSlide} onChange={(v) => changePrefs({ exitAfterLastSlide: v })}>
            Завершить презентацию после последнего слайда
          </Check>
          <Check checked={false} disabled onChange={noop}>Требовать пароль, чтобы завершить слайд‑шоу</Check>
          {/* Как у Keynote: «Задать пароль» бледная, пока пароль не требуется. */}
          <button type="button" className="settings-button settings-button--password" disabled>
            Задать пароль
          </button>
          <p className="settings-footnote">Некоторые настройки применимы только при воспроизведении слайд‑шоу в полноэкранном режиме.</p>
        </div>
      </div>
    </div>
  );
}

function GeneralTab({ settings, onChange }: TabProps) {
  const hint = mediaCompatibilityHint(settings);
  return (
        <div className="settings-win__body">
          <div className="settings-row">
            <span className="settings-row__label">Правка:</span>
            <div className="settings-row__controls">
              <label
                className="settings-check"
                title="Выберите для автоматического уменьшения добавленных изображений, чтобы уместить их на слайдах."
              >
                <input
                  type="checkbox"
                  checked={settings.scalePlacedImagesToFit}
                  onChange={(e) => onChange({ scalePlacedImagesToFit: e.target.checked })}
                />
                <span>Масштабировать размещенные изображения, чтобы уместить их на слайдах</span>
              </label>
            </div>
          </div>

          <div className="settings-sep" />

          <div className="settings-row settings-row--save">
            <span className="settings-row__label">Сохранение:</span>
            <div className="settings-row__controls">
              <label
                className="settings-check"
                title="Медиафайлы всегда сохраняются в составе документа .mykey, чтобы презентация открывалась на других устройствах."
              >
                <input
                  type="checkbox"
                  checked={settings.copyMediaIntoDocument}
                  onChange={() => {}}
                />
                <span>Скопировать аудиофайлы и фильмы в документ</span>
              </label>
            </div>
          </div>

          <div className="settings-row settings-row--media">
            <span className="settings-row__label">Добавление медиафайла:</span>
            <div className="settings-row__controls">
              <label
                className="settings-check"
                title="Автоматически превращать вставленные ссылки на YouTube и Vimeo в объект «Видео из интернета»."
              >
                <input
                  type="checkbox"
                  checked={settings.pasteWebVideoLinks}
                  onChange={(e) => onChange({ pasteWebVideoLinks: e.target.checked })}
                />
                <span>Вставлять ссылки на YouTube и Vimeo как видео из интернета</span>
              </label>

              <label
                className="settings-check"
                title="Выберите, чтобы преобразовывать некоторые фильмы и изображения в форматы, которые будут отображаться на iPhone и iPad."
              >
                <input
                  type="checkbox"
                  checked={settings.optimizeForIos}
                  onChange={(e) => onChange({ optimizeForIos: e.target.checked })}
                />
                <span>Оптимизировать медиаконтент для iPhone, iPad и Apple Vision Pro</span>
              </label>

              <label
                className="settings-check"
                title="Выберите, чтобы преобразовывать некоторые фильмы и изображения в форматы, которые будут отображаться на старых моделях устройств с macOS, iOS и iPadOS."
              >
                <input
                  type="checkbox"
                  checked={settings.optimizeForOlderDevices}
                  onChange={(e) => onChange({ optimizeForOlderDevices: e.target.checked })}
                />
                <span>Оптимизировать медиаконтент для старых устройств</span>
              </label>

              <p className="settings-hint">{hint}</p>
            </div>
          </div>
        </div>
  );
}

/** Значок вкладки «Слайд‑шоу»: экран с треугольником «Пуск». */
function PlayIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="none">
      <rect x="2.75" y="4.25" width="18.5" height="14.5" rx="2.2" stroke="currentColor" strokeWidth="1.5" />
      <path d="M10 8.3v6.4l5.3-3.2z" fill="currentColor" />
    </svg>
  );
}

/** «Линейки»: угловая линейка в скруглённой рамке, как у Keynote 14.5 (замер снимка 2x):
 *  рамка 1,5 pt, планки по 10 pt, штрихи 0,75 pt «длинный‑короткий‑короткий‑длинный». */
function RulerIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="none">
      <path
        d="M3 0.75H21A2 2 0 0 1 23 2.75V7.75A2 2 0 0 1 21 9.75H9.75V21.25A2 2 0 0 1 7.75 23.25H3A2.25 2.25 0 0 1 0.75 21V3A2.25 2.25 0 0 1 3 0.75Z"
        stroke="currentColor"
        strokeWidth="1.5"
        strokeLinejoin="round"
      />
      <path d="M1 9.75H9.75" stroke="currentColor" strokeWidth="1.5" />
      <path
        d="M3.25 9.75V4M6 9.75V5.5M9 9.75V5.5M12 9.75V4M14.75 9.75V5.5M17.5 9.75V5.5M20.5 9.75V4M9.75 11.75H4M9.75 14.5H5.5M9.75 17.5H5.5M9.75 20.25H4"
        stroke="currentColor"
        strokeWidth="0.75"
      />
    </svg>
  );
}

const GEAR_TEETH = Array.from({ length: 24 }, (_, i) => (i * Math.PI) / 12);
const GEAR_SPOKES = [0, (2 * Math.PI) / 3, (4 * Math.PI) / 3];
const at = (r: number, a: number) => `${(12 + r * Math.cos(a)).toFixed(2)} ${(12 + r * Math.sin(a)).toFixed(2)}`;

/** Значок «Основные», как у Keynote 14.5 (замер k-set: 22,5 пт): зубчатое колесо с тремя спицами. */
function GearIcon() {
  return (
    <svg width="24" height="24" viewBox="0 0 24 24" fill="none">
      <circle cx="12" cy="12" r="8.2" stroke="currentColor" strokeWidth="1.6" />
      <path d={GEAR_TEETH.map((a) => `M${at(8.6, a)}L${at(11.1, a)}`).join("")} stroke="currentColor" strokeWidth="1.3" />
      <path d={GEAR_SPOKES.map((a) => `M12 12L${at(8, a)}`).join("")} stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" />
    </svg>
  );
}
