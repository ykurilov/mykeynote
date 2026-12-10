// Геометрия шести образцов «Стили фильма» в реальном браузере (замер Keynote 14):
// пропорции 16:9 (57×32,1), отражение без зазора под № 2, тень без белой кромки у № 3,
// у № 4–5 набор «Простой белой» Keynote 14.5: чёрная и белая линии 2 пт (по 1,5 px), белая рамка 5 пт с выгнутой тенью у № 6.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { act } from "react";

import "../../../styles.css";
import "../../editor.css";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { testTheme } from "../../logic/testTheme";
import { StyleGrid } from "./StyleGrid";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
let host: HTMLElement | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  host?.remove();
  host = null;
});

test("шесть плиток «Стили фильма»: геометрия 16:9, отражение без зазора, рамки и выгнутая тень", () => {
  const video: SlideObject = {
    id: "v1",
    frame: { x: 0, y: 0, width: 1920, height: 1080, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: true,
    content: {
      type: "video",
      media: "vid1",
      volume: 1,
      startOnClick: true,
      playAcrossSlides: false,
      repeat: "none",
      trimStartMs: 0,
      description: "",
    },
  } as unknown as SlideObject;

  useDocument.setState({
    doc: "doc1",
    presentation: { slides: [], theme: { ...testTheme, imageStyles: [] } },
  } as never);

  const applied: SlideObject[] = [];
  host = document.createElement("div");
  host.className = "inspector";
  host.style.cssText = "width: 270px; padding: 12px 16px; background: #f1f0f0;";
  document.body.append(host);
  root = createRoot(host);
  act(() =>
    root!.render(
      <StyleGrid
        objects={[video]}
        apply={(fn) => {
          applied.push(fn(video));
        }}
      />,
    ),
  );

  const thumb = (n: number) => host!.querySelector(`[aria-label="Стиль ${n}"] .style-grid__thumb`) as HTMLElement;

  // 1. Обычный стиль: 57×32,1 (16:9), без рамки
  const r1 = thumb(1).getBoundingClientRect();
  expect(r1.width).toBeCloseTo(57, 0);
  expect(r1.height).toBeCloseTo(32.1, 0);
  expect(getComputedStyle(thumb(1)).borderTopWidth).toBe("0px");

  // 2. Отражение: ровно вплотную к нижнему краю плитки (зазор 0 px)
  const r2 = thumb(2).getBoundingClientRect();
  const refl = thumb(2).querySelector(".style-grid__reflect-clip") as HTMLElement;
  expect(refl).not.toBeNull();
  const rr = refl.getBoundingClientRect();
  expect(Math.abs(rr.top - r2.bottom)).toBeLessThan(0.6);
  expect(rr.height).toBeCloseTo(10, 0);
  expect(Math.abs(rr.width - r2.width)).toBeLessThan(0.6);

  // 3. Падающая тень: без белой/прозрачной рамки, с тенью вверх
  expect(getComputedStyle(thumb(3)).borderTopWidth).toBe("0px");
  expect(getComputedStyle(thumb(3)).boxShadow).not.toBe("none");

  // 4 и 5. Набор «Простой белой» Keynote 14.5: чёрная линия 2 пт и белая 2 пт с тенью — обе по 1,5 px.
  expect(thumb(4).style.borderWidth).toBe("1.5px");
  expect(parseFloat(getComputedStyle(thumb(4)).borderTopWidth)).toBeGreaterThan(0);
  expect(thumb(5).style.borderWidth).toBe("1.5px");
  expect(parseFloat(getComputedStyle(thumb(5)).borderTopWidth)).toBeGreaterThan(0);

  // 6. «Современная рамка»: белая рамка ~5 px снаружи (итого ~66×41,5) и выгнутая тень ровно под рамкой
  const r6 = thumb(6).getBoundingClientRect();
  expect(r6.width).toBeCloseTo(66, 0);
  expect(r6.height).toBeCloseTo(41.5, 0);
  const curved = thumb(6).querySelector(".style-grid__curved-shadow") as HTMLElement;
  expect(curved).not.toBeNull();
  const rc = curved.getBoundingClientRect();
  expect(Math.abs(rc.top - r6.bottom)).toBeLessThan(0.6);

  // Клик по № 2 и № 6 применяет отражение и белую рамку + тень на фильм
  act(() => (host!.querySelector('[aria-label="Стиль 2"]') as HTMLButtonElement).click());
  act(() => (host!.querySelector('[aria-label="Стиль 6"]') as HTMLButtonElement).click());
  expect(applied).toHaveLength(2);
  expect(applied[0].reflection?.opacity).toBe(0.5);
  expect(applied[1].content.type === "video" && applied[1].content.stroke?.color).toBe("#ffffff");
  expect(applied[1].shadow).toBeDefined();
});
