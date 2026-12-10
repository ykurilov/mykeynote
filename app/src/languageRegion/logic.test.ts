import { describe, expect, it } from "vitest";

import type { LocaleSheetInfo } from "../bindings/LocaleSheetInfo";
import type { MenuItem } from "../editor/ui/Popover";
import { SYSTEM, choiceOf, localeOf, regionMenu } from "./logic";

describe("выбор в листе «Язык и регион»", () => {
  it("«Система» — пустая настройка документа, регион при ней не пишется", () => {
    expect(choiceOf({})).toEqual({ language: SYSTEM, region: "" });
    expect(localeOf({ language: SYSTEM, region: "DE" })).toEqual({});
  });
  it("язык и регион туда и обратно; без региона — только язык", () => {
    expect(localeOf(choiceOf({ language: "de", region: "AT" }))).toEqual({ language: "de", region: "AT" });
    expect(localeOf({ language: "fr", region: "" })).toEqual({ language: "fr" });
  });
});

describe("меню региона", () => {
  const info: LocaleSheetInfo = {
    systemLanguage: "русский",
    systemRegion: "Индонезия",
    languages: [],
    regions: [{ code: "US", name: "США" }, { code: "GB", name: "Великобритания" }],
    world: [{ name: "Азия", regions: [{ code: "ID", name: "Индонезия" }] }, { name: "Европа", regions: [{ code: "GB", name: "Великобритания" }] }],
    region: "GB",
    sample: ["", ""],
  };
  it("выбранный регион с галочкой, главные регионы языка, части света подменю", () => {
    const chosen: string[] = [];
    const menu = regionMenu(info, "GB", (c) => chosen.push(c));
    const labels = menu.map((m) => (m === "separator" ? "—" : m.label));
    expect(labels).toEqual(["Великобритания", "—", "США", "—", "Азия", "Европа"]);
    expect((menu[0] as MenuItem).checked).toBe(true);
    const asia = menu[4] as MenuItem;
    expect(asia.items?.map((m) => (m === "separator" ? "—" : m.label))).toEqual(["Индонезия"]);
    (asia.items?.[0] as MenuItem).onSelect?.();
    expect(chosen).toEqual(["ID"]);
  });
});
