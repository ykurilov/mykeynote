// Вкладка «Анимация › Действие» для Галереи изображений в настоящей вёрстке браузера (замер Keynote 14.5):
// синие значки эффектов, 5 состояний (Нет, Появление, Наплыв, Выцветание и перемещение, Смещение внутрь),
// 2 направления и меню выбора «Изменить».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, test, vi } from "vitest";
import { page } from "vitest/browser";

vi.mock("../../actions", () => ({
  execute: () => Promise.resolve(),
  seal: () => undefined,
  previewBuilds: () => undefined,
  previewTransition: () => undefined,
}));

import "../../../styles.css";
import "../../editor.css";
import type { GalleryTransition } from "../../../bindings/GalleryTransition";
import { useDocument } from "../../../core/store";
import { galleryObject, slide } from "../../../show/testSlides";
import { useEditor } from "../../editorState";
import { testTheme } from "../../logic/testTheme";
import { AnimatePanel } from "./AnimatePanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
});

function mountGalleryAction(transition?: GalleryTransition) {
  const obj = galleryObject("g1", 3, transition);
  const s = slide("s1", { objects: [obj], builds: [] });
  useDocument.setState({
    doc: "doc1",
    currentSlide: "s1",
    presentation: { slides: [s], theme: { ...testTheme, imageStyles: [] } },
  } as never);
  useEditor.setState({ selectedObjects: ["g1"] });

  host = document.createElement("div");
  host.className = "inspector";
  host.style.cssText = "width: 270px; height: 480px; background: #f1f0f0; position: relative;";
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(createElement(AnimatePanel)));

  const actionTab = [...host.querySelectorAll("button")].find((b) => b.textContent === "Действие") as HTMLButtonElement;
  expect(actionTab).toBeDefined();
  act(() => actionTab.click());
  return host;
}

async function sampleIconRgb(icon: HTMLElement): Promise<[number, number, number]> {
  const base64 = await page.screenshot({ element: icon, save: false });
  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob());
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  const ctx = canvas.getContext("2d")!;
  ctx.drawImage(bitmap, 0, 0);
  const d = ctx.getImageData(Math.floor(bitmap.width / 2), Math.floor(bitmap.height / 2), 1, 1).data;
  return [d[0], d[1], d[2]];
}

test("галерея: 5 состояний вкладки «Действие», синий значок и меню эффектов", async () => {
  const states: { name: string; tr?: GalleryTransition }[] = [
    { name: "none", tr: { type: "none" } },
    { name: "appear", tr: undefined },
    { name: "dissolve", tr: { type: "dissolve", durationMs: 500 } },
    { name: "fadeAndMove", tr: { type: "fadeAndMove", durationMs: 500, direction: "left", travelDistance: 100 } },
    { name: "moveIn", tr: { type: "moveIn", durationMs: 500, direction: "left" } },
  ];

  for (const st of states) {
    const el = mountGalleryAction(st.tr);
    await page.screenshot({ element: el, path: `__screenshots__/gallery-action-${st.name}.png` });

    if (st.name === "appear") {
      // В Keynote 14.5 у галереи значок «Появление» синий, а не розовый, как у обычных действий.
      const icon = el.querySelector<HTMLElement>('.effect-block__icon[data-effect="appear"]')!;
      expect(icon).not.toBeNull();
      const [r, , b] = await sampleIconRgb(icon);
      expect(b).toBeGreaterThan(r + 60);
    }

    if (st.name === "fadeAndMove") {
      // Название «Выцветание и перемещение» не налезает на кнопки «Изменить» / «Просмотреть».
      const nameRect = el.querySelector(".effect-block__name")!.getBoundingClientRect();
      const btnRect = el.querySelector(".effect-block__buttons")!.getBoundingClientRect();
      expect(nameRect.bottom).toBeLessThanOrEqual(btnRect.top + 1);

      // В списке направлений ровно два пункта: «Слева направо» и «Справа налево».
      const dirSelect = el.querySelector<HTMLSelectElement>('select[aria-label="Направление смены"]')!;
      expect(dirSelect).not.toBeNull();
      expect([...dirSelect.options].map((o) => o.value)).toEqual(["right", "left"]);
    }

    if (st.name === "moveIn") {
      // Раскрываем меню «Изменить» и снимаем его целиком.
      const changeBtn = [...el.querySelectorAll("button")].find((b) => b.textContent === "Изменить") as HTMLButtonElement;
      await act(async () => {
        changeBtn.click();
      });
      const picker = document.querySelector(".effect-picker") as HTMLElement | null;
      expect(picker).not.toBeNull();
      const labels = [...picker!.querySelectorAll(".effect-picker__header, .effect-picker__item")].map((n) => n.textContent?.trim()).filter(Boolean);
      expect(labels).toEqual([
        "Нет",
        "Галерея изображений",
        "Выцветание и перемещение",
        "Наплыв",
        "Появление",
        "Смещение внутрь",
      ]);
      await page.screenshot({ element: picker!, path: `__screenshots__/gallery-action-menu.png` });
    }

    act(() => root?.unmount());
    root = null;
    host?.remove();
    host = null;
  }
});
