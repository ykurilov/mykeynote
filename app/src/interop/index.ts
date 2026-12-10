// Этап B — экспорт PDF и PowerPoint, импорт PowerPoint (через «Открыть…»). Папка принадлежит этапу B.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { message } from "@tauri-apps/plugin-dialog";

import type { ExportReport } from "../bindings/ExportReport";
import type { ImportReport } from "../bindings/ImportReport";
import type { MovieExportStats } from "../bindings/MovieExportStats";
import { errorMessage } from "../core/errors";
import { registerMenuHandler } from "../core/menu";
import { useDocument } from "../core/store";
import type { DocId } from "../core/types";
import { passwordApi } from "../password/api";
import { openExportSheet, type ExportProgressCallbacks } from "./exportSheet";
import { showExportWarnings } from "./exportWarnings";
import { imagesRequest, movieRequest, pdfRequest, pptxRequest, type ExportState } from "./exportSheet/logic";
import { importReportText } from "./report";

async function failed(what: string, e: unknown) {
  await message(`${what}: ${errorMessage(e)}`, { title: "MyKeynote", kind: "error" });
}

/** «Файл › Экспортировать в › PDF…»: лист «Экспорт презентации» на вкладке PDF. */
export function exportPdf(): void {
  if (useDocument.getState().doc) openExportSheet("pdf", writeExport);
}

/** «Файл › Экспортировать в › PowerPoint…»: тот же лист на вкладке PowerPoint. */
export function exportPptx(): void {
  if (useDocument.getState().doc) openExportSheet("pptx", writeExport);
}

/** «Файл › Экспортировать в › Фильм…»: тот же лист на вкладке «Фильм». */
export function exportMovie(): void {
  if (useDocument.getState().doc) openExportSheet("movie", writeExport);
}

/** «Файл › Экспортировать в › Изображения…»: тот же лист на вкладке «Изображения». */
export function exportImages(): void {
  if (useDocument.getState().doc) openExportSheet("images", writeExport);
}

async function writeExport(s: ExportState, path: string, progress?: ExportProgressCallbacks): Promise<boolean> {
  const { doc, documentPresentation, presentation } = useDocument.getState();
  if (!doc) return false;
  if (s.tab === "pdf") {
    try {
      const options = pdfRequest(s, (documentPresentation ?? presentation)?.slides ?? []);
      await invoke("show_export_pdf", { doc, path, options });
      // PDF защищённой презентации без своего пароля — с её паролем.
      if (!options.password) await passwordApi.protectPdf(doc, path);
      return true;
    } catch (e) {
      await failed("Не удалось сохранить PDF", e);
    }
  } else if (s.tab === "pptx") {
    try {
      const report = await invoke<ExportReport>("show_export_pptx", { doc, path, options: pptxRequest(s) });
      // Что PowerPoint покажет упрощённо — окном «Предупреждения», как у Keynote.
      showExportWarnings(useDocument.getState().summary?.title ?? "", report?.warnings ?? []);
      return true;
    } catch (e) {
      await failed("Не удалось сохранить PowerPoint", e);
    }
  } else if (s.tab === "images") {
    try {
      const options = imagesRequest(s, (documentPresentation ?? presentation)?.slides ?? []);
      await invoke("show_export_images", { doc, path, options });
      return true;
    } catch (e) {
      await failed("Не удалось сохранить изображения", e);
    }
  } else if (s.tab === "movie") {
    const jobId = progress?.jobId;
    let unlisten: (() => void) | null = null;
    try {
      if (progress) {
        unlisten = await listen<{ jobId: string; progress: number }>("movie-export-progress", (ev) => {
          if (ev.payload.jobId === progress.jobId) progress.onProgress(ev.payload.progress);
        });
      }
      const options = movieRequest(s, (documentPresentation ?? presentation)?.slides ?? []);
      const stats = await invoke<MovieExportStats>("show_export_movie", { doc, path, options, jobId });
      if (stats?.warnings?.length) {
        showExportWarnings(useDocument.getState().summary?.title ?? "", stats.warnings, {
          lead: "При экспорте фильма возникли предупреждения.",
          sub: "Часть медиафайлов могла не попасть в итоговый фильм.",
        });
      }
      return true;
    } catch (e) {
      const msg = errorMessage(e);
      if (!msg.includes("отменён")) await failed("Не удалось сохранить фильм", e);
    } finally {
      unlisten?.();
    }
  }
  return false;
}

/** .pptx из «Файл › Открыть…» или перетаскивания: новая презентация в своём окне, отчёт об импорте — над ним. */
export async function importPowerPoint(path: string): Promise<void> {
  try {
    const { doc, report } = await invoke<{ doc: DocId; report: ImportReport }>("show_import_pptx", { path });
    await invoke("window_focus_doc", { doc });
    const text = importReportText(report);
    if (text) await message(text, { title: "Импорт PowerPoint", kind: "info" });
  } catch (e) {
    await failed("Не удалось открыть PowerPoint", e);
  }
}

/** .key (Keynote) из «Файл › Открыть…» или перетаскивания: новая презентация в своём окне с отчётом потерь. */
export async function importKeynote(path: string): Promise<void> {
  try {
    const res = await invoke<{ doc: DocId; report: ImportReport } | null>("show_import_keynote", { path });
    if (!res) return; // Защищённый файл: открыто окно «Ввод пароля».
    await invoke("window_focus_doc", { doc: res.doc });
    const text = importReportText(res.report);
    if (text) await message(text, { title: "Импорт Keynote", kind: "info" });
  } catch (e) {
    await failed("Не удалось открыть Keynote", e);
  }
}

export function registerInteropMenu(): void {
  registerMenuHandler("file.exportPdf", exportPdf);
  registerMenuHandler("file.exportPptx", exportPptx);
  registerMenuHandler("file.exportMovie", exportMovie);
  registerMenuHandler("file.exportImages", exportImages);
}
