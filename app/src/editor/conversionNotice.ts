// Единое уведомление о преобразовании медиафайлов при вставке.
// Как в Keynote: обычные конверсии (TIFF/HEIC/PDF/WebP → PNG/JPEG, H.264/M4A без потерь)
// проходят молча; модальное окно показывается только при сбое оптимизации или потере
// (например, альфа-канал → чёрный, HDR → SDR, анимированный WebP оставлен как есть).
import { message } from "@tauri-apps/plugin-dialog";

export interface ConversionNoticeItem {
  conversionNote?: string;
  conversionAlert?: boolean;
}

/** Показать модальное уведомление только для заметок со сбоем или потерей (`conversionAlert: true`). */
export function notifyConversionNotes(items: Array<ConversionNoticeItem | null | undefined>) {
  const alerts: string[] = [];
  for (const item of items) {
    if (item?.conversionAlert && item.conversionNote && !alerts.includes(item.conversionNote)) {
      alerts.push(item.conversionNote);
    }
  }
  if (alerts.length) {
    void message(alerts.join("\n"), { title: "MyKeynote", kind: "info" }).catch(() => {});
  }
}
