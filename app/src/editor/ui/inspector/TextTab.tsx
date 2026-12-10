// Формат → Текст: переключатель «Стиль / Макет» и две панели.
import { useState } from "react";

import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { currentSlide } from "../../actions";
import { placeholderTextBase } from "../../logic/paragraphStyleEdits";
import { Segmented } from "../controls";
import { firstText } from "./StyleTab";
import { LayoutPane } from "./text/LayoutPane";
import { ParagraphStyleCard } from "./text/ParagraphStyleCard";
import { StylePane } from "./text/StylePane";

export function TextTab({ objects }: { objects: SlideObject[] }) {
  const { presentation } = useDocument();
  const [pane, setPane] = useState<"style" | "layout">("style");
  const theme = presentation!.theme;
  const t = firstText(objects);
  const withText = objects.filter((o) => firstText([o]) !== null);
  const texts = withText.map((o) => firstText([o])!);
  const slide = currentSlide();
  // Как у Keynote: вид образца макета у заполнителя — не правка, «*» ставит только своё поверх него.
  const bases = withText.map((o) => (slide ? placeholderTextBase(theme, slide, o.id) : undefined));
  if (!t)
    return (
      <p className="insp-empty">
        У объекта пока нет текста. Дважды щёлкните по нему, чтобы ввести текст.
      </p>
    );
  const isText = objects.some((o) => o.content.type === "text");
  return (
    <>
      {/* Как у Keynote: карточка стиля и «Стиль/Макет» стоят на месте, под ними прокручивается остальное. */}
      <div className="text-tab-head">
        <ParagraphStyleCard text={t} texts={texts} bases={bases} />
        <div className="text-pane-switch">
          <Segmented
            wide
            label="Раздел вкладки «Текст»"
            value={pane}
            onChange={setPane}
            options={[
              { value: "style", label: "Стиль" },
              { value: "layout", label: "Макет" },
            ]}
          />
        </div>
      </div>
      {pane === "style" ? (
        <StylePane text={t} texts={texts} theme={theme} objects={objects} />
      ) : (
        <LayoutPane text={t} texts={texts} theme={theme} isText={isText} />
      )}
    </>
  );
}
