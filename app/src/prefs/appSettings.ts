// Настройки приложения («MyKeynote › Настройки…»): на вкладке «Основные» — форматы фильмов и картинок при вставке,
// масштабирование изображений и вставка ссылок на видео; на вкладке «Слайд‑шоу» — экраны показа;
// на вкладке «Линейки» — направляющие выравнивания.
import { create } from "zustand";
import type { MediaInsertOptions } from "../bindings/MediaInsertOptions";
import type { GuideOptions } from "../editor/logic/snapping";
import type { RulerUnits } from "../editor/logic/rulerUnits";

const STORAGE_KEY = "mykeynote.appSettings.v1";

export interface AppSettings {
  /** «Оптимизировать медиаконтент для старых устройств» (HEVC/ProRes/HDR → H.264, WebP → JPEG/PNG). */
  optimizeForOlderDevices: boolean;
  /** «Оптимизировать медиаконтент для iPhone и iPad» (ProRes/HDR/>1080p → H.264 ≤ 1080p, WebP → JPEG/PNG). */
  optimizeForIos: boolean;
  /** «Скопировать аудиофайлы и фильмы в документ» (в .mykey всегда включено). */
  copyMediaIntoDocument: boolean;
  /** «Вставлять ссылки на YouTube и Vimeo как видео из интернета». */
  pasteWebVideoLinks: boolean;
  /** «Масштабировать размещенные изображения, чтобы уместить их на слайдах». */
  scalePlacedImagesToFit: boolean;
  /** «Единицы линейки»: поля размера и позиции и ярлычки у курсора (замер k87). */
  rulerUnits: RulerUnits;
  /** «Поместить начало в центр линейки»: ярлычок перемещения считает от центра слайда. */
  rulerOriginCentre: boolean;
  /** «Вид › Показать линейки» (⌘R): у Keynote — для всего приложения, во всех окнах. */
  rulersShown: boolean;
  /** «Показывать единицы линейки в процентах»: подписи линеек — проценты ширины и высоты слайда. */
  rulerPercent: boolean;
  /** «Показывать размеры и позицию при перемещении объектов» — ярлычок у курсора. */
  showSizeAndPosition: boolean;
  /** «Показывать направляющие по центру объекта». */
  guidesAtCentre: boolean;
  /** «Показывать направляющие по краям объекта». */
  guidesAtEdges: boolean;
  /** «Показывать направляющие для согласованных размеров». */
  guidesForSizes: boolean;
  /** «Показывать направляющие для согласованных интервалов». */
  guidesForSpacing: boolean;
  /** «Использовать тактильный отклик при привязке к направляющим». */
  snapHaptics: boolean;
  /** «Направляющие:» — цвет линий прилипания. */
  guideColour: string;
  /** «Направляющие на макете слайда:» — у Keynote красит свои направляющие макета, а их у нас нет: хранится. */
  layoutGuideColour: string;
  /** «Слайд‑шоу › Включить экран докладчика в полноэкранном режиме»: без него при двух экранах окна докладчика нет. */
  presenterInFullscreen: boolean;
}

/** Жёлтый колодцев Keynote (замер k86); при нём линии рисуются откалиброванным цветом из editor.css. */
export const KEYNOTE_GUIDE_COLOUR = "#e8cb44";

export const DEFAULT_APP_SETTINGS: AppSettings = {
  optimizeForOlderDevices: false,
  optimizeForIos: false,
  copyMediaIntoDocument: true,
  pasteWebVideoLinks: true,
  scalePlacedImagesToFit: true,
  rulerUnits: "points",
  rulerOriginCentre: false,
  rulerPercent: false,
  rulersShown: false,
  showSizeAndPosition: true,
  guidesAtCentre: true,
  guidesAtEdges: false,
  guidesForSizes: true,
  guidesForSpacing: true,
  snapHaptics: true,
  guideColour: KEYNOTE_GUIDE_COLOUR,
  layoutGuideColour: KEYNOTE_GUIDE_COLOUR,
  presenterInFullscreen: true,
};

const HEX_COLOUR = /^#[0-9a-f]{6}$/i;
const RULER_UNITS: readonly RulerUnits[] = ["points", "inches", "centimetres"];

/** Сохранённое значение там, где оно есть и того же вида, иначе — по умолчанию. */
function merge(base: AppSettings, patch: Partial<AppSettings>): AppSettings {
  const out: Record<string, unknown> = { ...base };
  for (const key of Object.keys(base) as (keyof AppSettings)[]) {
    const v = patch[key];
    if (typeof v === typeof base[key]) out[key] = v;
  }
  if (!RULER_UNITS.includes(out.rulerUnits as RulerUnits)) out.rulerUnits = base.rulerUnits;
  // Цвет уходит в стиль линий: только #rrggbb.
  for (const key of ["guideColour", "layoutGuideColour"] as const) if (!HEX_COLOUR.test(out[key] as string)) out[key] = base[key];
  return out as unknown as AppSettings;
}

function loadStored(): AppSettings {
  try {
    const raw = typeof localStorage !== "undefined" ? localStorage.getItem(STORAGE_KEY) : null;
    if (!raw) return { ...DEFAULT_APP_SETTINGS };
    return merge(DEFAULT_APP_SETTINGS, JSON.parse(raw) as Partial<AppSettings>);
  } catch {
    return { ...DEFAULT_APP_SETTINGS };
  }
}

function saveStored(s: AppSettings) {
  try {
    if (typeof localStorage !== "undefined") {
      localStorage.setItem(STORAGE_KEY, JSON.stringify(s));
    }
  } catch {
    // Игнорируем отказ хранилища (например, приватный контекст в тестах).
  }
}

interface AppSettingsStore extends AppSettings {
  open: boolean;
  update: (patch: Partial<AppSettings>) => void;
  setOpen: (open: boolean) => void;
  reset: () => void;
}

export const useAppSettings = create<AppSettingsStore>((set, get) => ({
  ...loadStored(),
  open: false,
  update(patch) {
    const next = merge(merge(DEFAULT_APP_SETTINGS, get()), patch);
    saveStored(next);
    set(next);
  },
  setOpen(open) {
    set({ open });
  },
  reset() {
    saveStored(DEFAULT_APP_SETTINGS);
    set({ ...DEFAULT_APP_SETTINGS });
  },
}));

// Другое окно приложения сохранило настройки (⌘R, окно «Настройки») — это окно подхватывает их.
if (typeof window !== "undefined") {
  window.addEventListener("storage", (e) => {
    if (e.key !== STORAGE_KEY) return;
    useAppSettings.setState(loadStored());
  });
}

/** Текущие настройки форматов для передачи в ядро при вставке картинок, фильмов и аудио. */
export function currentMediaInsertOptions(): MediaInsertOptions {
  const s = useAppSettings.getState();
  return {
    optimizeForOlderDevices: s.optimizeForOlderDevices,
    optimizeForIos: s.optimizeForIos,
  };
}

/** Флажки направляющих для прилипания при перемещении и изменении размера. */
export function currentGuideOptions(): GuideOptions {
  const s = useAppSettings.getState();
  return { centres: s.guidesAtCentre, edges: s.guidesAtEdges, sizes: s.guidesForSizes, spacing: s.guidesForSpacing };
}

export function openAppSettings() {
  useAppSettings.getState().setOpen(true);
}

export function closeAppSettings() {
  useAppSettings.getState().setOpen(false);
}
