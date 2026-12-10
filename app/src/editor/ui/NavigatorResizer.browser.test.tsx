// Край ленты тянется мышью: ширина меняется в пределах, при отпускании
// пишется в документ, а утянутая далеко влево лента прячется.
import { afterEach, expect, test } from "vitest";
import { createRoot, type Root } from "react-dom/client";
import { flushSync } from "react-dom";

import "../editor.css";
import type { Command } from "../../bindings/Command";
import type { Presentation } from "../../bindings/Presentation";
import type { ViewSettings } from "../../bindings/ViewSettings";
import { useDocument } from "../../core/store";
import { useEditor } from "../editorState";
import { NAVIGATOR_WIDTH } from "../logic/navigatorWidth";
import { useNavigatorView } from "../navigatorView";
import { NavigatorResizer } from "./NavigatorResizer";

let root: Root | null = null;
let host: HTMLElement | null = null;
const original = useDocument.getState();
afterEach(() => {
  root?.unmount();
  host?.remove();
  useDocument.setState(original, true);
  useEditor.setState({ navigatorDrag: null });
});

/** Документ с видом `view`; команды вида меняют его, как ядро. */
function openDocument(view: ViewSettings): Command[] {
  const sent: Command[] = [];
  useDocument.setState({
    documentPresentation: { view } as Presentation,
    async execute(command: Command) {
      sent.push(command);
      if (command.type === "setView") useDocument.setState({ documentPresentation: { view: command.view } as Presentation });
      return null;
    },
  });
  return sent;
}

let shown: { width: number; hidden: boolean } = { width: 0, hidden: false };
/** Как окно редактора: спрятанная лента уходит вместе со своим краем. */
function Navigator() {
  shown = useNavigatorView();
  return shown.hidden ? null : <NavigatorResizer />;
}

function mount(): HTMLElement {
  host = document.createElement("div");
  host.className = "editor";
  host.style.cssText = "position: absolute; inset: 0; --nav-w: 140px;";
  document.body.append(host);
  root = createRoot(host);
  flushSync(() => root!.render(<Navigator />));
  return host.querySelector<HTMLElement>(".navigator__resize")!;
}

const pointer = (el: HTMLElement, type: string, x: number) =>
  flushSync(() => el.dispatchEvent(new PointerEvent(type, { bubbles: true, button: 0, buttons: type === "pointerup" ? 0 : 1, clientX: x, clientY: 300, pointerId: 1, isPrimary: true })));

const settled = () => new Promise((r) => setTimeout(r, 0));

test("тянешь край — ширина меняется в пределах и пишется в документ", async () => {
  const sent = openDocument({ navigatorHidden: false });
  const edge = mount();
  expect(getComputedStyle(edge).cursor).toBe("col-resize");
  expect(shown).toEqual({ width: 140, hidden: false });
  pointer(edge, "pointerdown", 139);
  pointer(edge, "pointermove", 199);
  expect(shown.width).toBe(200);
  pointer(edge, "pointermove", 900);
  expect(shown.width).toBe(NAVIGATOR_WIDTH.max);
  pointer(edge, "pointermove", 100);
  expect(shown).toEqual({ width: NAVIGATOR_WIDTH.min, hidden: false });
  expect(sent).toEqual([]);
  pointer(edge, "pointermove", 249);
  pointer(edge, "pointerup", 249);
  await settled();
  expect(sent).toEqual([{ type: "setView", view: { navigatorWidth: 250, navigatorHidden: false } }]);
  flushSync(() => {});
  expect(shown).toEqual({ width: 250, hidden: false });
});

test("утянул далеко влево — лента прячется вместе с краем, отпускание всё равно пишет вид", async () => {
  const sent = openDocument({ navigatorWidth: 250, navigatorHidden: false });
  const edge = mount();
  pointer(edge, "pointerdown", 249);
  pointer(edge, "pointermove", 20);
  expect(shown).toEqual({ width: 250, hidden: true });
  expect(host!.querySelector(".navigator__resize")).toBeNull();
  pointer(document.body, "pointerup", 20);
  await settled();
  expect(sent).toEqual([{ type: "setView", view: { navigatorWidth: 250, navigatorHidden: true } }]);
  flushSync(() => {});
  expect(shown).toEqual({ width: 250, hidden: true });
});

test("спрятал и, не отпуская, вернул вправо — лента снова видна", async () => {
  const sent = openDocument({ navigatorWidth: 250, navigatorHidden: false });
  const edge = mount();
  pointer(edge, "pointerdown", 249);
  pointer(edge, "pointermove", 20);
  expect(shown.hidden).toBe(true);
  pointer(document.body, "pointermove", 229);
  expect(shown).toEqual({ width: 230, hidden: false });
  pointer(document.body, "pointerup", 229);
  await settled();
  expect(sent).toEqual([{ type: "setView", view: { navigatorWidth: 230, navigatorHidden: false } }]);
});
