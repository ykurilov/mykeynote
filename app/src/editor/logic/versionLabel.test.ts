// Подписи версий в окне «Просмотреть все версии»: как у Keynote — «Сегодня в 18:07»,
// «Вчера в 9:05», дальше дата.
import { describe, expect, it } from "vitest";

import { versionDay, versionLabel } from "./versionLabel";

const at = (y: number, m: number, d: number, h: number, min: number) => new Date(y, m - 1, d, h, min).getTime();
const now = at(2026, 11, 29, 18, 30);

describe("подпись версии", () => {
  it("сегодня и вчера — словом и временем", () => {
    expect(versionLabel(at(2026, 11, 29, 18, 7), now)).toBe("Сегодня в 18:07");
    expect(versionLabel(at(2026, 11, 28, 9, 5), now)).toBe("Вчера в 9:05");
  });
  it("раньше — датой и временем; другой год — с годом", () => {
    expect(versionLabel(at(2026, 11, 20, 14, 0), now)).toBe("20 ноября в 14:00");
    expect(versionLabel(at(2025, 3, 2, 8, 41), now)).toBe("2 марта 2025 г. в 8:41");
  });
  it("на шкале версий — только день", () => {
    expect(versionDay(at(2026, 11, 29, 18, 7), now)).toBe("Сегодня");
    expect(versionDay(at(2026, 11, 28, 9, 5), now)).toBe("Вчера");
    expect(versionDay(at(2026, 11, 20, 14, 0), now)).toBe("20 ноября");
    expect(versionDay(at(2025, 3, 2, 8, 41), now)).toBe("2 марта 2025 г.");
  });
});
