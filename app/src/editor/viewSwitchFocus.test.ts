// Как у Keynote: смена режима через «Вид» («Навигатор», «Структура») отдаёт фокус ленте — плашка
// выбранного слайда синяя; выбор уже включённого режима фокус не трогает.
import { beforeEach, describe, expect, it } from "vitest";
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { showNavigator } from "./lightTableView";
import { showOutline } from "./outlineView";

function viewIs(view: Record<string, unknown>) {
  // Документ обновляется позже ответа команды — к её концу вид ещё прежний.
  const execute = async () => null;
  useDocument.setState({ execute, documentPresentation: { view: { navigatorHidden: false, ...view } } } as never);
}

beforeEach(() => useEditor.setState({ focus: "canvas" } as never));

describe("смена режима через «Вид» отдаёт фокус ленте", () => {
  it("«Навигатор» из «Только слайд»", async () => {
    viewIs({ navigatorHidden: true });
    await showNavigator();
    expect(useEditor.getState().focus).toBe("navigator");
  });
  it("«Структура» из «Навигатора»", async () => {
    viewIs({});
    await showOutline();
    expect(useEditor.getState().focus).toBe("navigator");
  });
  it("уже включённый «Навигатор» фокус не трогает", async () => {
    viewIs({});
    await showNavigator();
    expect(useEditor.getState().focus).toBe("canvas");
  });
});
