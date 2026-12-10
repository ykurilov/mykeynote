// Esc заканчивает правку с пометкой escape — по ней SlideCanvas снимает выделение, как у Keynote
// (knQ31-emptyesc, knQ31-textesc); уход фокуса — обычный выход, выделение остаётся.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../../styles.css";
import "../editor.css";
import type { Theme } from "../../bindings/Theme";
import rendered from "../logic/textGeometry/render-lines.json";
import { plainText } from "../logic/objects";
import { TextEditor } from "./TextEditor";

const theme = rendered.theme as unknown as Theme;
let root: Root | null = null;
let host: HTMLElement | null = null;
afterEach(() => {
  root?.unmount();
  host?.remove();
  root = null;
});

function mount(exits: boolean[]) {
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  flushSync(() =>
    root!.render(
      <TextEditor
        frame={{ x: 0, y: 0, width: 400, height: 80, rotation: 0 }}
        content={plainText("textBox", "Раз")}
        theme={theme}
        scale={1}
        onChange={() => {}}
        onExit={(escape) => exits.push(escape)}
      />,
    ),
  );
  return host.querySelector<HTMLElement>("[contenteditable]")!;
}

test("Esc — выход с пометкой escape", () => {
  const exits: boolean[] = [];
  const field = mount(exits);
  field.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
  expect(exits).toEqual([true]);
});

test("уход фокуса — выход без пометки", () => {
  const exits: boolean[] = [];
  const field = mount(exits);
  field.focus();
  field.blur();
  expect(exits).toEqual([false]);
});
