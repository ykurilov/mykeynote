// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";

import { buildMediaMenuItems } from "./Toolbar";

describe("кнопка «Медиа» в панели инструментов", () => {
  it("состав и порядок пунктов меню «Медиа» совпадает с Keynote 14.5 (без «Музыка…» до замера)", () => {
    const normal = buildMediaMenuItems(false);
    expect(normal.map((x) => (x === "separator" ? "—" : x.label))).toEqual([
      "Фото или видео…",
      "Галерея изображений",
      "Видео из интернета…",
      "Запись звука",
      "Видеотрансляция",
      "—",
      "Выбрать…",
    ]);

    const layout = buildMediaMenuItems(true);
    const disabledLabels = layout
      .filter((x): x is Exclude<typeof x, "separator"> => x !== "separator" && Boolean(x.disabled))
      .map((x) => x.label);
    expect(disabledLabels).toEqual([
      "Галерея изображений",
      "Видео из интернета…",
      "Запись звука",
      "Видеотрансляция",
    ]);
  });
});
