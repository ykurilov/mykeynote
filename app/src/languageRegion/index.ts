// «Файл › Дополнения › Язык и регион…», как у Keynote. Данные листа — команда
// `window_locale_sheet` (app/src-tauri/src/windows/locale_sheet.rs); выбор — команда `setLocale`.
import { invoke } from "@tauri-apps/api/core";
import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { create } from "zustand";

import type { DocumentLocale } from "../bindings/DocumentLocale";
import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { execute } from "../editor/actions";
import { LanguageRegionSheet, type LanguageRegionActions } from "./LanguageRegionSheet";
import type { LocaleSheetInfo } from "../bindings/LocaleSheetInfo";

import "./languageRegion.css";

const useSheet = create<{ initial: DocumentLocale | null; close(): void }>((set) => ({ initial: null, close: () => set({ initial: null }) }));

const actions: LanguageRegionActions = {
  info: (locale) => invoke<LocaleSheetInfo>("window_locale_sheet", { locale }),
  apply: (locale) => {
    const now = useDocument.getState().presentation?.locale ?? {};
    if (now.language === locale.language && now.region === locale.region) return;
    void execute({ type: "setLocale", locale });
  },
};

export function openLanguageRegionSheet(): void {
  const { doc, presentation } = useDocument.getState();
  if (!doc || !presentation) return;
  useSheet.setState({ initial: presentation.locale ?? {} });
}

let mounted = false;

export function registerLanguageRegionMenu(): void {
  registerMenuHandler("file.languageRegion", openLanguageRegionSheet);
  if (mounted) return;
  mounted = true;
  const host = document.createElement("div");
  document.body.appendChild(host);
  createRoot(host).render(createElement(SheetHost));
}

function SheetHost() {
  const { initial, close } = useSheet();
  if (!initial) return null;
  return createElement(LanguageRegionSheet, { initial, actions, onClose: close });
}
