// Значок ссылки и окно ссылки в настоящей вёрстке браузера, как в Keynote (замер 03.12, links/out2):
// синий круг 21 pt с белым ободком, центр на 19,5 pt внутрь от правого нижнего угла; окно 376 pt шириной над значком.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it } from "vitest";
import { page } from "vitest/browser";

import "../../styles.css";
import "../editor.css";
import type { SlideObject } from "../../bindings/SlideObject";
import { LinkBadge, LinkPopover } from "./LinkPopover";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

async function pixels(element: HTMLElement, path?: string) {
  if (path) await page.screenshot({ element, path });
  const base64 = await page.screenshot({ element, save: false });
  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${base64}`)).blob());
  const canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  const g = canvas.getContext("2d")!;
  g.drawImage(bitmap, 0, 0);
  const k = bitmap.width / element.getBoundingClientRect().width;
  return (x: number, y: number) => [...g.getImageData(Math.round(x * k), Math.round(y * k), 1, 1).data.slice(0, 3)];
}

const near = (got: number[], want: number[], tol = 12) => got.every((v, i) => Math.abs(v - want[i]) <= tol);

it("значок в углу объекта и окно ссылки над ним, как в Keynote", async () => {
  const host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 410px; height: 420px; background: #fff;";
  document.body.append(host);
  // Объект 54 × 54 pt на экране, как чёрный квадрат на кадре Keynote.
  const object = { id: "o", locked: false, link: { type: "nextSlide" }, frame: { x: 0, y: 0, width: 54, height: 54, rotation: 0 }, content: { type: "shape", fill: { type: "none" } } } as unknown as SlideObject;
  root = createRoot(host);
  act(() =>
    root!.render(
      createElement(
        "div",
        { className: "stage", style: { position: "absolute", left: 160, top: 300, width: 54, height: 54, margin: 0, background: "#000" } },
        createElement("svg", { className: "stage__overlay", width: 54, height: 54, style: { position: "absolute", inset: 0, overflow: "visible" } }, createElement(LinkBadge, { object, frame: object.frame, scale: 1 })),
        createElement(LinkPopover, { object, frame: object.frame, scale: 1, stage: { left: 160, top: 300 }, slideIds: ["a", "b", "c"], current: 0 }),
      ),
    ),
  );
  await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
  const at = await pixels(host, "__screenshots__/link-popover.png");
  const box = document.querySelector(".link-popover")!.getBoundingClientRect();
  console.log("LINKPOP", box.left, box.top, box.width, box.height);
  // Центр значка: 214 − 19,5 = 194,5.
  expect(at(194.5 - 4, 334.5 + 3), "значок — синий").toSatisfy((c: number[]) => near(c, [52, 120, 247], 20));
  expect(at(194.5 + 10.2, 334.5), "ободок — светлый на чёрном").toSatisfy((c: number[]) => c[0] + c[1] + c[2] > 400);
  expect(at(194.5, 334.5 - 2), "стрелка — белая").toSatisfy((c: number[]) => near(c, [255, 255, 255], 40));
  const pop = document.querySelector(".link-popover") as HTMLElement;
  const r = pop.getBoundingClientRect();
  expect(Math.round(r.width)).toBe(376);
  expect(Math.abs(r.left + r.width / 2 - 194.5), "окно по центру над значком").toBeLessThan(1);
  expect(r.bottom, "окно выше значка").toBeLessThan(334.5 - 19);
  expect([...pop.querySelectorAll(".radio span")].map((s) => s.textContent)).toEqual(["Следующий слайд", "Предыдущий слайд", "Первый слайд", "Последний слайд", "Последний просмотренный слайд", "Слайд"]);
});

it("окно ссылки на веб, e‑mail и телефон: 286 точек, поля и кнопки по кадрам Keynote", async () => {
  const cases = [
    { link: { type: "webPage", url: "" }, height: 111, fields: [["Ссылка:", "www.apple.com/ru"]], open: "Открыть ссылку" },
    { link: { type: "email", to: "", subject: "" }, height: 141, fields: [["Кому:", "no_reply@apple.com"], ["Тема:", "необязательно"]], open: "Составить e‑mail" },
    { link: { type: "phone", number: "" }, height: 111, fields: [["Номер:", "8-123-456-78-90"]], open: "Позвонить" },
  ];
  for (const c of cases) {
    const host = document.createElement("div");
    host.style.cssText = "position: absolute; left: 0; top: 0; width: 410px; height: 420px; background: #fff;";
    document.body.append(host);
    const object = { id: "o", locked: false, link: c.link, frame: { x: 0, y: 0, width: 54, height: 54, rotation: 0 }, content: { type: "shape", fill: { type: "none" } } } as unknown as SlideObject;
    root = createRoot(host);
    act(() =>
      root!.render(
        createElement(
          "div",
          { className: "stage", style: { position: "absolute", left: 160, top: 300, width: 54, height: 54, margin: 0, background: "#000" } },
          createElement(LinkPopover, { object, frame: object.frame, scale: 1, stage: { left: 160, top: 300 }, slideIds: ["a"], current: 0 }),
        ),
      ),
    );
    await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
    await page.screenshot({ element: host, path: `__screenshots__/link-popover-${c.link.type}.png` });
    const pop = document.querySelector(".link-popover") as HTMLElement;
    const r = pop.getBoundingClientRect();
    expect(Math.round(r.width), c.link.type).toBe(286);
    expect(Math.abs(r.height - c.height), `${c.link.type}: высота ${r.height}`).toBeLessThanOrEqual(1.5);
    const fields = [...pop.querySelectorAll(".link-popover__field")];
    expect(fields.map((f) => [f.querySelector(".link-popover__label")!.textContent, (f.querySelector("input") as HTMLInputElement).placeholder])).toEqual(c.fields);
    const first = fields[0].querySelector("input")!.getBoundingClientRect();
    expect(Math.abs(first.top - r.top - 41), `${c.link.type}: первое поле`).toBeLessThanOrEqual(1.5);
    expect(Math.abs(first.left - r.left - 100), `${c.link.type}: поле от левого края`).toBeLessThanOrEqual(1);
    expect(Math.abs(r.right - first.right - 12), `${c.link.type}: поле до правого края, ${r.right - first.right}`).toBeLessThanOrEqual(1);
    expect(document.activeElement, "первое поле в фокусе, как у Keynote").toBe(fields[0].querySelector("input"));
    expect(getComputedStyle(fields[0].querySelector("input")!).boxShadow, "рамка фокуса бледно‑голубая, как у Keynote (замер 141,170,236)").toContain("rgb(141, 170, 236)");
    expect([...pop.querySelectorAll(".link-popover__buttons button")].map((b) => b.textContent)).toEqual(["Удалить", c.open]);
    expect((pop.querySelectorAll(".link-popover__buttons button")[1] as HTMLButtonElement).disabled, "как в Keynote: кнопка активна и при пустом поле").toBe(false);
    act(() => root?.unmount());
    root = null;
    host.remove();
  }
});
