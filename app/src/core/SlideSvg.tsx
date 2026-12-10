// Картинка слайда из ядра. Заполняет свою коробку целиком: коробки миниатюр
// и холста округлены до пикселя экрана, и с сохранением пропорций по краю
// осталась бы дробная полоса — сквозь неё просвечивал бы фон. Подложки нет.
import { memo, useRef } from "react";

import { useImagesOnDevicePixels } from "./pixelSnap";
import { useScreenFontSmoothing } from "./screenFontSmoothing";

const filling = (svg: string) => svg.replace("<svg ", '<svg preserveAspectRatio="none" ');

export const SlideSvg = memo(function SlideSvg({ svg, className }: { svg: string | undefined; className?: string }) {
  const box = useRef<HTMLDivElement>(null);
  useScreenFontSmoothing(box, svg);
  useImagesOnDevicePixels(box, svg);
  if (!svg) return <div className={`slide-svg slide-svg--loading ${className ?? ""}`} />;
  return <div ref={box} className={`slide-svg slide-svg--filled ${className ?? ""}`} dangerouslySetInnerHTML={{ __html: filling(svg) }} />;
});
