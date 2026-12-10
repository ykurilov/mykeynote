import { beforeEach, describe, expect, it, vi } from "vitest";

const { messageMock } = vi.hoisted(() => ({ messageMock: vi.fn(async () => {}) }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ message: messageMock }));

import { notifyConversionNotes } from "./conversionNotice";

describe("notifyConversionNotes", () => {
  beforeEach(() => {
    messageMock.mockClear();
  });

  it("молчит при обычной конверсии (conversionAlert не выставлен)", () => {
    notifyConversionNotes([
      { conversionNote: "Изображение TIFF преобразовано в PNG." },
      { conversionNote: "Изображение WebP преобразовано в JPEG для совместимости.", conversionAlert: false },
      { conversionNote: "Фильм преобразован в формат H.264 для старых устройств." },
      undefined,
      null,
    ]);
    expect(messageMock).not.toHaveBeenCalled();
  });

  it("показывает окно только при сбое или потере (conversionAlert: true) без дублей", () => {
    notifyConversionNotes([
      { conversionNote: "Изображение TIFF преобразовано в PNG." },
      { conversionNote: "Оптимизация фильма не удалась — файл вставлен в исходном формате.", conversionAlert: true },
      { conversionNote: "Оптимизация фильма не удалась — файл вставлен в исходном формате.", conversionAlert: true },
      { conversionNote: "Анимированный WebP оставлен без преобразования, чтобы сохранить анимацию.", conversionAlert: true },
    ]);
    expect(messageMock).toHaveBeenCalledTimes(1);
    expect(messageMock).toHaveBeenCalledWith(
      "Оптимизация фильма не удалась — файл вставлен в исходном формате.\nАнимированный WebP оставлен без преобразования, чтобы сохранить анимацию.",
      { title: "MyKeynote", kind: "info" },
    );
  });
});
