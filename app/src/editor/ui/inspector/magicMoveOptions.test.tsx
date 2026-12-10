// @vitest-environment happy-dom
// «Волшебный сдвиг» в панели «Анимация»: поле «Сопоставление» и флажок не теряют друг друга.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

vi.mock("../../actions", () => ({ execute: () => Promise.resolve(), seal: () => undefined, previewBuilds: () => undefined }));

import { MagicMoveOptions } from "./AnimatePanel";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
async function mount(effect: Parameters<typeof MagicMoveOptions>[0]["effect"], onChange = vi.fn()) {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(MagicMoveOptions, { effect, onChange })));
  return onChange;
}
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
});

describe("«Волшебный сдвиг»: сопоставление", () => {
  it("без поля — «Объекты»", async () => {
    await mount({ type: "magicMove", fadeUnmatched: true });
    expect(document.querySelector<HTMLSelectElement>("select[aria-label=Сопоставление]")?.value).toBe("object");
  });

  it("«Слова» видно на кнопке, флажок сохраняет сопоставление", async () => {
    const onChange = await mount({ type: "magicMove", fadeUnmatched: true, matching: "word" });
    expect(document.querySelector<HTMLSelectElement>("select[aria-label=Сопоставление]")?.value).toBe("word");
    const box = document.querySelector<HTMLInputElement>("input[type=checkbox]")!;
    await act(async () => box.click());
    expect(onChange).toHaveBeenCalledWith({ type: "magicMove", fadeUnmatched: false, matching: "word" });
  });
});
