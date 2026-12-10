// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";

import type { DocumentLocale } from "../bindings/DocumentLocale";
import type { LocaleSheetInfo } from "../bindings/LocaleSheetInfo";
import type { MenuEntry, MenuItem } from "../editor/ui/Popover";
import { LanguageRegionSheet } from "./LanguageRegionSheet";

const menus: MenuEntry[][] = [];
vi.mock("../editor/ui/Popover", () => ({ popupMenu: vi.fn(async (items: MenuEntry[]) => void menus.push(items)) }));

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

const languages = [
  { code: "en", name: "английский" },
  { code: "ru", name: "русский" },
  { code: "de", name: "немецкий" },
];
const world = [{ name: "Европа", regions: [{ code: "GB", name: "Великобритания" }, { code: "DE", name: "Германия" }] }];

function info(locale: DocumentLocale): Promise<LocaleSheetInfo> {
  const regions = locale.language === "en" ? [{ code: "US", name: "США" }, { code: "GB", name: "Великобритания" }] : [];
  const region = locale.language ? (locale.region ?? "US") : undefined;
  return Promise.resolve({ systemLanguage: "русский", systemRegion: "Индонезия", languages, regions, world, region, sample: [`дата ${locale.language ?? "system"}`, `числа ${region ?? ""}`] });
}

async function open(initial: DocumentLocale) {
  const apply = vi.fn();
  const onClose = vi.fn();
  const host = document.body.appendChild(document.createElement("div"));
  const root = createRoot(host);
  await act(async () => root.render(createElement(LanguageRegionSheet, { initial, actions: { info, apply }, onClose })));
  const language = host.querySelector("select")!;
  const region = host.querySelector<HTMLButtonElement>("#lr-region")!;
  const choose = async (select: HTMLSelectElement, value: string) =>
    act(async () => {
      select.value = value;
      select.dispatchEvent(new Event("change", { bubbles: true }));
    });
  const ok = async () => act(async () => host.querySelector("form")!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })));
  // Открыть меню региона и выбрать пункт по пути подписей: ["Европа", "Германия"].
  const pick = async (...path: string[]) => {
    await act(async () => region.click());
    let list = menus.at(-1)!;
    let item: MenuItem | undefined;
    for (const label of path) {
      item = list.find((m): m is MenuItem => m !== "separator" && m.label === label);
      list = item?.items ?? [];
    }
    await act(async () => item!.onSelect!());
    return menus.at(-1)!;
  };
  return { host, root, language, region, choose, pick, ok, apply, onClose };
}

describe("лист «Язык и регион презентации»", () => {
  it("«Система»: регион недоступен и показывает регион компьютера; образец — системный", async () => {
    const s = await open({});
    expect(s.language.value).toBe("system");
    expect(s.language.options[0].textContent).toBe("Система — русский");
    expect(s.region.disabled).toBe(true);
    expect(s.region.textContent).toBe("Индонезия");
    expect(s.host.querySelector(".lr-sheet__sample")?.textContent).toContain("дата system");
    act(() => s.root.unmount());
  });

  it("выбор языка включает регион с регионом по умолчанию; смена языка регион не меняет; OK записывает выбор", async () => {
    const s = await open({});
    await s.choose(s.language, "en");
    expect(s.region.disabled).toBe(false);
    expect(s.region.textContent).toBe("US");
    const menu = await s.pick("Европа", "Великобритания");
    expect(menu.map((m) => (m === "separator" ? "—" : m.label))).toEqual(["US", "—", "Великобритания", "—", "Европа"]);
    expect(s.host.querySelector(".lr-sheet__sample")?.textContent).toContain("числа GB");
    expect(s.region.textContent).toBe("Великобритания");
    await s.choose(s.language, "de");
    expect(s.region.textContent).toBe("Великобритания");
    await s.ok();
    expect(s.onClose).toHaveBeenCalled();
    expect(s.apply).toHaveBeenCalledWith({ language: "de", region: "GB" });
    act(() => s.root.unmount());
  });

  it("Esc и «Отменить» закрывают лист без записи", async () => {
    const s = await open({ language: "en", region: "US" });
    await act(async () => {
      document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    const cancel = [...s.host.querySelectorAll("button")].find((b) => b.textContent === "Отменить")!;
    await act(async () => cancel.click());
    expect(s.onClose).toHaveBeenCalledTimes(2);
    expect(s.apply).not.toHaveBeenCalled();
    act(() => s.root.unmount());
  });
});
