// Инспектор, пока правят заметки докладчика, как у Keynote: заголовок
// «Заметки докладчика», карточка стиля, шрифт (Helvetica Neue 22 пт), цвет,
// выравнивание, отступ, интервалы и списки. Правки идут в выделенный кусок
// заметок тем же путём, что у текста на слайде.
import { useEffect, useReducer } from "react";

import type { TextContent } from "../../../bindings/TextContent";
import { useDocument } from "../../../core/store";
import { notesBodyOf } from "../../logic/notesPane";
import { canShiftLevels, commonParagraphValue, MAX_LEVEL } from "../../logic/textStyle";
import { formatParagraph, shiftLevel } from "../../textFormat";
import { textEditing } from "../textEditing";
import { Section, Segmented, ToggleGroup } from "../controls";
import { InspIcon } from "../Icons";
import { Body, Heading } from "./common";
import { FontSection } from "./text/FontSection";
import { ListSection } from "./text/ListSection";
import { SpacingSection } from "./text/SpacingSection";

/** Стиль заметок Keynote: Helvetica Neue 22 пт, чёрный, по левому краю, интервал 1,2 строки, без отбивок. */
const NOTES_CHAR = { fontFamily: "Helvetica Neue", fontSize: 22, color: "#000000", bold: false, italic: false, underline: false, strikethrough: false };
const NOTES_PARAGRAPH = { align: "left", lineSpacing: 1.2, lineSpacingRule: "multiple", spaceBefore: 0, spaceAfter: 0 };

export function NotesPanel() {
  const theme = useDocument((s) => s.presentation?.theme);
  const slide = useDocument((s) => s.presentation?.slides.find((x) => x.id === s.currentSlide));
  // Кнопки отступа смотрят на абзац под курсором: перерисовать при каждом его сдвиге.
  const [, redraw] = useReducer((n: number) => n + 1, 0);
  useEffect(() => {
    document.addEventListener("selectionchange", redraw);
    return () => document.removeEventListener("selectionchange", redraw);
  }, []);
  if (!theme) return null;
  const text = { role: "textBox", body: notesBodyOf(slide), charStyle: NOTES_CHAR, paragraphStyle: NOTES_PARAGRAPH } as unknown as TextContent;
  const align = commonParagraphValue(theme, [text], "align");
  // Как у Keynote: «уменьшить» серая на нулевом отступе, «увеличить» — на последнем.
  const canShift = (delta: number) => {
    const levels = textEditing.active() ? textEditing.selectedLevels() : null;
    if (!levels) return canShiftLevels([text], delta);
    return levels.some((l) => (delta < 0 ? l > 0 : l < MAX_LEVEL));
  };
  const shift = (delta: number) => {
    shiftLevel(delta);
    redraw();
  };
  return (
    <>
      <Heading>Заметки докладчика</Heading>
      <Body>
        <div className="notes-insp">
        <div className="para-card-anchor">
          <div className="para-card">
            <button className="para-card__pick" aria-label="Стиль абзаца: Заметки докладчика" onMouseDown={(e) => e.preventDefault()}>
              <span className="para-card__name-box"><span className="para-card__name">Заметки докладчика</span></span>
              <span className="layout-card__chevron">{InspIcon.chevronDown()}</span>
            </button>
          </div>
        </div>
        <FontSection text={[text]} theme={theme} />
        <Section className="insp-section--align">
          <div className="insp-line">
            <Segmented
              wide
              label="Выравнивание"
              value={align}
              onChange={(a) => formatParagraph({ align: a })}
              options={[
                { value: "left", label: "По левому краю", icon: InspIcon.alignLeft() },
                { value: "center", label: "По центру", icon: InspIcon.alignCenter() },
                { value: "right", label: "По правому краю", icon: InspIcon.alignRight() },
                { value: "justify", label: "По ширине", icon: InspIcon.alignJustify() },
              ]}
            />
          </div>
          <div className="insp-line">
            <ToggleGroup
              wide
              label="Отступ"
              items={[
                { label: "Уменьшить отступ (⇧Tab)", on: false, onChange: () => shift(-1), disabled: !canShift(-1), icon: InspIcon.indentLess() },
                { label: "Увеличить отступ (Tab)", on: false, onChange: () => shift(1), disabled: !canShift(1), icon: InspIcon.indentMore() },
              ]}
            />
          </div>
        </Section>
        <SpacingSection text={[text]} theme={theme} />
        <ListSection text={[text]} theme={theme} />
        </div>
      </Body>
    </>
  );
}
