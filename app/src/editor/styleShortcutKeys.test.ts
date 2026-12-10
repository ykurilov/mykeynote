// @vitest-environment happy-dom
// F1–F8 доходят до стиля через настоящий обработчик клавиш редактора (window keydown из registerEditorMenu).
import { afterEach, describe, expect, it, vi } from "vitest";

const applied: number[] = [];
let handled = true;
vi.mock("./styleShortcutActions", () => ({
  applyStyleShortcut: (k: number) => (applied.push(k), handled),
  styleShortcutMenuFor: () => [],
  setStyleShortcut: () => {},
}));
// Окно и события Tauri: любой метод — пустая подписка.
vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve()), Channel: class {} }));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
const { tauriStub } = vi.hoisted(() => ({ tauriStub: () => new Proxy({}, { get: () => () => Promise.resolve(() => {}) }) }));
vi.mock("@tauri-apps/api/webviewWindow", () => ({ getCurrentWebviewWindow: tauriStub }));
vi.mock("@tauri-apps/api/webview", () => ({ getCurrentWebview: tauriStub }));
vi.mock("@tauri-apps/api/window", () => ({ getCurrentWindow: tauriStub }));

import { useEditor } from "./editorState";
import { registerEditorMenu } from "./index";

const press = (key: string, mods: KeyboardEventInit = {}) => {
  const e = new KeyboardEvent("keydown", { key, cancelable: true, ...mods });
  window.dispatchEvent(e);
  return e;
};

afterEach(() => {
  applied.length = 0;
  handled = true;
});

describe("F1–F8 на холсте, как у Keynote", () => {
  registerEditorMenu();

  it("клавиша стиля уходит в applyStyleShortcut; применённая не идёт дальше", () => {
    useEditor.setState({ focus: "canvas" });
    expect(press("F2").defaultPrevented).toBe(true);
    expect(applied).toEqual([2]);
  });

  it("свободная клавиша идёт дальше; с модификатором, F9 и не на холсте — не клавиша стиля", () => {
    useEditor.setState({ focus: "canvas" });
    handled = false;
    expect(press("F3").defaultPrevented).toBe(false);
    press("F2", { metaKey: true });
    press("F9");
    useEditor.setState({ focus: "navigator" });
    press("F1");
    expect(applied).toEqual([3]);
  });
});
