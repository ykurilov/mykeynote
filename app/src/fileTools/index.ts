// «Файл › Уменьшить размер файла…», «Сохранить тему…» и «Напечатать…», как у Keynote.
// Команды — app/src-tauri/src/windows/file_tools.rs.
import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";
import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { create } from "zustand";

import type { FileSizeEstimate } from "../bindings/FileSizeEstimate";
import type { ReduceFileSizeCounts } from "../bindings/ReduceFileSizeCounts";
import type { ReduceFileSizeOptions } from "../bindings/ReduceFileSizeOptions";
import { errorMessage } from "../core/errors";
import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import { selectedSlideIds } from "../editor/actions";
import { pdfBuildStages } from "../show/pdfStages";
import { ReduceSizeSheet, type ReduceSizeActions } from "./ReduceSizeSheet";
import { reduceFailureWarning, reducedCopyName, themeFileName } from "./logic";

import "./fileTools.css";

const useReduceSheet = create<{ actions: ReduceSizeActions | null; close(): void }>((set) => ({ actions: null, close: () => set({ actions: null }) }));

async function failed(what: string, e: unknown) {
  await message(`${what}: ${errorMessage(e)}`, { title: "MyKeynote", kind: "error" });
}

/** «Уменьшить размер файла…»: лист с оценкой; оценка считается в ядре в фоне. */
export function openReduceSizeSheet(): void {
  const { doc, summary } = useDocument.getState();
  if (!doc) return;
  const actions: ReduceSizeActions = {
    estimate: (options: ReduceFileSizeOptions) => invoke<FileSizeEstimate>("window_file_size_estimate", { doc, options }),
    reduceThis: async (options: ReduceFileSizeOptions) => {
      try {
        const counts = await invoke<ReduceFileSizeCounts>("window_reduce_file_size", { doc, options });
        const warn = reduceFailureWarning(counts);
        if (warn) await message(warn, { title: "MyKeynote", kind: "warning" });
      } catch (e) {
        await failed("Не удалось уменьшить файл", e);
      }
    },
    reduceCopy: async (options: ReduceFileSizeOptions) => {
      const name = reducedCopyName({ path: summary?.path, title: summary?.title });
      const path = await invoke<string | null>("window_choose_save_path", { name, extension: "mykey", prompt: "Уменьшить" });
      if (!path) return;
      try {
        const counts = await invoke<ReduceFileSizeCounts>("window_write_reduced_copy", { doc, path, options });
        const warn = reduceFailureWarning(counts);
        if (warn) await message(warn, { title: "MyKeynote", kind: "warning" });
      } catch (e) {
        await failed("Не удалось сохранить уменьшенную копию", e);
      }
    },
  };
  useReduceSheet.setState({ actions });
}

/** «Сохранить тему…»: вопрос Keynote — в окно выбора тем или файлом на компьютер. */
export async function saveTheme(): Promise<void> {
  const { doc, summary } = useDocument.getState();
  if (!doc) return;
  try {
    const choice = await invoke<"add" | "save" | null>("window_save_theme_ask");
    if (choice === "add") {
      await invoke("window_add_user_theme", { doc });
    } else if (choice === "save") {
      const name = themeFileName({ path: summary?.path, title: summary?.title });
      const path = await invoke<string | null>("window_choose_save_path", { name, extension: "mykeytheme", prompt: "Сохранить" });
      if (path) await invoke<string>("window_write_theme_file", { doc, path });
    }
  } catch (e) {
    await failed("Не удалось сохранить тему", e);
  }
}

/** «Напечатать…»: системное окно печати листом на окне документа. */
export async function print(): Promise<void> {
  const { doc, documentPresentation, presentation } = useDocument.getState();
  if (!doc) return;
  try {
    // Стадии анимаций — для галочки «Напечатать каждую стадию анимации».
    const buildStages = pdfBuildStages((documentPresentation ?? presentation)?.slides ?? []);
    // Выбранные в навигаторе — для «Страницы: Выбранное в приложении «MyKeynote»».
    await invoke("window_print", { doc, buildStages, selected: selectedSlideIds() });
  } catch (e) {
    await failed("Не удалось напечатать", e);
  }
}

let mounted = false;

export function registerFileToolsMenu(): void {
  registerMenuHandler("file.reduceSize", openReduceSizeSheet);
  registerMenuHandler("file.saveTheme", () => void saveTheme());
  registerMenuHandler("file.print", () => void print());
  if (mounted) return;
  mounted = true;
  const host = document.createElement("div");
  document.body.appendChild(host);
  createRoot(host).render(createElement(SheetHost));
}

function SheetHost() {
  const { actions, close } = useReduceSheet();
  if (!actions) return null;
  return createElement(ReduceSizeSheet, { actions, onClose: close });
}
