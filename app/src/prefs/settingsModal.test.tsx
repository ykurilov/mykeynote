// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import {
  closeAppSettings,
  currentGuideOptions,
  currentMediaInsertOptions,
  DEFAULT_APP_SETTINGS,
  KEYNOTE_GUIDE_COLOUR,
  openAppSettings,
  useAppSettings,
} from "./appSettings";
import { SettingsModal, SettingsModalHost } from "./SettingsModal";
import { newImageObject } from "../editor/logic/objects";
import { classifyMediaPath } from "../editor/logic/media";
import { attachColorPanel } from "../editor/colorPanel";

vi.mock("../editor/colorPanel", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../editor/colorPanel")>()),
  attachColorPanel: vi.fn(() => () => {}),
}));

/** Настройки показа в программе (slideshow.json): здесь — в памяти. */
const slideshowStore = vi.hoisted(() => ({ prefs: { scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false }, saved: [] as unknown[] }));
vi.mock("./slideshowPrefs", async (importOriginal) => ({
  ...(await importOriginal<typeof import("./slideshowPrefs")>()),
  watchSlideshowPrefs: vi.fn(async (apply: (p: typeof slideshowStore.prefs) => void) => {
    apply(slideshowStore.prefs);
    return () => {};
  }),
  saveSlideshowPrefs: vi.fn(async (p: typeof slideshowStore.prefs) => {
    slideshowStore.prefs = p;
    slideshowStore.saved.push(p);
    return p;
  }),
}));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement | null = null;
let root: Root | null = null;

function mount(node: React.ReactNode): HTMLDivElement {
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(node));
  return host;
}

beforeEach(() => {
  localStorage.clear();
  useAppSettings.getState().reset();
  closeAppSettings();
});

afterEach(() => {
  if (root) {
    act(() => root!.unmount());
    root = null;
  }
  host?.remove();
  host = null;
});

describe("SettingsModal и форматы медиа при вставке", () => {
  it("переключает настройки форматов и передаёт их в currentMediaInsertOptions", () => {
    openAppSettings();
    const el = mount(createElement(SettingsModalHost));
    const checkboxes = Array.from(el.querySelectorAll<HTMLInputElement>("input[type='checkbox']"));
    expect(checkboxes.length).toBe(5);
    expect(currentMediaInsertOptions()).toEqual({ optimizeForOlderDevices: false, optimizeForIos: false });

    const iosCb = checkboxes.find((c) => c.parentElement?.textContent?.includes("Apple Vision Pro"))!;
    const olderCb = checkboxes.find((c) => c.parentElement?.textContent?.includes("старых устройств"))!;
    expect(iosCb.checked).toBe(false);
    expect(olderCb.checked).toBe(false);
    expect(el.querySelector(".settings-hint")?.textContent).toContain("Формат фильмов и изображений будет сохранен");

    act(() => {
      iosCb.click();
    });
    expect(el.querySelector(".settings-hint")?.textContent).toContain("Apple Vision Pro");

    act(() => {
      olderCb.click();
    });
    expect(el.querySelector(".settings-hint")?.textContent).toContain("более широкой совместимостью");
    expect(currentMediaInsertOptions()).toEqual({ optimizeForOlderDevices: true, optimizeForIos: true });
    expect(JSON.parse(localStorage.getItem("mykeynote.appSettings.v1")!)).toMatchObject({
      optimizeForOlderDevices: true,
      optimizeForIos: true,
    });
  });

  it("закрывается по Escape и по щелчку по фону", () => {
    const onClose = vi.fn();
    const el = mount(createElement(SettingsModal, { settings: DEFAULT_APP_SETTINGS, onChange: vi.fn(), onClose }));
    act(() => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);

    const backdrop = el.querySelector(".settings-backdrop")!;
    act(() => {
      backdrop.dispatchEvent(new MouseEvent("mousedown", { bubbles: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(2);
  });

  it("три кнопки окна, как у Keynote 14.5: красная закрывает, «Свернуть» и «Увеличить» серые и неактивные", () => {
    const onClose = vi.fn();
    const el = mount(createElement(SettingsModal, { settings: DEFAULT_APP_SETTINGS, onChange: vi.fn(), onClose }));
    const buttons = [...el.querySelectorAll<HTMLButtonElement>(".settings-win__buttons button")];
    expect(buttons.map((b) => b.getAttribute("aria-label"))).toEqual(["Закрыть настройки", "Свернуть", "Увеличить"]);
    expect(buttons.map((b) => b.disabled)).toEqual([false, true, true]);
    act(() => buttons[0].click());
    expect(onClose).toHaveBeenCalledTimes(1);
  });

  it("распознаёт расширенные форматы картинок, видео и аудио", () => {
    expect(classifyMediaPath("/tmp/photo.avif")).toBe("image");
    expect(classifyMediaPath("/tmp/scan.bmp")).toBe("image");
    expect(classifyMediaPath("/tmp/scan.jp2")).toBe("image");
    expect(classifyMediaPath("/tmp/clip.3gp")).toBe("video");
    expect(classifyMediaPath("/tmp/clip.mpeg")).toBe("video");
    expect(classifyMediaPath("/tmp/voice.caf")).toBe("audio");
    expect(classifyMediaPath("/tmp/song.flac")).toBe("audio");
    expect(classifyMediaPath("/tmp/song.aiff")).toBe("audio");
  });

  it("newImageObject учитывает настройку масштабирования крупных картинок", () => {
    const info = { id: "img1", mime: "image/png", pixelSize: [4000, 2000] as [number, number], byteLen: 100 };
    const slide = { width: 1920, height: 1080 };
    const scaled = newImageObject(info, slide, undefined, true);
    expect(scaled.frame).toMatchObject({ width: 1920, height: 960 }); // как Keynote: до размера слайда
    const native = newImageObject(info, slide, undefined, false);
    expect(native.frame.width).toBe(4000);
    expect(native.frame.height).toBe(2000);
  });
});

// Вкладка «Линейки», как в Keynote 14.5 (замер k81): флажки направляющих выравнивания и ярлычка размеров и позиции.
describe("SettingsModal: вкладка «Линейки»", () => {
  const rulersTab = (el: HTMLElement) => Array.from(el.querySelectorAll<HTMLButtonElement>("[role='tab']")).find((t) => t.textContent?.includes("Линейки"))!;
  const box = (el: HTMLElement, text: string) =>
    Array.from(el.querySelectorAll<HTMLInputElement>("input[type='checkbox']")).find((c) => c.parentElement?.textContent === text)!;

  it("по умолчанию флажки как в Keynote: центр, размеры, интервалы и ярлычок включены, края выключены", () => {
    expect(DEFAULT_APP_SETTINGS).toMatchObject({
      showSizeAndPosition: true,
      guidesAtCentre: true,
      guidesAtEdges: false,
      guidesForSizes: true,
      guidesForSpacing: true,
    });
  });

  it("переключается на «Линейки», флажки меняют настройки и сохраняются", () => {
    openAppSettings();
    const el = mount(createElement(SettingsModalHost));
    act(() => rulersTab(el).click());
    expect(rulersTab(el).getAttribute("aria-selected")).toBe("true");
    expect(el.querySelector(".settings-win__title")?.textContent).toBe("Линейки");
    expect(box(el, "Показывать размеры и позицию при перемещении объектов").checked).toBe(true);
    expect(box(el, "Показывать направляющие по центру объекта").checked).toBe(true);
    expect(box(el, "Показывать направляющие для согласованных размеров").checked).toBe(true);
    expect(box(el, "Показывать направляющие для согласованных интервалов").checked).toBe(true);
    const edges = box(el, "Показывать направляющие по краям объекта");
    expect(edges.checked).toBe(false);
    act(() => edges.click());
    expect(useAppSettings.getState().guidesAtEdges).toBe(true);
    expect(JSON.parse(localStorage.getItem("mykeynote.appSettings.v1")!)).toMatchObject({ guidesAtEdges: true });
    act(() => box(el, "Показывать направляющие по центру объекта").click());
    expect(useAppSettings.getState().guidesAtCentre).toBe(false);
  });

  it("тактильный отклик: флажок под направляющими, по умолчанию включён, как у Keynote (замер k86)", () => {
    expect(DEFAULT_APP_SETTINGS.snapHaptics).toBe(true);
    openAppSettings();
    const el = mount(createElement(SettingsModalHost));
    act(() => rulersTab(el).click());
    const labels = Array.from(el.querySelectorAll(".settings-row__label")).map((l) => l.textContent);
    expect(labels).toContain("Направляющие:");
    const checks = Array.from(el.querySelectorAll(".settings-check")).map((c) => c.textContent);
    expect(checks.at(-1)).toBe("Использовать тактильный отклик при привязке к направляющим");
    const haptic = box(el, "Использовать тактильный отклик при привязке к направляющим");
    expect(haptic.checked).toBe(true);
    act(() => haptic.click());
    expect(useAppSettings.getState().snapHaptics).toBe(false);
  });

  it("единицы линейки: Пункты, Дюймы, Сантиметры; под ними начало в центре и проценты (замер k87)", () => {
    expect(DEFAULT_APP_SETTINGS).toMatchObject({ rulerUnits: "points", rulerOriginCentre: false, rulerPercent: false });
    openAppSettings();
    const el = mount(createElement(SettingsModalHost));
    act(() => rulersTab(el).click());
    expect(el.querySelector(".settings-row__label")?.textContent).toBe("Единицы линейки:");
    const units = el.querySelector<HTMLSelectElement>("select[aria-label='Единицы линейки']")!;
    expect(Array.from(units.options).map((o) => o.textContent)).toEqual(["Пункты", "Дюймы", "Сантиметры"]);
    expect(units.value).toBe("points");
    act(() => {
      units.value = "centimetres";
      units.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(useAppSettings.getState().rulerUnits).toBe("centimetres");
    const checks = Array.from(el.querySelectorAll(".settings-check")).map((c) => c.textContent);
    expect(checks.slice(0, 3)).toEqual([
      "Показывать размеры и позицию при перемещении объектов",
      "Поместить начало в центр линейки",
      "Показывать единицы линейки в процентах",
    ]);
    act(() => box(el, "Поместить начало в центр линейки").click());
    act(() => box(el, "Показывать единицы линейки в процентах").click());
    expect(useAppSettings.getState()).toMatchObject({ rulerOriginCentre: true, rulerPercent: true });
  });

  it("«Вид › Показать линейки» — настройка приложения: скрыты по умолчанию, другое окно подхватывает ⌘R", () => {
    expect(DEFAULT_APP_SETTINGS.rulersShown).toBe(false);
    useAppSettings.getState().update({ rulersShown: true });
    expect(JSON.parse(localStorage.getItem("mykeynote.appSettings.v1") ?? "{}").rulersShown).toBe(true);
    // Другое окно приложения записало «скрыть» — это окно узнаёт из события хранилища.
    const stored = JSON.stringify({ ...JSON.parse(localStorage.getItem("mykeynote.appSettings.v1")!), rulersShown: false });
    localStorage.setItem("mykeynote.appSettings.v1", stored);
    act(() => window.dispatchEvent(new StorageEvent("storage", { key: "mykeynote.appSettings.v1", newValue: stored })));
    expect(useAppSettings.getState().rulersShown).toBe(false);
  });

  it("цвет направляющих и направляющих на макете: колодцы под подписями, жёлтые, как у Keynote; выбор из панели «Цвета» сохраняется (замер k86)", () => {
    expect(DEFAULT_APP_SETTINGS).toMatchObject({ guideColour: KEYNOTE_GUIDE_COLOUR, layoutGuideColour: KEYNOTE_GUIDE_COLOUR });
    openAppSettings();
    const el = mount(createElement(SettingsModalHost));
    act(() => rulersTab(el).click());
    const labels = Array.from(el.querySelectorAll(".settings-row__label")).map((l) => l.textContent);
    expect(labels).toEqual(["Единицы линейки:", "Направляющие:", "Направляющие на макете слайда:"]);
    for (const [name, key] of [
      ["Цвет направляющих", "guideColour"],
      ["Цвет направляющих на макете слайда", "layoutGuideColour"],
    ] as const) {
      const well = el.querySelector<HTMLButtonElement>(`button.settings-well[aria-label='${name}']`)!;
      expect(well).not.toBeNull();
      act(() => well.click());
      const call = vi.mocked(attachColorPanel).mock.calls.at(-1)!;
      expect(call[0]).toBe(KEYNOTE_GUIDE_COLOUR);
      act(() => call[1]("#ff0000"));
      expect(useAppSettings.getState()[key]).toBe("#ff0000");
    }
  });

  it("цвет направляющих принимается только как #rrggbb, иначе — цвет Keynote", () => {
    const { update } = useAppSettings.getState();
    update({ guideColour: "red; background: url(x)", layoutGuideColour: "#12345" });
    expect(useAppSettings.getState()).toMatchObject({ guideColour: KEYNOTE_GUIDE_COLOUR, layoutGuideColour: KEYNOTE_GUIDE_COLOUR });
    update({ guideColour: "#FF00aa", layoutGuideColour: "#00ff00" });
    expect(useAppSettings.getState()).toMatchObject({ guideColour: "#FF00aa", layoutGuideColour: "#00ff00" });
  });

  it("guideOptions собирает флажки для прилипания", () => {
    useAppSettings.getState().update({ guidesAtEdges: true, guidesForSizes: false });
    expect(currentGuideOptions()).toEqual({ centres: true, edges: true, sizes: false, spacing: true });
  });
});

describe("вкладка «Слайд‑шоу», как у Keynote 14.5", () => {
  const tab = (el: HTMLElement, name: string) => Array.from(el.querySelectorAll<HTMLButtonElement>("[role='tab']")).find((t) => t.textContent?.includes(name))!;
  const input = (el: HTMLElement, text: string) =>
    Array.from(el.querySelectorAll<HTMLInputElement>("input")).find((c) => c.parentElement?.textContent === text)!;
  const open = () => {
    openAppSettings();
    const el = mount(createElement(SettingsModalHost));
    act(() => tab(el, "Слайд‑шоу").click());
    return el;
  };

  it("вкладка между «Основными» и «Линейками»; три раздела и пункты в порядке Keynote", () => {
    const el = open();
    expect(Array.from(el.querySelectorAll("[role='tab']")).map((t) => t.textContent)).toEqual(["Основные", "Слайд‑шоу", "Линейки"]);
    expect(el.querySelector(".settings-win__title")?.textContent).toBe("Слайд‑шоу");
    expect(Array.from(el.querySelectorAll(".settings-row__label")).map((l) => l.textContent)).toEqual(["Отображение:", "Взаимодействие:", "Выход:"]);
    expect(Array.from(el.querySelectorAll(".settings-check, .settings-radio")).map((c) => c.textContent)).toEqual([
      "Изменять масштаб слайдов по размеру экрана",
      "Применить к анимациям размывание движения",
      "Включить экран докладчика в полноэкранном режиме",
      "Показывать окно экрана докладчика в других приложениях",
      "Показывать указатель только на слайдах со ссылками или фильмами",
      "Показывать указатель при использовании мыши или трекпада",
      "Показать элементы управления слайд‑шоу, когда указатель у нижнего края экрана",
      "Показывать элементы управления, если указатель наведен на фильм",
      "Показывать навигатор слайдов при прокрутке",
      "Разрешить переключение между приложениями во время показа",
      "Завершить презентацию после последнего слайда",
      "Требовать пароль, чтобы завершить слайд‑шоу",
    ]);
    expect(Array.from(el.querySelectorAll(".settings-win__body button")).map((b) => b.textContent)).toEqual(["Открыть настройки дисплея", "Задать пароль"]);
    expect(el.querySelector(".settings-footnote")?.textContent).toBe("Некоторые настройки применимы только при воспроизведении слайд‑шоу в полноэкранном режиме.");
  });

  it("экран докладчика в полноэкранном режиме: включён по умолчанию, флажок сохраняется", () => {
    const el = open();
    const box = input(el, "Включить экран докладчика в полноэкранном режиме");
    expect(box.checked).toBe(true);
    expect(box.disabled).toBe(false);
    act(() => box.click());
    expect(useAppSettings.getState().presenterInFullscreen).toBe(false);
    expect(JSON.parse(localStorage.getItem("mykeynote.appSettings.v1")!)).toMatchObject({ presenterInFullscreen: false });
  });

  it("«Завершить презентацию после последнего слайда»: выключен по умолчанию (требование автора), флажок пишет в настройки программы", async () => {
    slideshowStore.prefs = { scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false };
    slideshowStore.saved = [];
    const el = open();
    await act(async () => {});
    const box = input(el, "Завершить презентацию после последнего слайда");
    expect(box.checked).toBe(false);
    expect(box.disabled).toBe(false);
    await act(async () => box.click());
    expect(box.checked).toBe(true);
    expect(slideshowStore.saved).toEqual([{ scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: true }]);
  });

  it("«Изменять масштаб слайдов по размеру экрана»: включён по умолчанию, как у Keynote, флажок пишет в настройки программы", async () => {
    slideshowStore.prefs = { scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false };
    slideshowStore.saved = [];
    const el = open();
    await act(async () => {});
    const box = input(el, "Изменять масштаб слайдов по размеру экрана");
    expect(box.checked).toBe(true);
    expect(box.disabled).toBe(false);
    await act(async () => box.click());
    expect(box.checked).toBe(false);
    expect(slideshowStore.saved).toEqual([{ scaleSlidesToFit: false, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false }]);
  });

  it("«Применить к анимациям размывание движения»: выключен по умолчанию, как у Keynote, флажок пишет в настройки программы", async () => {
    slideshowStore.prefs = { scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false };
    slideshowStore.saved = [];
    const el = open();
    await act(async () => {});
    const box = input(el, "Применить к анимациям размывание движения");
    expect(box.checked).toBe(false);
    expect(box.disabled).toBe(false);
    await act(async () => box.click());
    expect(box.checked).toBe(true);
    expect(slideshowStore.saved).toEqual([{ scaleSlidesToFit: true, motionBlur: true, presenterVisibleToOtherApps: false, exitAfterLastSlide: false }]);
  });

  it("«Показывать окно экрана докладчика в других приложениях»: выключен по умолчанию, как у Keynote, флажок пишет в настройки программы", async () => {
    slideshowStore.prefs = { scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: false, exitAfterLastSlide: false };
    slideshowStore.saved = [];
    const el = open();
    await act(async () => {});
    const box = input(el, "Показывать окно экрана докладчика в других приложениях");
    expect(box.checked).toBe(false);
    expect(box.disabled).toBe(false);
    await act(async () => box.click());
    expect(box.checked).toBe(true);
    expect(slideshowStore.saved).toEqual([{ scaleSlidesToFit: true, motionBlur: false, presenterVisibleToOtherApps: true, exitAfterLastSlide: false }]);
  });

  it("пункты, которых у нас ещё нет, видны в положении Keynote по умолчанию, но бледные", () => {
    const el = open();
    expect(input(el, "Показывать указатель только на слайдах со ссылками или фильмами").checked).toBe(true);
    expect(input(el, "Требовать пароль, чтобы завершить слайд‑шоу").checked).toBe(false);
    expect(input(el, "Требовать пароль, чтобы завершить слайд‑шоу").disabled).toBe(true);
    expect(Array.from(el.querySelectorAll<HTMLButtonElement>(".settings-win__body button")).find((b) => b.textContent === "Задать пароль")!.disabled).toBe(true);
  });
});
