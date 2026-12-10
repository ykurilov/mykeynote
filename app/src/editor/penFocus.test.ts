// @vitest-environment happy-dom
// Перо, как в Keynote: Return и Esc завершают рисование, даже если до него
// курсор стоял в поле ввода (заметки докладчика, поле инспектора).
// Щелчки пера фокус не забирают, поэтому поле надо отпустить при входе в режим.
import { describe, expect, it, vi } from "vitest";

vi.mock("./actions", () => ({ insertObjects: vi.fn(), seal: vi.fn(), selectedObjects: () => [], updateObjects: vi.fn() }));

import { startPenDrawing, usePenMode } from "./penActions";

describe("перо и фокус ввода", () => {
  it("«Рисовать пером» отпускает поле ввода, чтобы Return и Esc дошли до пера", () => {
    const notes = document.createElement("textarea");
    document.body.appendChild(notes);
    notes.focus();
    expect(document.activeElement).toBe(notes);
    startPenDrawing();
    expect(usePenMode.getState().mode?.kind).toBe("draw");
    expect(document.activeElement).not.toBe(notes);
  });
});
