// @vitest-environment happy-dom
// Вкладка «Действие» как у Keynote (s61): «Просмотреть» рядом с «Изменить», «Ускорение» — подпись над списком,
// «Порядок» — отдельным разделом, «Добавить действие» — кнопка по центру.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

const previews: { slide: string; builds: string[] }[] = [];
const executed: unknown[] = [];
vi.mock("../../actions", () => ({
  execute: (cmd: unknown) => {
    executed.push(cmd);
    return Promise.resolve();
  },
  seal: () => undefined,
  updateObjects: (_f: unknown, opts: unknown) => {
    executed.push({ type: "updateObjects", opts });
    return Promise.resolve();
  },
  previewBuilds: (slide: string, builds: string[]) => previews.push({ slide, builds }),
}));

import { galleryObject, shapeObject, slide } from "../../../show/testSlides";
import { galleryPreviewId } from "../../../show/schedule";
import type { GalleryTransition } from "../../../bindings/GalleryTransition";
import { addAction, makeActionEffect } from "../../logic/buildActions";
import { syncGalleryBuilds } from "../../logic/gallery";
import { useDocument } from "../../../core/store";
import { useEditor } from "../../editorState";
import { ActionBody } from "./ActionPanel";
import { BuildOrderWindow, useBuildOrderWindow } from "./BuildOrderWindow";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const object = shapeObject("a");
const { builds, added } = addAction([], "a", null, makeActionEffect("opacity"));
const s = slide("s", { objects: [object], builds });

async function mount() {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ActionBody, { slide: s, object })));
}
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  previews.length = 0;
  executed.length = 0;
});
const button = (text: string) => [...document.querySelectorAll("button")].find((b) => b.textContent === text) as HTMLButtonElement | undefined;

describe("вкладка «Действие»", () => {
  it("«Просмотреть» проигрывает выбранное действие на холсте", async () => {
    await mount();
    expect(document.querySelector(".effect-block--action .effect-block__buttons")?.textContent).toBe("ИзменитьПросмотреть");
    await act(async () => button("Просмотреть")!.click());
    expect(previews).toEqual([{ slide: "s", builds: [added.id] }]);
  });

  it("значок по эффекту действия — для своего цвета", async () => {
    await mount();
    expect(document.querySelector(".effect-block--action .effect-block__icon")?.getAttribute("data-effect")).toBe("opacity");
  });

  it("«Ускорение» — заголовок раздела над списком, «Порядок» — отдельный раздел", async () => {
    await mount();
    const accel = [...document.querySelectorAll(".insp-section")].find((x) => x.querySelector(".insp-section__title")?.textContent === "Ускорение");
    expect(accel?.querySelector(".insp-row")).toBeNull();
    expect(accel?.querySelector(".popup")).not.toBeNull();
    const order = [...document.querySelectorAll(".insp-section")].find((x) => x.querySelector(".insp-row__label")?.textContent === "Порядок");
    expect(order).toBeDefined();
    expect(order?.querySelector(".insp-section__title")).toBeNull();
  });

  it("«Добавить действие» — кнопка по центру, не на всю ширину", async () => {
    await mount();
    expect(button("Добавить действие")?.className).toContain("action-add");
    expect(button("Добавить действие")?.closest(".action-add-row")).not.toBeNull();
  });
});

describe("вкладка «Действие» для галереи изображений", () => {
  async function mountGallery(transition?: GalleryTransition, count = 2) {
    const obj = galleryObject("g1", count, transition);
    const sl = slide("sg", { objects: [obj], builds: [] });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ActionBody, { slide: sl, object: obj })));
  }

  it("«Нет» показывает заглушку и кнопку «Добавить эффект»", async () => {
    await mountGallery({ type: "none" });
    expect(document.body.textContent).toContain("Нет эффектов с анимацией");
    expect(button("Добавить эффект")).toBeDefined();
    expect(button("Изменить")).toBeUndefined();
  });

  it("«Появление» по умолчанию — только шапка без длительности и направления", async () => {
    await mountGallery(undefined, 2);
    expect(document.querySelector(".effect-block__name")?.textContent).toBe("Появление");
    expect(button("Изменить")).toBeDefined();
    expect(button("Просмотреть")?.disabled).toBe(false);
    expect(document.querySelectorAll(".insp-section")).toHaveLength(0);
    await act(async () => button("Просмотреть")!.click());
    expect(previews).toEqual([{ slide: "sg", builds: [galleryPreviewId("g1")] }]);
  });

  it("«Наплыв» показывает раздел «Длительность» и строку «Порядок»", async () => {
    await mountGallery({ type: "dissolve", durationMs: 500 });
    expect(document.querySelector(".effect-block__name")?.textContent).toBe("Наплыв");
    const titles = [...document.querySelectorAll(".insp-section__title")].map((x) => x.textContent);
    expect(titles).toEqual(["Длительность"]);
    const order = [...document.querySelectorAll(".insp-section")].find((x) => x.querySelector(".insp-row__label")?.textContent === "Порядок");
    expect(order).toBeDefined();
    expect(order?.querySelector<HTMLSelectElement>("select")?.value).toBe("1");
  });

  it("«Выцветание и перемещение» показывает «Длительность и направление», «Дистанция перемещения» и «Порядок»", async () => {
    await mountGallery({ type: "fadeAndMove", durationMs: 500, direction: "left", travelDistance: 100 });
    expect(document.querySelector(".effect-block__name")?.textContent).toBe("Выцветание и перемещение");
    const titles = [...document.querySelectorAll(".insp-section__title")].map((x) => x.textContent);
    expect(titles).toEqual(["Длительность и направление", "Дистанция перемещения"]);
    expect([...document.querySelectorAll(".insp-row__label")].map((x) => x.textContent)).toContain("Порядок");
  });

  it("«Смещение внутрь» показывает «Длительность и направление» и «Порядок» без «Дистанции перемещения»", async () => {
    await mountGallery({ type: "moveIn", durationMs: 500, direction: "right" });
    expect(document.querySelector(".effect-block__name")?.textContent).toBe("Смещение внутрь");
    const titles = [...document.querySelectorAll(".insp-section__title")].map((x) => x.textContent);
    expect(titles).toEqual(["Длительность и направление"]);
    expect([...document.querySelectorAll(".insp-row__label")].map((x) => x.textContent)).toContain("Порядок");
  });

  it("«Просмотреть» и «Порядок» отключены, если в галерее меньше 2 кадров", async () => {
    await mountGallery({ type: "dissolve", durationMs: 500 }, 1);
    expect(button("Просмотреть")?.disabled).toBe(true);
    const orderSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Порядок действия"]');
    expect(orderSelect?.disabled).toBe(true);
  });

  it("при 3+ кадрах «Порядок» показывает номер строки видимого кадра, как у Keynote 14.5", async () => {
    const obj = galleryObject("g1", 3, { type: "dissolve", durationMs: 500 });
    const builds = syncGalleryBuilds([], obj, { type: "dissolve", durationMs: 500 })!;
    const sl = slide("sg", { objects: [obj], builds });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ActionBody, { slide: sl, object: obj })));
    const orderSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Порядок действия"]')!;
    expect(orderSelect.disabled).toBe(false);
    expect(orderSelect.value).toBe("1");
  });

  it("на последнем кадре галереи раздела «Порядок» нет, как у Keynote 14.5", async () => {
    const base = galleryObject("g1", 3, { type: "dissolve", durationMs: 500 });
    const obj = { ...base, content: { ...base.content, current: 2 } } as typeof base;
    const builds = syncGalleryBuilds([], obj, { type: "dissolve", durationMs: 500 })!;
    const sl = slide("sg", { objects: [obj], builds });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ActionBody, { slide: sl, object: obj })));
    expect(document.querySelector('select[aria-label="Порядок действия"]')).toBeNull();
  });

  it("выбор «Порядок» переставляет сборку смены кадра в списке сборок одной командой (одна отмена)", async () => {
    const obj = galleryObject("g1", 2, { type: "dissolve", durationMs: 500 });
    const shape = shapeObject("s1");
    const otherBuild = {
      id: "b-shape",
      object: "s1",
      phase: "in" as const,
      effect: { type: "dissolve" as const },
      trigger: { type: "onClick" as const },
      durationMs: 1000,
      delivery: "allAtOnce" as const,
    };
    const galBuild = {
      id: "b-gal",
      object: "g1",
      phase: "action" as const,
      effect: { type: "dissolve" as const },
      trigger: { type: "onClick" as const },
      durationMs: 500,
      delivery: "allAtOnce" as const,
    };
    const sl = slide("sg", { objects: [shape, obj], builds: [otherBuild, galBuild] });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    await act(async () => root!.render(createElement(ActionBody, { slide: sl, object: obj })));

    const orderSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Порядок действия"]')!;
    expect(orderSelect.value).toBe("2");
    expect([...orderSelect.options].map((o) => o.value)).toEqual(["1", "2"]);

    await act(async () => {
      orderSelect.value = "1";
      orderSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(executed).toHaveLength(1);
    expect(executed[0]).toEqual({
      type: "setBuilds",
      slide: "sg",
      builds: [galBuild, otherBuild],
    });
  });

  it("у галереи с 3 кадрами каждая строка смены — отдельная сборка: подсвечена строка видимого кадра, щелчок по строке показывает её кадр", async () => {
    const gal = {
      id: "g3",
      frame: { x: 94.5, y: 215, width: 1731, height: 609, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: {
        type: "gallery" as const,
        images: [
          { media: "m1", description: "", fileName: "1_r.png" },
          { media: "m2", description: "", fileName: "2_b.png" },
          { media: "m3", description: "", fileName: "3_g.png" },
        ],
        current: 0,
        captionPerImage: true,
        transition: { type: "dissolve" as const, durationMs: 500 },
      },
    };
    const rect = {
      id: "sh1",
      frame: { x: 50, y: 50, width: 100, height: 100, rotation: 0 },
      opacity: 1,
      locked: false,
      flipHorizontal: false,
      flipVertical: false,
      lockAspect: false,
      content: { type: "shape" as const, geometry: { type: "rectangle" as const }, fill: { type: "solid" as const, color: "#007aff" } },
    };
    const b1 = {
      id: "bg1",
      object: "g3",
      phase: "action" as const,
      effect: { type: "dissolve" as const },
      trigger: { type: "onClick" as const },
      durationMs: 500,
      delivery: "allAtOnce" as const,
    };
    const b2 = {
      id: "bg2",
      object: "g3",
      phase: "action" as const,
      effect: { type: "dissolve" as const },
      trigger: { type: "onClick" as const },
      durationMs: 500,
      delivery: "allAtOnce" as const,
    };
    const bSh = {
      id: "bsh",
      object: "sh1",
      phase: "in" as const,
      effect: { type: "appear" as const },
      trigger: { type: "onClick" as const },
      durationMs: 0,
      delivery: "allAtOnce" as const,
    };
    const slide = { id: "sg3", objects: [gal, rect], builds: [b1, b2, bSh] } as never;
    useBuildOrderWindow.setState({ open: true, pickedBuildId: null });
    const host = document.createElement("div");
    document.body.appendChild(host);
    root = createRoot(host);
    useDocument.setState({
      doc: "doc1",
      currentSlide: "sg3",
      presentation: { slides: [slide], theme: { imageStyles: [] } },
    } as never);
    useEditor.setState({ selectedObjects: ["g3"], selectedSlides: ["sg3"] } as never);
    await act(async () =>
      root!.render(createElement("div", null, createElement(ActionBody, { slide, object: gal as never }), createElement(BuildOrderWindow))),
    );

    // 1. Выделена галерея на 1-м кадре -> подсвечена только строка 1, «Порядок» = 1 и активен.
    const rows = () => [...document.querySelectorAll<HTMLLIElement>(".build-order__row")];
    const on = () => rows().map((r) => r.classList.contains("build-order__row--on"));
    expect(rows().map((r) => r.textContent)).toEqual([
      expect.stringContaining("1_r.png"),
      expect.stringContaining("2_b.png"),
      expect.stringContaining("Квадрат"),
    ]);
    expect(on()).toEqual([true, false, false]);
    const order = () => document.querySelector<HTMLSelectElement>('select[aria-label="Порядок действия"]');
    expect(order()!.disabled).toBe(false);
    expect(order()!.value).toBe("1");

    // 2. Щелчок по строке 2 показывает на холсте 2-й кадр галереи (одна правка объекта).
    await act(async () => rows()[1].click());
    expect(executed).toEqual([{ type: "updateObjects", opts: { ids: ["g3"], label: "Показать изображение" } }]);
    executed.length = 0;
    const gal2 = { ...gal, content: { ...gal.content, current: 1 } };
    const slide2 = { id: "sg3", objects: [gal2, rect], builds: [b1, b2, bSh] } as never;
    await act(async () => {
      useDocument.setState({ presentation: { slides: [slide2], theme: { imageStyles: [] } } } as never);
      root!.render(createElement("div", null, createElement(ActionBody, { slide: slide2, object: gal2 as never }), createElement(BuildOrderWindow)));
    });
    expect(on()).toEqual([false, true, false]);
    const orderSelect = order()!;
    expect(orderSelect.disabled).toBe(false);
    expect(orderSelect.value).toBe("2");

    // 3. Смена «Начало» в окне «Порядок» правит ТОЛЬКО строку 2 (bg2), строка 1 остаётся onClick.
    const startSelect = document.querySelector<HTMLSelectElement>('select[aria-label="Начало сборки"]')!;
    await act(async () => {
      startSelect.value = "afterPrevious";
      startSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(executed[0]).toEqual({
      type: "setBuilds",
      slide: "sg3",
      builds: [b1, { ...b2, trigger: { type: "afterPrevious", delayMs: 0 } }, bSh],
    });

    // 4. Смена «Порядок» с 2 на 3 переставляет только строку 2 (bg2) после фигуры.
    executed.length = 0;
    await act(async () => {
      orderSelect.value = "3";
      orderSelect.dispatchEvent(new Event("change", { bubbles: true }));
    });
    expect(executed[0]).toEqual({
      type: "setBuilds",
      slide: "sg3",
      builds: [b1, bSh, b2],
    });
    // 5. Последний кадр: ни одна строка галереи не подсвечена, «Начало» пустое и неактивное, «Порядка» нет.
    const gal3 = { ...gal, content: { ...gal.content, current: 2 } };
    const slide3 = { id: "sg3", objects: [gal3, rect], builds: [b1, b2, bSh] } as never;
    await act(async () => {
      useBuildOrderWindow.setState({ pickedBuildId: null });
      useDocument.setState({ presentation: { slides: [slide3], theme: { imageStyles: [] } } } as never);
      root!.render(createElement("div", null, createElement(ActionBody, { slide: slide3, object: gal3 as never }), createElement(BuildOrderWindow)));
    });
    expect(on()).toEqual([false, false, false]);
    expect(document.querySelector<HTMLSelectElement>('select[aria-label="Начало сборки"]')!.disabled).toBe(true);
    expect(order()).toBeNull();
    await act(async () => {
      useBuildOrderWindow.setState({ open: false, pickedBuildId: null });
    });
  });
});
