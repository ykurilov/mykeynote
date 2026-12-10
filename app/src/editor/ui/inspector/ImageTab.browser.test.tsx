// Вертикальный ритм вкладки «Изображение» в настоящем браузере — по замеру Keynote 14.5 (кадр k57, точки экрана):
// разделители разделов, «Экспозиция → ползунок» и «Экспозиция → Насыщенность».
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { act } from "react";

vi.mock("../../editorApi", () => ({ editorApi: { mediaInfo: () => Promise.resolve(null) } }));
vi.mock("../../imageActions", () => ({
  adjust: vi.fn(),
  enhance: vi.fn(),
  finishImageMode: vi.fn(),
  removeBackground: vi.fn(),
  replaceImage: vi.fn(),
  resetAdjustments: vi.fn(),
  setDescription: vi.fn(),
  startImageMode: vi.fn(),
  toggleAdjustWindow: vi.fn(),
  useImageMode: (pick: (s: { mode: null; adjustOpen: boolean }) => unknown) => pick({ mode: null, adjustOpen: false }),
}));

import "../../../styles.css";
import "../../editor.css";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { ImageTab } from "./ImageTab";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
// Подставляет vitest.browser.config.ts: система, на которой запущены тесты.
declare const __HOST_IS_MACOS__: boolean;

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  act(() => root?.unmount());
  host?.remove();
});

// Пиксели Keynote меряются с системным шрифтом macOS; на Linux его нет, другой шрифт сдвигает строки, поэтому там пропуск.
test.skipIf(!__HOST_IS_MACOS__)("вкладка «Изображение»: разделители и ряды «Настроек» на местах Keynote", () => {
  const picture = {
    id: "pic",
    frame: { x: 0, y: 0, width: 400, height: 300, rotation: 0 },
    content: { type: "image", media: "m1", crop: { left: 0, top: 0, right: 1, bottom: 1 } },
  } as unknown as SlideObject;
  useDocument.setState({ doc: "d1" } as never);
  host = document.createElement("div");
  host.className = "inspector";
  host.style.cssText = "width: 270px; padding: 12px 16px;";
  document.body.append(host);
  root = createRoot(host);
  act(() => root!.render(<ImageTab objects={[picture]} />));

  const sections = [...host.querySelectorAll<HTMLElement>(".insp-section")];
  const line = (i: number) => sections[i].getBoundingClientRect().bottom;
  const top = (sel: string, i = 0) => host!.querySelectorAll<HTMLElement>(sel)[i].getBoundingClientRect().top;
  const titleTop = (i: number) => sections[i].querySelector<HTMLElement>(".insp-section__title")!.getBoundingClientRect().top;

  const near = (value: number, want: number) => expect.soft(Math.abs(value - want), `${value} вместо ${want}`).toBeLessThanOrEqual(1);
  // Разделители (k57): после «Заменить», после «Удалить фон», после «Сбросить» — 281, 369, 541.
  near(line(1) - line(0), 88);
  near(line(2) - line(1), 172);
  // От разделителя до текста заголовка: «Настройки» 16, «Описание» 19. Текст заголовка у нас на 4 ниже верха
  // его рамки (наш кадр orb: 20 и 21 при рамках 16,5).
  near(titleTop(2) - line(1), 16 - 4);
  near(titleTop(3) - line(2), 19 - 4);
  // «Экспозиция» → «Насыщенность» 37; текст поля на 16 ниже текста подписи (у нас текст поля на 1 ниже, чем у подписи
  // от верха рамки: кадр orb 19 при рамках 18).
  near(top(".image-adjust__label", 1) - top(".image-adjust__label", 0), 37);
  near(top(".image-adjust-line") - top(".image-adjust__label"), 16 - 1);
});
