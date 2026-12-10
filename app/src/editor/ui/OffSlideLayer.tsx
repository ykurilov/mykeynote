// Часть объекта за краем слайда — бледная, как в Keynote (замер k72, k74: 25 % поверх серого холста,
// и у выбранного, и при перетаскивании). Под обычным слайдом — его копия без обрезки по краю;
// внутри слайда её закрывает непрозрачный фон слайда. Копия есть, только когда что-то выходит
// за край: лишний раз второй слайд не рисуем. Миниатюры, показ и экспорт режут по краю, как прежде.
import type { Frame } from "../../bindings/Frame";
import type { Size } from "../../bindings/Size";
import type { SlideObject } from "../../bindings/SlideObject";
import { SlideSvg } from "../../core/SlideSvg";
import { frameBounds } from "../logic/geometry";

// Рамка — от протяжки (frameOf), а не из документа: бледная часть видна прямо пока объект тянут.
const reachesPastSlide = (objects: SlideObject[], size: Size, frameOf: (o: SlideObject) => Frame) =>
  objects.some((o) => {
    const b = frameBounds(frameOf(o));
    return b.x < 0 || b.y < 0 || b.x + b.width > size.width || b.y + b.height > size.height;
  });

// При вводе текста слайд приходит двумя слоями ядра (svg — нижний, above — верхний) без текста
// редактируемого объекта: его рисует поле ввода, и за краем он тоже один — в поле.
export function OffSlideLayer({
  svg,
  above,
  objects,
  size,
  frameOf = (o) => o.frame,
}: {
  svg: string | undefined;
  above?: string | null;
  objects: SlideObject[];
  size: Size;
  frameOf?: (o: SlideObject) => Frame;
}) {
  if (!svg || !reachesPastSlide(objects, size, frameOf)) return null;
  if (!above) return <SlideSvg svg={svg} className="stage__offslide" />;
  // Оба слоя — под одной бледностью: полоса поверх плашки за краем смешивается как в одной копии.
  return (
    <div className="stage__offslide">
      <SlideSvg svg={svg} className="stage__offslide-layer" />
      <SlideSvg svg={above} className="stage__offslide-layer" />
    </div>
  );
}
