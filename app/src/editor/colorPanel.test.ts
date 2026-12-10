import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve()) }));
vi.mock("./actions", () => ({ seal: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";

import { attachColorPanel, colorPanelClosed, toggleColorPanel } from "./colorPanel";

describe("кружок колодца отмечен, пока панель «Цвета» служит ему, как у Keynote", () => {
  it("другой колодец открыл панель — прежний больше не отмечен", () => {
    const endA = vi.fn();
    const endB = vi.fn();
    attachColorPanel("#ffffff", () => {}, undefined, undefined, endA);
    expect(endA).not.toHaveBeenCalled();
    attachColorPanel("#000000", () => {}, undefined, undefined, endB);
    expect(endA).toHaveBeenCalledOnce();
    expect(endB).not.toHaveBeenCalled();
    colorPanelClosed();
  });

  it("панель закрыли — колодец больше не отмечен", () => {
    const end = vi.fn();
    attachColorPanel("#ffffff", () => {}, undefined, undefined, end);
    colorPanelClosed();
    expect(end).toHaveBeenCalledOnce();
    colorPanelClosed();
    expect(end).toHaveBeenCalledOnce();
  });

  it("тот же колодец открыл панель снова — остаётся отмеченным", () => {
    const end = vi.fn();
    attachColorPanel("#ffffff", () => {}, undefined, undefined, end);
    attachColorPanel("#eeeeee", () => {}, undefined, undefined, end);
    expect(end).not.toHaveBeenCalled();
    colorPanelClosed();
  });
});

describe("⇧⌘C — выключатель панели «Цвета», как у Keynote", () => {
  it("открытую панель прячет, не трогая колодец; спрятанную показывает тому же колодцу", async () => {
    const end = vi.fn();
    const open = vi.fn();
    attachColorPanel("#ffffff", () => {}, undefined, undefined, end);
    vi.mocked(invoke).mockResolvedValueOnce(true);
    await toggleColorPanel(open);
    expect(invoke).toHaveBeenLastCalledWith("window_color_panel_toggle", { reopen: true });
    expect(open).not.toHaveBeenCalled();
    expect(end).not.toHaveBeenCalled();
    colorPanelClosed();
  });

  it("панели нет — открывает её для выделенного", async () => {
    const open = vi.fn();
    vi.mocked(invoke).mockResolvedValueOnce(false);
    await toggleColorPanel(open);
    expect(invoke).toHaveBeenLastCalledWith("window_color_panel_toggle", { reopen: false });
    expect(open).toHaveBeenCalledOnce();
  });
});
