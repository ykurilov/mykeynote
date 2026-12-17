// Щипок двумя пальцами на трекпаде меняет масштаб холста, как в Keynote: из «По размеру окна» — плавно, от показанного масштаба.
// WKWebView шлёт щипок событиями gesture*, Chromium — колёсиком с ⌃.
import { afterEach, expect, test, vi } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";

vi.mock("../../core/api", () => ({
  core: new Proxy({}, { get: (_, key) => (typeof key === "symbol" || key === "then" ? undefined : async () => "<svg xmlns='http://www.w3.org/2000/svg'/>") }),
}));

import { SlideCanvas } from "./SlideCanvas";
import type { Command } from "../../bindings/Command";
import type { Presentation } from "../../bindings/Presentation";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";

let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  useDocument.setState({ documentPresentation: undefined } as never);
});

const SETTLE = { timeout: 10_000, interval: 20 };
const zoomIs = (z: number) => vi.waitUntil(() => Math.abs((useEditor.getState().viewZoom ?? 0) - z) < 1e-3, SETTLE);

function gesture(type: string, scale: number) {
  const e = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(e, "scale", { value: scale });
  return e;
}

test("щипок на холсте меняет масштаб, как пункт «Масштаб»: из «По размеру окна» 50% в 75%, пальцы вместе — мельче", async () => {
  const presentation = { slideSize: { width: 1920, height: 1080 }, theme: rendered.theme as unknown as Theme, slides: [{ id: "s1", layout: "", objects: [], notes: "", builds: [], skipped: false, indent: 0, collapsed: false }] } as unknown as Presentation;
  // Вид окна пишется в документ командой setView — здесь сразу.
  const execute = vi.fn(async (cmd: Command) => {
    if (cmd.type === "setView") useDocument.setState((s) => ({ documentPresentation: { ...s.documentPresentation!, view: cmd.view } }) as never);
    return null;
  });
  useDocument.setState({ doc: "d1", presentation, documentPresentation: { view: { slideNavigator: true } }, currentSlide: "s1", svgs: { s1: "<svg xmlns='http://www.w3.org/2000/svg'/>" }, execute } as never);
  useEditor.setState({ selectedObjects: [], editing: null } as never);
  host = document.createElement("div");
  host.style.cssText = "position: absolute; left: 0; top: 0; width: 960px; height: 540px; display: flex;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<SlideCanvas />));
  await zoomIs(0.5);

  const canvas = host.querySelector<HTMLElement>(".canvas")!;
  canvas.dispatchEvent(gesture("gesturestart", 1));
  canvas.dispatchEvent(gesture("gesturechange", 1.2));
  const change = gesture("gesturechange", 1.5);
  canvas.dispatchEvent(change);
  canvas.dispatchEvent(gesture("gestureend", 1.5));
  // Масштаб страницы WebKit щипком не трогает — щипок наш.
  expect(change.defaultPrevented).toBe(true);
  await zoomIs(0.75);
  expect(useDocument.getState().documentPresentation?.view?.zoom).toBeCloseTo(0.75, 6);

  const wheel = new WheelEvent("wheel", { deltaY: 20, ctrlKey: true, bubbles: true, cancelable: true });
  canvas.dispatchEvent(wheel);
  expect(wheel.defaultPrevented).toBe(true);
  await vi.waitUntil(() => (useEditor.getState().viewZoom ?? 1) < 0.74, SETTLE);
});
