// Пароль на файл, как в Keynote: листы в окне презентации, окно «Ввод пароля»,
// пункт «Файл → Задать пароль…». Команды — app/src-tauri/src/password.
import { createElement, useEffect } from "react";
import { createRoot } from "react-dom/client";
import { getCurrentWindow } from "@tauri-apps/api/window";

import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { passwordApi } from "./api";
import { PasswordSheet } from "./PasswordSheet";
import { usePasswordSheet } from "./sheetState";

import "./password.css";

export { PasswordPrompt } from "./PasswordPrompt";
export { PasswordSection } from "./PasswordSection";
export { passwordApi } from "./api";

export function openPasswordSheet(): void {
  const isProtected = useDocument.getState().summary?.protected ?? false;
  usePasswordSheet.getState().open(isProtected ? "change" : "set");
}

let mounted = false;

/** Пункт меню и место для листов в окне редактора. */
export function registerPasswordMenu(): void {
  registerMenuHandler("file.password", openPasswordSheet);
  if (mounted) return;
  mounted = true;
  const host = document.createElement("div");
  document.body.appendChild(host);
  createRoot(host).render(createElement(SheetHost));
}

function SheetHost() {
  const { mode, close } = usePasswordSheet();
  const doc = useDocument((s) => s.doc);
  const isProtected = useDocument((s) => s.summary?.protected ?? false);

  // Подпись пункта меню — по документу в фокусе.
  useEffect(() => {
    if (document.hasFocus()) void passwordApi.menuState(isProtected);
    const off = getCurrentWindow().onFocusChanged(({ payload }) => payload && void passwordApi.menuState(isProtected));
    return () => void off.then((f) => f());
  }, [isProtected]);

  if (!mode || !doc) return null;
  return createElement(PasswordSheet, { mode, doc, onClose: close });
}
