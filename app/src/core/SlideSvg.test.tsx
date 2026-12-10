import { renderToStaticMarkup } from "react-dom/server";
import { describe, expect, it } from "vitest";

import { SlideSvg } from "./SlideSvg";

const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" width="1920" height="1080"><rect width="1920" height="1080" fill="#123"/></svg>';

describe("миниатюра слайда заполняет свою коробку без светлой полосы", () => {
  // Коробки миниатюр округлены до целой точки (лента: 90×51 при слайде 16:9, карточка макета 77×44),
  // а слайд с сохранением пропорций был бы ниже на долю точки — снизу просвечивал фон коробки.
  it("картинка тянется на всю коробку, а не вписывается с сохранением пропорций", () => {
    const html = renderToStaticMarkup(<SlideSvg svg={svg} className="navigator__thumb" />);
    expect(html).toContain('<svg preserveAspectRatio="none" ');
  });

  it("у готовой картинки нет подложки: класс без фона, загрузка — с серым местом", () => {
    expect(renderToStaticMarkup(<SlideSvg svg={svg} />)).toContain("slide-svg--filled");
    expect(renderToStaticMarkup(<SlideSvg svg={undefined} />)).toContain("slide-svg--loading");
  });
});
