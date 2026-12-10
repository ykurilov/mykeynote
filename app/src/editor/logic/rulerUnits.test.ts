import { describe, expect, it } from "vitest";

import { formatLength, parseLength } from "./rulerUnits";

// «Настройки › Линейки › Единицы линейки» Keynote 14.5 (замер k87): поля размера и позиции и ярлычки у курсора
// пишут длину в выбранных единицах — «200 пт», «7,06 см», «2,78″»; дробь до сотых, без хвостовых нулей.
describe("единицы линейки", () => {
  it("пункты — целыми, как раньше", () => {
    expect(formatLength(200, "points")).toBe("200 пт");
    expect(formatLength(697.6, "points")).toBe("698 пт");
    expect(formatLength(-0.2, "points")).toBe("0 пт");
  });

  it("сантиметры — до сотых через запятую, как в инспекторе Keynote", () => {
    expect(formatLength(200, "centimetres")).toBe("7,06 см");
    expect(formatLength(698, "centimetres")).toBe("24,62 см");
    expect(formatLength(602, "centimetres")).toBe("21,24 см");
    expect(formatLength(72, "centimetres")).toBe("2,54 см");
  });

  it("дюймы — знак ″ без пробела, лишние нули отброшены («8,9″»)", () => {
    expect(formatLength(200, "inches")).toBe("2,78″");
    expect(formatLength(698, "inches")).toBe("9,69″");
    expect(formatLength(640.8, "inches")).toBe("8,9″");
    expect(formatLength(144, "inches")).toBe("2″");
  });

  it("ввод: число без единиц — в выбранных, с единицами — в названных; ответ в пунктах", () => {
    expect(parseLength("2,54", "centimetres")).toBeCloseTo(72);
    expect(parseLength("2,54 см", "points")).toBeCloseTo(72);
    expect(parseLength("1″", "centimetres")).toBeCloseTo(72);
    expect(parseLength('2"', "points")).toBeCloseTo(144);
    expect(parseLength("100 пт", "inches")).toBe(100);
    expect(parseLength("-3", "points")).toBe(-3);
    expect(parseLength("абв", "points")).toBeUndefined();
  });
});
