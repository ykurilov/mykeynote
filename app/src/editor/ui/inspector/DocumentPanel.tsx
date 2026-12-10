// Документ: тема и размер слайда.
import { useEffect, useMemo, useState } from "react";

import type { Fill } from "../../../bindings/Fill";
import type { Size } from "../../../bindings/Size";
import type { PresentationKind } from "../../../bindings/PresentationKind";
import type { ShowRecording } from "../../../bindings/ShowRecording";
import type { ShowSettings } from "../../../bindings/ShowSettings";
import type { Theme } from "../../../bindings/Theme";
import { SlideSvg } from "../../../core/SlideSvg";
import { useDocument } from "../../../core/store";
import { PasswordSection } from "../../../password";
import type { SoundtrackMode } from "../../../bindings/SoundtrackMode";
import { clearRecording, recordSlideshow, startSlideshow } from "../../../show";
import { formatRecordingTime } from "../../../show/recording";
import { addSoundtrackFromDialog, execute, seal } from "../../actions";
import { editorApi } from "../../editorApi";
import { useEditor } from "../../editorState";
import { customSlideSize } from "../../logic/slideSize";
import { Captioned, Checkbox, NumberField, Section, Select, Slider } from "../controls";

import { Body, Tabs } from "./common";
import "./slide-animate-document.css";
import { docColorCss } from "../../logic/docColor";
import { gradientCssStops } from "../../logic/gradientStops";

// ---------- Документ

export const SIZES = [
  { value: "1024x768", label: "Стандартный (4:3)" },
  { value: "1920x1080", label: "Широкий экран (16:9)" },
];

const DOCUMENT_TABS = [
  ["document", "Документ"],
  ["audio", "Аудио"],
] as const;

export function DocumentPanel() {
  const { presentation, svgs } = useDocument();
  const [tab, setTab] = useState<"document" | "audio">("document");
  const [customSize, setCustomSize] = useState(false);
  const customThemeSvg = useCustomThemePreview(presentation?.theme, presentation?.slideSize);
  const header = <Tabs tabs={DOCUMENT_TABS} value={tab} onChange={setTab} />;
  if (tab === "audio")
    return (
      <>
        {header}
        <Body>
          {presentation ? (
            <>
              <SoundtrackSection show={presentation.show} />
              <RecordingSection recording={presentation.recording ?? null} />
            </>
          ) : (
            <p className="insp-empty">Нет открытой презентации</p>
          )}
        </Body>
      </>
    );
  if (!presentation)
    return (
      <>
        {header}
        <Body>
          <p className="insp-empty">Нет открытой презентации</p>
        </Body>
      </>
    );
  const theme = presentation.theme;
  const sizeKey = `${presentation.slideSize.width}x${presentation.slideSize.height}`;
  const sizeOptions = [
    ...SIZES,
    ...(SIZES.some((s) => s.value === sizeKey)
      ? []
      : [{ value: sizeKey, label: `Пользовательский (${presentation.slideSize.width} x ${presentation.slideSize.height})` }]),
    { value: CUSTOM_SIZE, label: "Свой размер слайда…" },
  ];
  return (
    <>
      {header}
      <Body>
        <div className="theme-block">
          <SlideSvg
            svg={customThemeSvg ?? svgs[presentation.slides[0]?.id ?? ""]}
            className="theme-block__thumb"
          />
          <div className="theme-block__text">
            <span className="theme-block__caption">Тема</span>
            <span className="theme-block__name">{theme.name}</span>
            <button className="push-btn push-btn--wide" onClick={() => useEditor.getState().set({ themeChooserOpen: true })}>
              Изменить тему
            </button>
          </div>
        </div>
        <ShowSettingsSections settings={presentation.show} />
        <Section title="Размер слайда" className="slide-size-section">
          <div className="insp-line">
            <Select
              label="Размер слайда"
              width="100%"
              value={sizeKey}
              options={sizeOptions}
              onChange={(v) => {
                if (v === CUSTOM_SIZE) return setCustomSize(true);
                const [width, height] = v.split("x").map(Number);
                void execute({ type: "setSlideSize", size: { width, height } });
              }}
            />
          </div>
        </Section>
        <PasswordSection />
      </Body>
      {customSize ? <CustomSizeDialog size={presentation.slideSize} onClose={() => setCustomSize(false)} /> : null}
    </>
  );
}

const CUSTOM_SIZE = "custom";

/** Миниатюра «Пользовательской темы», как у Keynote: образец заголовка и текста темы; у других тем — null (первый слайд).
 * Ядро спрашивается заново, только когда изменилась сама тема или размер, а не ссылка на объект:
 * после правок слайдов плитка не мигает. Пока идёт новый ответ, видна прежняя миниатюра. */
function useCustomThemePreview(theme: Theme | undefined, size: Size | undefined): string | null {
  const custom = theme?.custom === true;
  const key = useMemo(() => (custom && theme && size ? JSON.stringify([theme, size]) : null), [custom, theme, size]);
  const [svg, setSvg] = useState<string | null>(null);
  useEffect(() => {
    if (!key) return;
    const [t, s] = JSON.parse(key) as [Theme, Size];
    let alive = true;
    void editorApi.customThemePreview(t, s).then((answer) => alive && setSvg(answer), () => undefined);
    return () => {
      alive = false;
    };
  }, [key]);
  return key ? svg : null;
}

/** Окно «Свой размер слайда», как у Keynote: ширина и высота в точках. */
function CustomSizeDialog({ size, onClose }: { size: Size; onClose: () => void }) {
  const [width, setWidth] = useState(String(size.width));
  const [height, setHeight] = useState(String(size.height));
  const next = customSlideSize(Number(width), Number(height));
  return (
    <div className="layout-dialog__backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="layout-dialog custom-size-dialog" role="dialog" aria-modal="true" aria-label="Свой размер слайда" onKeyDown={(e) => e.key === "Escape" && (e.stopPropagation(), onClose())}>
        <form
          onSubmit={(e) => {
            e.preventDefault();
            if (!next) return;
            onClose();
            void execute({ type: "setSlideSize", size: next });
          }}
        >
          <p className="layout-dialog__title">Свой размер слайда</p>
          <div className="custom-size-dialog__fields">
            <label className="layout-dialog__field">
              <span>Ширина</span>
              <input inputMode="numeric" value={width} autoFocus onFocus={(e) => e.target.select()} onChange={(e) => setWidth(e.target.value)} />
              <span className="custom-size-dialog__unit">пт</span>
            </label>
            <label className="layout-dialog__field">
              <span>Высота</span>
              <input inputMode="numeric" value={height} onChange={(e) => setHeight(e.target.value)} />
              <span className="custom-size-dialog__unit">пт</span>
            </label>
          </div>
          <div className="layout-dialog__buttons">
            <button type="button" onClick={onClose}>
              Отменить
            </button>
            <button type="submit" className="layout-dialog__primary" disabled={!next}>
              OK
            </button>
          </div>
        </form>
      </div>
    </div>
  );
}

// ---------- Тип презентации и настройки слайд-шоу

type KindName = PresentationKind["type"];
const KINDS: { value: KindName; label: string }[] = [
  { value: "normal", label: "Обычный" },
  { value: "linksOnly", label: "Только ссылки" },
  { value: "selfPlaying", label: "Автовоспроизведение" },
];
/** Задержки «Автовоспроизведения» при первом включении, как в Keynote. */
const DEFAULT_TRANSITION_DELAY_MS = 5000;
const DEFAULT_BUILD_DELAY_MS = 2000;
const DEFAULT_IDLE_RESTART_S = 900;

function ShowSettingsSections({ settings }: { settings: ShowSettings }) {
  const change = (patch: Partial<ShowSettings>) => void execute({ type: "setShowSettings", settings: { ...settings, ...patch } });
  const kind = settings.kind;
  const setKind = (name: KindName) => {
    if (name === kind.type) return;
    change({
      kind:
        name === "selfPlaying"
          ? { type: "selfPlaying", transitionDelayMs: DEFAULT_TRANSITION_DELAY_MS, buildDelayMs: DEFAULT_BUILD_DELAY_MS }
          : { type: name },
    });
  };
  const idle = settings.restartAfterIdleS;
  const setIdle = (seconds: number | undefined) => {
    const { restartAfterIdleS: _drop, ...rest } = settings;
    void execute({ type: "setShowSettings", settings: seconds === undefined ? rest : { ...rest, restartAfterIdleS: seconds } });
  };
  const selfPlaying = kind.type === "selfPlaying";
  const transitionDelayMs = selfPlaying ? kind.transitionDelayMs : DEFAULT_TRANSITION_DELAY_MS;
  const buildDelayMs = selfPlaying ? kind.buildDelayMs : DEFAULT_BUILD_DELAY_MS;
  return (
    <>
      <Section title="Настройки слайд-шоу">
        <div className="insp-checks doc-checks">
          <Checkbox checked={settings.autoplayOnOpen} onChange={(v) => change({ autoplayOnOpen: v })}>
            Автоматически воспроизвести после открытия
          </Checkbox>
          <Checkbox checked={settings.loopShow} onChange={(v) => change({ loopShow: v })}>
            Зациклить слайд-шоу
          </Checkbox>
          <p className="insp-hint doc-checks__hint">Нажмите клавишу Esc, чтобы выйти</p>
          <Checkbox checked={idle !== undefined} onChange={(v) => setIdle(v ? DEFAULT_IDLE_RESTART_S : undefined)}>
            Перезапустить слайд-шоу при ожидании
          </Checkbox>
          <div className="insp-line">
            <NumberField
              label="Минут без действий до перезапуска"
              value={Math.max(1, Math.round((idle ?? DEFAULT_IDLE_RESTART_S) / 60))}
              min={1}
              max={999}
              suffix="мин"
              width={70}
              disabled={idle === undefined}
              onCommit={(m) => setIdle(Math.round(m) * 60)}
            />
          </div>
        </div>
      </Section>
      <Section title="Тип презентации">
        <div className="insp-line">
          <Select<KindName> label="Тип презентации" width="100%" value={kind.type} options={KINDS} onChange={setKind} />
        </div>
        <div className="insp-row presentation-delays">
          <span className="insp-row__label">Задержка:</span>
          <Captioned caption="Переходы">
            <NumberField
              label="Задержка перехода"
              value={transitionDelayMs / 1000}
              min={0}
              max={60}
              step={0.5}
              suffix="с"
              decimals={1}
              width={64}
              disabled={!selfPlaying}
              onCommit={(v) => selfPlaying && change({ kind: { ...kind, transitionDelayMs: Math.round(v * 1000) } })}
            />
          </Captioned>
          <Captioned caption="Анимации">
            <NumberField
              label="Задержка сборки"
              value={buildDelayMs / 1000}
              min={0}
              max={60}
              step={0.5}
              suffix="с"
              decimals={1}
              width={64}
              disabled={!selfPlaying}
              onCommit={(v) => selfPlaying && change({ kind: { ...kind, buildDelayMs: Math.round(v * 1000) } })}
            />
          </Captioned>
        </div>
      </Section>
    </>
  );
}

export function fillCss(f: Fill): string {
  if (f.type === "solid") return docColorCss(f.color);
  if (f.type === "linearGradient")
    return `linear-gradient(${f.angle}deg, ${gradientCssStops(f.stops)})`;
  return "transparent";
}

// ---------- Аудио: саундтрек

const SOUNDTRACK_MODES: { value: SoundtrackMode; label: string }[] = [
  { value: "off", label: "Выкл." },
  { value: "playOnce", label: "Воспроизвести один раз" },
  { value: "loop", label: "Воспроизводить по кругу" },
];

function SoundtrackSection({ show }: { show: ShowSettings }) {
  const st = show.soundtrack;
  const change = (patch: Partial<ShowSettings["soundtrack"]>, coalesce?: { key: string; final: boolean }) =>
    void execute({ type: "setShowSettings", settings: { ...show, soundtrack: { ...st, ...patch } } }, coalesce?.key).then(() =>
      coalesce?.final ? seal() : undefined,
    );
  return (
    <Section title="Саундтрек">
      <div className="insp-line">
        <Select<SoundtrackMode> label="Саундтрек" width="100%" value={st.mode} options={SOUNDTRACK_MODES} onChange={(mode) => change({ mode })} />
      </div>
      <div className="insp-row">
        <span className="insp-row__label">Громкость</span>
        <Slider label="Громкость саундтрека" min={0} max={100} value={Math.round(st.volume * 100)} onChange={(v, final) => change({ volume: v / 100 }, { key: "soundtrack-volume", final })} />
      </div>
      {st.tracks.length ? (
        <ul className="soundtrack-list">
          {st.tracks.map((t, i) => (
            <li key={`${t.media}-${i}`} className="soundtrack-list__item">
              <span className="soundtrack-list__name">{t.name}</span>
              <button className="soundtrack-list__remove" aria-label={`Убрать ${t.name}`} onClick={() => change({ tracks: st.tracks.filter((_, j) => j !== i) })}>
                ×
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="insp-hint">Песни саундтрека играют во время показа, от первого слайда до последнего.</p>
      )}
      <div className="insp-line">
        <button className="push-btn" onClick={() => void addSoundtrackFromDialog()}>
          Добавить аудио…
        </button>
      </div>
    </Section>
  );
}

// ---------- Аудио: запись слайд-шоу (как в Keynote 14 «Документ › Аудио › Запись»)

function RecordingSection({ recording }: { recording: ShowRecording | null }) {
  return (
    <Section title="Запись">
      {recording ? (
        <>
          <p className="insp-hint">
            Запись слайд-шоу — {formatRecordingTime(recording.durationMs)}
            {recording.audio ? " (с голосом)" : " (без голоса)"}.
          </p>
          <div className="insp-line recording-section__split">
            <button type="button" className="push-btn" onClick={() => void recordSlideshow()}>
              Записать…
            </button>
            <button type="button" className="push-btn" onClick={() => void clearRecording()}>
              Очистить
            </button>
          </div>
          <div className="insp-line">
            <button type="button" className="push-btn" onClick={() => void startSlideshow(undefined, undefined, "play")}>
              Воспроизвести запись
            </button>
          </div>
        </>
      ) : (
        <>
          <p className="insp-hint">Запишите голос и переходы между слайдами, чтобы проигрывать презентацию как фильм.</p>
          <div className="insp-line">
            <button type="button" className="push-btn" onClick={() => void recordSlideshow()}>
              Записать…
            </button>
          </div>
        </>
      )}
    </Section>
  );
}
