// @vitest-environment happy-dom
// «Стили линии», как у Keynote: цветная линия заметной толщины, цвет — в пространстве документа (Display P3).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, expect, it, vi } from "vitest";

import type { Command } from "../../../bindings/Command";
import type { ObjectStyle } from "../../../bindings/ObjectStyle";
import type { SlideObject } from "../../../bindings/SlideObject";

const executed: Command[] = [];
vi.mock("../../actions", () => ({ updateObjects: vi.fn(async () => {}), execute: vi.fn(async (c: Command) => void executed.push(c)) }));
const menus: { label: string; onSelect?: () => void }[][] = [];
vi.mock("../Popover", () => ({ popupMenu: vi.fn(async (items: { label: string; onSelect?: () => void }[]) => void menus.push(items)) }));
// happy-dom выбрасывает из style `color(display-p3 …)`, поэтому перевод цвета подменён меткой.
const converted: string[] = [];
vi.mock("../../logic/docColor", async (orig) => ({
  ...(await orig<typeof import("../../logic/docColor")>()),
  docColorCss: (color: string) => (converted.push(color), "rgb(1, 2, 3)"),
}));

// Защитная ветка: живьём сетка показывается только для выделенного объекта своего вида,
// и источник стиля не бывает null. Подменой проверяем, что пункт «Вновь определить» тогда серый.
const flags = vi.hoisted(() => ({ noSource: false }));
vi.mock("../../logic/styles", async (orig) => {
  const m = await orig<typeof import("../../logic/styles")>();
  return { ...m, gridStyleOf: (...a: Parameters<typeof m.gridStyleOf>) => (flags.noSource ? null : m.gridStyleOf(...a)) };
});

import { useDocument } from "../../../core/store";
import { lineStyles } from "../../logic/styles";
import { testTheme } from "../../logic/testTheme";
import { StyleGrid } from "./StyleGrid";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const line = {
  id: "l",
  frame: { x: 0, y: 0, width: 100, height: 0, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  content: { type: "shape", geometry: { type: "line" }, fill: { type: "none" }, stroke: { color: "#000000", width: 1, dash: "solid" } },
} as unknown as SlideObject;

let root: Root | null = null;
afterEach(() => {
  executed.length = 0;
  menus.length = 0;
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

// Снимок экрана k45 в полных пикселях: Keynote рисует линию плитки числами цвета как sRGB, не как Display P3
// холста, и толщиной ровно 2 пт (4 пикселя Retina).
it("плитки «Стилей линии» — цвета стилей как sRGB, без перевода в P3, и линия 2 пт, как у Keynote (k45)", async () => {
  useDocument.setState({ doc: null, presentation: { slides: [], theme: testTheme } } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  converted.length = 0;
  await act(async () => root!.render(createElement(StyleGrid, { objects: [line] })));
  const tiles = [...document.querySelectorAll<HTMLElement>(".style-grid__line")];
  const expected = lineStyles(testTheme).slice(0, 6);
  expect(tiles).toHaveLength(expected.length);
  const probe = document.createElement("span");
  tiles.forEach((tile, i) => {
    probe.style.borderTopColor = expected[i].stroke!.color;
    expect(tile.style.borderTopColor).toBe(probe.style.borderTopColor);
    expect(tile.style.borderTopWidth).toBe("2px");
  });
});

// Замер Keynote 30.11: на второй странице «Стилей линии» — свои стили документа и «+»
// («Новый набор параметров стиля»); стиль линии — обводка (цвет, толщина, штрих), тень и концы.
const own: ObjectStyle = { fill: { type: "none" }, stroke: { color: "#c80000", width: 3, dash: "dash" }, lineEnds: ["none", "arrow"] };
const styled = { ...line, shadow: { color: "#00000080", offsetX: 0, offsetY: 1, blur: 3 }, content: { ...line.content, stroke: { color: "#00ff00", width: 4, dash: "dot" } } } as unknown as SlideObject;
const q = (label: string) => document.querySelector(`[aria-label="${label}"]`) as HTMLElement | null;

// Шесть акцентов, как у тем Keynote: первая страница — шесть стилей темы.
const sixAccents = { ...testTheme, palette: { ...testTheme.palette, accents: ["#111111", "#222222", "#333333", "#444444", "#555555", "#666666", "#777777"] } };

async function mountLine(lineStylesOfDoc: ObjectStyle[], object = styled) {
  useDocument.setState({ doc: null, presentation: { slides: [], theme: { ...sixAccents, lineStyles: lineStylesOfDoc } } } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(StyleGrid, { objects: [object] })));
}

it("свои стили линии идут после стилей цветами акцента", () => {
  const n = lineStyles(testTheme).length;
  expect(lineStyles({ ...testTheme, lineStyles: [own] })).toHaveLength(n + 1);
  expect(lineStyles({ ...testTheme, lineStyles: [own] })[n]).toEqual(own);
});

it("«+» на второй странице сохраняет обводку, тень и концы линии в документ", async () => {
  await mountLine([own]);
  expect(q("Новый набор параметров стиля")).toBeNull();
  act(() => q("Следующие стили")!.click());
  const n = 6;
  expect(q(`Стиль ${n + 1}`)).not.toBeNull();
  await act(async () => q("Новый набор параметров стиля")!.click());
  expect(executed).toEqual([{ type: "setObjectStyles", grid: "line", own: true, styles: [own, { fill: { type: "none" }, stroke: { color: "#00ff00", width: 4, dash: "dot" }, shadow: styled.shadow, lineEnds: ["none", "none"] }] }]);
});

it("стиль темы, как у Keynote, удаляется из того же меню — документ хранит остальные", async () => {
  await mountLine([own]);
  await act(async () => q("Стиль 1")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
  expect(menus[0].map((m) => m.label)).toEqual(["Применить стиль к линии", "Вновь определить стиль из выбранного", "Удалить стиль"]);
  await act(async () => menus[0][2].onSelect?.());
  expect(executed).toEqual([{ type: "setObjectStyles", grid: "line", own: false, styles: lineStyles(sixAccents).slice(1, 6) }]);
});

it("плитки темы берут переопределённые стили документа", async () => {
  useDocument.setState({ doc: null, presentation: { slides: [], theme: { ...sixAccents, keynoteLineStyles: [own] } } } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(StyleGrid, { objects: [styled] })));
  expect(document.querySelectorAll(".style-grid__line")).toHaveLength(1);
});

it("свой стиль линии удаляется из контекстного меню", async () => {
  await mountLine([own]);
  act(() => q("Следующие стили")!.click());
  const n = 6;
  await act(async () => q(`Стиль ${n + 1}`)!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
  // Замер Keynote 30.11: меню своего стиля линии — три пункта.
  expect(menus[0].map((m) => m.label)).toEqual(["Применить стиль к линии", "Вновь определить стиль из выбранного", "Удалить стиль"]);
  await act(async () => menus[0][2].onSelect?.());
  expect(executed).toEqual([{ type: "setObjectStyles", grid: "line", own: true, styles: [] }]);
});

it("«Вновь определить стиль из выбранного» заменяет свой стиль линии стилем выделенной", async () => {
  await mountLine([own, own]);
  act(() => q("Следующие стили")!.click());
  await act(async () => q("Стиль 8")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
  await act(async () => menus[0][1].onSelect?.());
  expect(executed).toEqual([{ type: "setObjectStyles", grid: "line", own: true, styles: [own, { fill: { type: "none" }, stroke: { color: "#00ff00", width: 4, dash: "dot" }, shadow: styled.shadow, lineEnds: ["none", "none"] }] }]);
  const { updateObjects } = await import("../../actions");
  vi.mocked(updateObjects).mockClear();
  await act(async () => menus[0][0].onSelect?.());
  expect(updateObjects).toHaveBeenCalledTimes(1);
});

it("плитка своего стиля рисует его штрих и концы, как у Keynote", async () => {
  await mountLine([own]);
  act(() => q("Следующие стили")!.click());
  const tile = q("Стиль 7")!.querySelector<HTMLElement>(".style-grid__line")!;
  expect(tile.getAttribute("style") ?? "").toMatch(/border-top-style:\s*dashed/);
  expect(tile.querySelector(".style-grid__head--end")).not.toBeNull();
  expect(tile.querySelector(".style-grid__head--start")).toBeNull();
});

it("наконечник на плитке мелкий, как у Keynote (около 11 px при штрихе 3 px), а тень стиля видна под линией", async () => {
  await mountLine([{ ...own, shadow: { color: "#00000080", offsetX: 0, offsetY: 3, blur: 1 } }]);
  act(() => q("Следующие стили")!.click());
  const tile = q("Стиль 7")!.querySelector<HTMLElement>(".style-grid__line")!;
  const head = tile.querySelector<SVGSVGElement>(".style-grid__head--end")!;
  expect(Number(head.getAttribute("height"))).toBeLessThanOrEqual(7.5);
  expect(tile.style.filter).toMatch(/drop-shadow/);
});

it("защитная ветка: «Вновь определить стиль из выбранного» серый, если источника стиля нет", async () => {
  await mountLine([own]);
  await act(async () => q("Стиль 1")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
  expect((menus[0][1] as { disabled?: boolean }).disabled).toBe(false);
  act(() => root?.unmount());
  menus.length = 0;
  flags.noSource = true;
  try {
    await mountLine([own]);
    await act(async () => q("Стиль 1")!.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true })));
    expect(menus[0][1].label).toBe("Вновь определить стиль из выбранного");
    expect((menus[0][1] as { disabled?: boolean }).disabled).toBe(true);
  } finally {
    flags.noSource = false;
  }
});

// Замер Keynote 1.12 (белая тема): мел в плитке — шероховатая полоса около 4 пт,
// круглые точки — кружки около 3 пт через 9 пт; простые линии — тонкой чертой.
it("мел и круглые точки в плитке рисуются, как у Keynote, а не тонкой чертой", async () => {
  const chalk: ObjectStyle = { fill: { type: "none" }, stroke: { color: "#ec1500", width: 6, dash: "chalk" } };
  const dots: ObjectStyle = { fill: { type: "none" }, stroke: { color: "#000000", width: 3, dash: "roundDot" } };
  useDocument.setState({ doc: null, presentation: { slides: [], theme: { ...sixAccents, keynoteLineStyles: [chalk, dots] } } } as never);
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(StyleGrid, { objects: [styled] })));
  const [chalkTile, dotsTile] = [...document.querySelectorAll<HTMLElement>(".style-grid__line")];
  expect(chalkTile.getAttribute("style")).toMatch(/border-top-width:\s*0/);
  const grain = chalkTile.querySelector("svg.style-grid__brush");
  expect(grain?.getAttribute("height")).toBe("4.6"); // мел в плитке плотный, около 3 пт краски, как у Keynote (замер k28)
  expect(grain?.querySelector("path")?.getAttribute("fill-rule")).toBe("evenodd");
  const dotted = dotsTile.querySelector("svg.style-grid__brush path");
  expect(dotsTile.getAttribute("style")).toMatch(/border-top-width:\s*0/);
  expect(dotted?.getAttribute("stroke-dasharray")).toBe("0 9");
  expect(dotted?.getAttribute("stroke-linecap")).toBe("round");
  expect(dotted?.getAttribute("stroke-width")).toBe("3");
  expect(dotsTile.querySelector("svg.style-grid__brush")?.getAttribute("width")).toBe("39"); // пять точек, не за край линии
});
