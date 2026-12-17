// Лист «Экспорт презентации» в окне документа: открыть на вкладке, сохранить файл,
// показать прогресс экспорта фильма и отменить активную запись по кнопке «Отменить».
import { createElement } from "react";
import { createRoot } from "react-dom/client";
import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";
import { create } from "zustand";

import { errorMessage } from "../../core/errors";
import { useDocument } from "../../core/store";
import { ExportSheet } from "./ExportSheet";
import { exportDirectory, exportExtension, exportFileName, initialExport, type ExportContext, type ExportState, type ExportTab } from "./logic";

import "../../password/password.css";
import "./exportSheet.css";

export type ExportProgressCallbacks = {
  jobId: string;
  onProgress: (progress: number) => void;
};

/** Записать файл выбранного формата по пути: `true`, если записан. */
export type ExportWriter = (s: ExportState, path: string, progress?: ExportProgressCallbacks) => Promise<boolean>;

interface ExportSheetStore {
  state: ExportState | null;
  progress: number | null;
  activeJobId: string | null;
  open(tab: ExportTab, ctx?: ExportContext): void;
  setExporting(jobId: string | null, progress: number | null): void;
  close(): void;
}

const useExportSheet = create<ExportSheetStore>((set) => ({
  state: null,
  progress: null,
  activeJobId: null,
  open: (tab, ctx) => set({ state: initialExport(tab, ctx), progress: null, activeJobId: null }),
  setExporting: (activeJobId, progress) => set({ activeJobId, progress }),
  close: () => set({ state: null, progress: null, activeJobId: null }),
}));

let writer: ExportWriter | null = null;
let mounted = false;

export function openExportSheet(tab: ExportTab, write: ExportWriter): void {
  writer = write;
  if (!mounted) {
    mounted = true;
    const host = document.createElement("div");
    document.body.appendChild(host);
    createRoot(host).render(createElement(SheetHost));
  }
  const { documentPresentation, presentation } = useDocument.getState();
  const pres = documentPresentation ?? presentation;
  useExportSheet.getState().open(tab, {
    slideCount: pres?.slides.length ?? 1,
    slideSize: pres?.slideSize,
    hasRecording: Boolean(pres?.recording && pres.recording.events.length > 0 && pres.recording.durationMs > 0),
  });
}

function SheetHost() {
  const { state, progress, activeJobId, close } = useExportSheet();
  if (!state) return null;
  return createElement(ExportSheet, {
    initial: state,
    exportProgress: progress,
    onCancel: () => {
      if (activeJobId) {
        void invoke("show_cancel_export_movie", { jobId: activeJobId });
        return;
      }
      close();
    },
    onSave: (s: ExportState) => {
      if (s.tab === "movie") {
        void saveMovieWithProgress(s);
        return;
      }
      close();
      if (writer) void saveExportAs(s, writer);
    },
    onShare: async (s: ExportState, button: DOMRect) => {
      if (await shareCopy(s, button)) close();
    },
  });
}

/** «Отправить копию»: копия во временной папке и меню «Поделиться» у кнопки.
 *  `true` — выбрали службу, лист можно закрыть. */
async function shareCopy(s: ExportState, button: DOMRect): Promise<boolean> {
  const name = copyName(s);
  if (!name || !writer) return false;
  const path = await invoke<string>("window_share_copy_path", { name });
  if (s.tab === "movie") {
    const jobId = `movie-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
    const store = useExportSheet.getState();
    store.setExporting(jobId, 0);
    let ok = false;
    try {
      ok = await writer(s, path, {
        jobId,
        onProgress: (p) => useExportSheet.getState().setExporting(jobId, p),
      });
    } finally {
      useExportSheet.getState().setExporting(null, null);
    }
    if (!ok) return false;
  } else if (!(await writer(s, path))) {
    return false;
  }
  const rect = { x: button.left, y: button.top, width: button.width, height: button.height };
  return invoke<boolean>("window_share_file", { path, rect });
}

function copyName(s: ExportState): string | null {
  const extension = exportExtension(s);
  if (extension === null) return null;
  const { summary } = useDocument.getState();
  return exportFileName({ path: summary?.path, title: summary?.title }, extension);
}

/** «Сохранить…»: окно «Экспортировать» в папке презентации, затем запись файла.
 *  Сбой самого окна не теряется молча — человек видит сообщение. */
export async function saveExportAs(s: ExportState, write: ExportWriter): Promise<void> {
  try {
    const path = await chooseExportPath(s);
    if (path) await write(s, path);
  } catch (e) {
    await reportExportFailure(e);
  }
}

/** Путь из окна «Экспортировать» или `null`, если нажали «Отменить». Пустое расширение — папка картинок. */
async function chooseExportPath(s: ExportState): Promise<string | null> {
  const extension = exportExtension(s);
  const name = copyName(s);
  if (extension === null || !name) return null;
  const { summary } = useDocument.getState();
  const directory = exportDirectory({ path: summary?.path, draft: summary?.draft });
  return invoke<string | null>("window_choose_save_path", { name, extension, prompt: "Экспортировать", directory });
}

async function reportExportFailure(e: unknown): Promise<void> {
  await message(`Не удалось экспортировать: ${errorMessage(e)}`, { title: "MyKeynote", kind: "error" });
}

async function saveMovieWithProgress(s: ExportState): Promise<void> {
  if (!writer) return;
  let path: string | null;
  try {
    path = await chooseExportPath(s);
  } catch (e) {
    await reportExportFailure(e);
    return;
  }
  if (!path) return;
  const jobId = `movie-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`;
  useExportSheet.getState().setExporting(jobId, 0);
  try {
    const ok = await writer(s, path, {
      jobId,
      onProgress: (p) => useExportSheet.getState().setExporting(jobId, p),
    });
    if (ok) useExportSheet.getState().close();
  } finally {
    if (useExportSheet.getState().activeJobId === jobId) {
      useExportSheet.getState().setExporting(null, null);
    }
  }
}
