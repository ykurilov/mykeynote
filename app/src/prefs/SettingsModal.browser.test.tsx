import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { page } from "vitest/browser";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { closeAppSettings, DEFAULT_APP_SETTINGS, useAppSettings } from "./appSettings";
import { SettingsModal } from "./SettingsModal";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let host: HTMLDivElement | null = null;
let root: Root | null = null;

beforeEach(() => {
  localStorage.clear();
  useAppSettings.getState().reset();
  closeAppSettings();
  host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
});

afterEach(() => {
  if (root) {
    act(() => root!.unmount());
    root = null;
  }
  host?.remove();
  host = null;
});

describe("SettingsModal (browser)", () => {
  it("рисует вкладку «Основные» системным шрифтом без засечек и переключает форматы", async () => {
    await page.viewport(900, 600);
    const onChange = vi.fn();
    const onClose = vi.fn();
    act(() => {
      root!.render(createElement(SettingsModal, { settings: DEFAULT_APP_SETTINGS, onChange, onClose }));
    });
    const win = host!.querySelector<HTMLElement>(".settings-win");
    expect(win).not.toBeNull();
    const font = getComputedStyle(win!).fontFamily.toLowerCase();
    expect(font).toContain("sans-serif");
    expect(font).not.toMatch(/\btimes\b/);

    const rect = win!.getBoundingClientRect();
    expect(rect.width).toBeGreaterThanOrEqual(520);
    expect(rect.height).toBeGreaterThanOrEqual(220);

    const checkboxes = Array.from(host!.querySelectorAll<HTMLInputElement>("input[type='checkbox']"));
    const older = checkboxes.find((c) => c.parentElement?.textContent?.includes("старых устройств"));
    expect(older).toBeDefined();
    act(() => {
      older!.click();
    });
    expect(onChange).toHaveBeenCalledWith({ optimizeForOlderDevices: true });
  });

  it("синие только подпись и значок выбранной вкладки, у невыбранной — серые, как у Keynote (кадр k87)", async () => {
    act(() => {
      root!.render(createElement(SettingsModal, { settings: DEFAULT_APP_SETTINGS, onChange: vi.fn(), onClose: vi.fn() }));
    });
    const tabs = Array.from(host!.querySelectorAll<HTMLElement>(".settings-win__tab"));
    const rulers = tabs.find((t) => t.textContent?.includes("Линейки"))!;
    act(() => rulers.click());
    const general = tabs.find((t) => t.textContent?.includes("Основные"))!;
    const label = (t: HTMLElement) => getComputedStyle(t.querySelector(".settings-win__tab-label")!).color;
    const icon = (t: HTMLElement) => getComputedStyle(t.querySelector(".settings-win__tab-icon")!).color;
    const rgb = (c: string) => c.match(/[\d.]+/g)!.map(Number);
    // Серый Keynote на светлой панели — 109,109,109 (кадр k87): чёрный с прозрачностью 0,55.
    for (const c of [label(general), icon(general)]) {
      const [r, g, b, a = 1] = rgb(c);
      expect(r).toBe(g);
      expect(g).toBe(b);
      expect(a).toBeCloseTo(0.55, 2);
    }
    const [r, g, b] = rgb(label(rulers));
    expect(b).toBeGreaterThan(r + 100);
    expect(icon(rulers)).toBe(label(rulers));
    expect(g).toBeLessThan(b);
  });
});
