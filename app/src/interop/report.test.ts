import { describe, expect, it } from "vitest";

import { importReportText } from "./report";

describe("отчёт импорта", () => {
  it("всё перенеслось — сообщения нет", () => {
    expect(importReportText({ slideCount: 3, skipped: [] })).toBe("");
  });
  it("перечисляет пропущенное без повторов и с ограничением длины", () => {
    const text = importReportText({ slideCount: 2, skipped: ["Видео", "Видео", ...Array.from({ length: 14 }, (_, i) => `Диаграмма ${i}`)] });
    expect(text).toContain("Слайдов перенесено: 2");
    expect(text.match(/Видео/g)).toHaveLength(1);
    expect(text).toContain("…и ещё 3");
  });
});
