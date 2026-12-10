// @vitest-environment happy-dom
// Окна редактора, которые висят в дереве всегда, рисуются и без загруженного документа.
// Селектор с новым `[]` на каждый вызов зацикливал React, и всё окно оставалось пустым.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

import { useDocument } from "../../core/store";
import { askGoToSlide, GoToSlideHost } from "./GoToSlide";
import { MediaTranscodeModalHost } from "./MediaTranscodeModal";
import { WebVideoModalHost } from "./WebVideoModal";
import { openAppSettings, closeAppSettings } from "../../prefs/appSettings";
import { SettingsModalHost } from "../../prefs/SettingsModal";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  vi.restoreAllMocks();
});

function renderWithoutDocument(node: React.ReactElement): string[] {
  useDocument.setState({ doc: null, presentation: null });
  const errors: string[] = [];
  vi.spyOn(console, "error").mockImplementation((...args: unknown[]) => errors.push(args.map(String).join(" ")));
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  act(() => root!.render(node));
  return errors;
}

describe("окна редактора без загруженного документа", () => {
  it("WebVideoModalHost рисуется без ошибки", () => {
    expect(renderWithoutDocument(createElement(WebVideoModalHost))).toEqual([]);
  });

  it("MediaTranscodeModalHost рисуется без ошибки", () => {
    expect(renderWithoutDocument(createElement(MediaTranscodeModalHost))).toEqual([]);
  });

  it("окно «Перейти к слайду» открывается без ошибки", () => {
    const errors = renderWithoutDocument(createElement(GoToSlideHost));
    act(() => askGoToSlide());
    expect(errors).toEqual([]);
  });

  it("SettingsModalHost рисуется и открывается без загруженного документа", () => {
    const errors = renderWithoutDocument(createElement(SettingsModalHost));
    act(() => openAppSettings());
    act(() => closeAppSettings());
    expect(errors).toEqual([]);
  });
});
