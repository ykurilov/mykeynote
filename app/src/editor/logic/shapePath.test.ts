import { describe, expect, it } from "vitest";

import { shapeSvgPath } from "./shapePath";

describe("shapeSvgPath — контур фигуры в координатах рамки, как у ядра", () => {
  it("прямоугольник и ромб", () => {
    expect(shapeSvgPath({ type: "rectangle" }, 100, 50)).toBe(
      "M0 0L100 0L100 50L0 50Z",
    );
    expect(shapeSvgPath({ type: "diamond" }, 100, 50)).toBe(
      "M50 0L100 25L50 50L0 25Z",
    );
  });

  it("стрелка: наконечник не шире половины рамки", () => {
    expect(shapeSvgPath({ type: "arrow" }, 100, 100)).toBe(
      "M0 25L50 25L50 0L100 50L50 100L50 75L0 75Z",
    );
  });

  it("многоугольник начинается сверху посередине", () => {
    expect(
      shapeSvgPath({ type: "polygon", sides: 4 }, 100, 100).startsWith(
        "M50 0L",
      ),
    ).toBe(true);
  });

  it("овал и скруглённый прямоугольник — кривые", () => {
    expect(shapeSvgPath({ type: "ellipse" }, 100, 50)).toContain("C");
    expect(
      shapeSvgPath(
        { type: "roundedRectangle", cornerRadius: 10 },
        100,
        50,
      ).startsWith("M10 0L90 0C"),
    ).toBe(true);
  });

  it("свой путь в долях рамки растягивается", () => {
    expect(shapeSvgPath({ type: "path", d: "M0 0L1 1" }, 200, 100)).toBe(
      "M0 0L200 100",
    );
  });
});
