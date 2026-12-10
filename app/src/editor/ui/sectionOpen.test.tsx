// @vitest-environment happy-dom
// Раздел, который Keynote держит свёрнутым, раскрывается сам, когда в нём есть что показать
// («Заливка» у ячейки с картинкой, цветом или градиентом).
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it } from "vitest";
import { Section } from "./controls";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const host = () => document.body.querySelector(".host")!;
const render = (openWhen: boolean) =>
  act(() => root!.render(createElement(Section, { title: "Заливка проба", collapsible: true, startCollapsed: true, openWhen }, createElement("p", { className: "inside" }, "x"))));

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("Section openWhen", () => {
  it("свёрнут без повода, раскрывается, когда повод появился", () => {
    const div = document.createElement("div");
    div.className = "host";
    document.body.appendChild(div);
    root = createRoot(div);
    render(false);
    expect(host().querySelector(".inside")).toBeNull();
    render(true);
    expect(host().querySelector(".inside")).not.toBeNull();
    expect(host().querySelector(".insp-disclosure")!.getAttribute("aria-expanded")).toBe("true");
  });

  it("раскрытый сам раздел остаётся открытым и у следующей ячейки без повода, как у Keynote", () => {
    const div = document.createElement("div");
    div.className = "host";
    document.body.appendChild(div);
    root = createRoot(div);
    render(true);
    act(() => root!.unmount());
    root = createRoot(div);
    render(false);
    expect(host().querySelector(".inside")).not.toBeNull();
  });
});
