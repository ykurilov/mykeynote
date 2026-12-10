// Отчёт импорта для человека: что из файла не перенеслось.
import type { ImportReport } from "../bindings/ImportReport";

/** Текст сообщения; пустая строка — всё перенеслось, сообщать нечего. */
export function importReportText(report: ImportReport): string {
  const unique = [...new Set(report.skipped.map((s) => s.trim()).filter(Boolean))];
  if (unique.length === 0) return "";
  const shown = unique.slice(0, 12);
  const more = unique.length - shown.length;
  return [
    `Слайдов перенесено: ${report.slideCount}. Не перенеслось:`,
    ...shown.map((s) => `• ${s}`),
    ...(more > 0 ? [`…и ещё ${more}`] : []),
  ].join("\n");
}
