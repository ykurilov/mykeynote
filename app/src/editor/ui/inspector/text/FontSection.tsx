// «Шрифт»: стили символов, гарнитура, начертание, кегль, Ж К Ч З, цвет и шестерёнка.
import { useState } from "react";

import type { SlideObject } from "../../../../bindings/SlideObject";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { useEditor } from "../../../editorState";
import { commonCharValue } from "../../../logic/textStyle";
import { formatChar } from "../../../textFormat";
import { ColorWell, MenuLabel, NumberField, Row, Section, Select, ToggleGroup } from "../../controls";
import { InspIcon } from "../../Icons";
import { Popover } from "../../Popover";
import { glyph } from "../StyleTab";
import { gearIcon } from "./textIcons";
import { faceLabel } from "../../../logic/faceNames";
import { currentFace, useFontFaces } from "./useFontFaces";
import { CharStylePicker } from "./CharStylePicker";
import { isEmptyText } from "../../../logic/objects";
import { TextOptions } from "./TextOptions";

/** Виды заливки текста, как в Keynote. Градиент и картинку текст пока не умеет. */
const TEXT_FILL_KINDS = [
  { value: "color", label: "Цвет текста" },
  { value: "gradient", label: "Градиентная заливка", disabled: true },
  { value: "image", label: "Заливка изображением", disabled: true },
  { value: "tinted", label: "Заливка изображением с тонированием", disabled: true },
] as const;

export function FontSection({ text, theme }: { text: TextContent | readonly TextContent[]; theme: Theme; objects?: SlideObject[] }) {
  const fonts = useEditor((s) => s.fonts);
  const [gear, setGear] = useState(false);
  const v = <K extends "fontFamily" | "fontSize" | "bold" | "italic" | "underline" | "strikethrough" | "color" | "fontWeight">(k: K) =>
    commonCharValue(theme, text, k);
  const family = v("fontFamily");
  const weight = v("fontWeight");
  const italic = v("italic");
  const faces = useFontFaces(family);
  const face = currentFace(faces, weight, italic);
  const familyOptions = [...new Set([...(family !== "mixed" ? [family] : []), ...fonts])].map((f) => ({ value: f, label: f }));
  const faceOptions = faces.map((f) => ({ value: f.name, label: faceLabel(f.name) }));
  // Как в Keynote при нескольких объектах: у разных шрифтов начертание пустое и
  // неактивно, в кегле серой подсказкой — кегль первого, стили символов неактивны.
  const several = Array.isArray(text) && text.length > 1;
  // Как в Keynote: у выбранного блока окно стилей символов открывается и стиль ложится на весь текст,
  // «+» в окне серый (новый стиль берётся из выделенного текста).
  // У пустого блока (в нём только подсказка «Текст») вне правки — тоже, как у Keynote (замер knQ27).
  const editing = useEditor((s) => s.editing);
  const texts = Array.isArray(text) ? (text as readonly TextContent[]) : [text as TextContent];
  const noChars = several || (!editing && texts.every(isEmptyText));
  const firstSize = commonCharValue(theme, Array.isArray(text) ? text[0] : (text as TextContent), "fontSize");

  return (
    <>
    <Section title="Шрифт" className="insp-section--font">
      <div className="insp-line">
        <Select label="Шрифт" value={family} options={familyOptions} onChange={(f) => formatChar({ fontFamily: f })} width="100%" />
      </div>
      <div className="insp-line insp-line--spread">
        <Select
          label="Начертание"
          width="100%"
          value={family === "mixed" ? "" : (face?.name ?? "mixed")}
          placeholder=""
          disabled={family === "mixed"}
          options={faceOptions}
          onChange={(name) => {
            const picked = faces.find((f) => f.name === name);
            if (picked) formatChar({ fontWeight: picked.weight, bold: picked.weight >= 600, italic: picked.italic });
          }}
        />
        <NumberField label="Кегль" value={v("fontSize")} mixedHint={firstSize === "mixed" ? undefined : firstSize} min={4} max={800} suffix="пт" width={64} onCommit={(s) => formatChar({ fontSize: s })} />
      </div>
      <div className="insp-line insp-line--spread">
        <ToggleGroup
          label="Начертание: Ж К Ч З"
          items={[
            { label: "Жирный (⌘B)", on: v("bold"), onChange: (b) => formatChar({ bold: b, fontWeight: b ? 700 : 400 }), icon: glyph({ fontWeight: 700 }, "B") },
            { label: "Курсив (⌘I)", on: italic, onChange: (b) => formatChar({ italic: b }), icon: glyph({ fontStyle: "italic", fontFamily: "Georgia, serif" }, "I") },
            { label: "Подчёркнутый (⌘U)", on: v("underline"), onChange: (b) => formatChar({ underline: b }), icon: glyph({ textDecoration: "underline" }, "U") },
            { label: "Зачёркнутый", on: v("strikethrough"), onChange: (b) => formatChar({ strikethrough: b }), icon: glyph({ textDecoration: "line-through" }, "S") },
          ]}
        />
        <span className="gear-anchor">
          <button className="gear-button" title="Дополнительные параметры текста" aria-label="Дополнительные параметры текста" aria-expanded={gear} onMouseDown={(e) => e.preventDefault()} onClick={() => setGear(!gear)}>
            {gearIcon()}
            {InspIcon.chevronDown()}
          </button>
          {gear ? (
            <Popover onClose={() => setGear(false)} className="text-options">
              <TextOptions text={text} theme={theme} />
            </Popover>
          ) : null}
        </span>
      </div>
      <Row label="Стили символов">
        <CharStylePicker theme={theme} texts={Array.isArray(text) ? text : [text as TextContent]} disabled={noChars} />
      </Row>
    </Section>
    <Section className="insp-section--color">
      <div className="insp-row">
        <MenuLabel label="Вид заливки текста" value="color" onChange={() => undefined} options={TEXT_FILL_KINDS} />
        <ColorWell label="Цвет текста" value={v("color")} onChange={(c) => formatChar({ color: c })} />
      </div>
    </Section>
    </>
  );
}
