// @vitest-environment happy-dom
// Линия выравнивания, как у Keynote (замеры k77, k78): 1 пт, ровно в два пикселя экрана, без размытия.
import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { GuideLine } from "./GuideLine";

describe("линия выравнивания на сетке в полпикселя", () => {
  it("горизонтальная: координаты округлены до половины точки экрана", () => {
    const html = renderToStaticMarkup(<svg><GuideLine guide={{ orientation: "horizontal", position: 540, from: 0, to: 1920 }} scale={0.5875} /></svg>);
    expect(html).toContain('class="guide"');
    expect(html).toContain('y1="317.5"');
    expect(html).toContain('y2="317.5"');
    expect(html).toContain('x2="1128"');
  });

  it("вертикальная — то же по x", () => {
    const html = renderToStaticMarkup(<svg><GuideLine guide={{ orientation: "vertical", position: 961, from: 0, to: 100 }} scale={0.5875} /></svg>);
    expect(html).toContain('x1="564.5"');
    expect(html).toContain('y2="59"');
  });
});
