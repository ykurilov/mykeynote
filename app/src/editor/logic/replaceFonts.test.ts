import { describe, expect, it } from "vitest";
import { faceName, nearestFace, replacements } from "./replaceFonts";

const faces = [
  { name: "Regular", weight: 400, italic: false },
  { name: "Italic", weight: 400, italic: true },
  { name: "Bold", weight: 700, italic: false },
];
const font = (family: string, weight = 400, italic = false) => ({ family, weight, italic });

describe("окно «Заменить шрифты»", () => {
  it("подпись начертания — из системы, иначе по насыщенности", () => {
    expect(faceName(font("X", 700), faces)).toBe("Bold");
    expect(faceName(font("X", 300, true), [])).toBe("Light Italic");
    expect(faceName(font("X", 400, true), [])).toBe("Italic");
  });

  it("ближайшее начертание сохраняет наклон", () => {
    expect(nearestFace(faces, 600, false)?.name).toBe("Bold");
    expect(nearestFace(faces, 700, true)?.name).toBe("Italic");
  });

  it("в ядро идут только изменённые строки", () => {
    const rows = [
      { from: font("Inter"), to: font("Inter") },
      { from: font("Inter", 700), to: font("Georgia", 700) },
    ];
    expect(replacements(rows)).toEqual([{ from: font("Inter", 700), to: font("Georgia", 700) }]);
  });
});
