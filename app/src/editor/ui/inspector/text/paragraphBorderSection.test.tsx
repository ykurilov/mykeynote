// @vitest-environment happy-dom
// «Границы абзаца» вкладки «Макет», как у Keynote: стороны, «все четыре», «Закругленные углы», «Фон абзаца».
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import type { ParagraphBorder } from "../../../../bindings/ParagraphBorder";
import type { ParagraphStyle } from "../../../../bindings/ParagraphStyle";
import type { TextContent } from "../../../../bindings/TextContent";

const patches: ParagraphStyle[] = [];
vi.mock("../../../textFormat", () => ({ formatParagraph: (p: ParagraphStyle) => void patches.push(p) }));
vi.mock("../../../colorPanel", () => ({ attachColorPanel: () => () => {} }));

import { plainText } from "../../../logic/objects";
import { testTheme } from "../../../logic/testTheme";
import { DEFAULT_PARAGRAPH_BORDER, ParagraphBorderSection } from "./ParagraphBorderSection";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  patches.length = 0;
});

async function mount(border?: ParagraphBorder) {
  const text: TextContent = { ...plainText("textBox", "Раз\nДва"), paragraphStyle: border ? { border } : {} };
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(ParagraphBorderSection, { texts: [text], theme: testTheme })));
}
const q = <T extends HTMLElement>(label: string) => document.querySelector(`[aria-label="${label}"]`) as T | null;
const click = (el: HTMLElement | null) => act(() => el!.click());

describe("«Границы абзаца»", () => {
  it("без линии — только тип и «Фон абзаца»", async () => {
    await mount();
    expect(document.body.textContent).toContain("Границы абзаца");
    expect(q("Линия над текстом")).toBeNull();
    expect(q("Фон абзаца")).not.toBeNull();
  });

  it("стороны как у Keynote; «все четыре» включает рамку, скругление — только при ней", async () => {
    await mount(DEFAULT_PARAGRAPH_BORDER);
    for (const l of ["Линия над текстом", "Линия под текстом", "Линия слева от текста", "Линия справа от текста", "Все границы"]) expect(q(l)).not.toBeNull();
    expect(q<HTMLButtonElement>("Линия над текстом")!.getAttribute("aria-pressed")).toBe("true");
    const round = Array.from(document.querySelectorAll<HTMLInputElement>('input[type="checkbox"]')).find((i) => i.closest("label")?.textContent?.includes("Закругленные углы"));
    expect(round?.disabled).toBe(true);
    await click(q("Все границы"));
    expect(patches.at(-1)?.border).toMatchObject({ top: true, bottom: true, left: true, right: true });
  });

  it("снятие последней стороны убирает границу", async () => {
    await mount(DEFAULT_PARAGRAPH_BORDER);
    await click(q("Линия над текстом"));
    expect(patches.at(-1)).toEqual({ border: undefined });
  });
});
