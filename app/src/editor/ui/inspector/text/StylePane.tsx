// «Стиль»: карточка стиля абзаца, шрифт, выравнивание, интервалы, списки, буквица.
import type { SlideObject } from "../../../../bindings/SlideObject";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { useEditor } from "../../../editorState";
import { canShiftLevels, commonParagraphValue } from "../../../logic/textStyle";
import { firstParagraphDirection } from "../../../logic/textDirection";
import { cachedTextDirection, useTextDirectionsVersion } from "../../../logic/textDirections";
import { formatContent, formatParagraph, reverseTextDirection, shiftLevel } from "../../../textFormat";
import { useRightToLeftLanguages } from "../../../../core/writingDirection";
import { Section, Segmented, ToggleGroup } from "../../controls";
import { InspIcon } from "../../Icons";
import { CellWrapCheckbox } from "./CellWrapCheckbox";
import { DropCapSection } from "./DropCapSection";
import { dropCapShown } from "./dropCapShown";
import { FontSection } from "./FontSection";
import { ListSection } from "./ListSection";
import { SpacingSection } from "./SpacingSection";

export function StylePane({ text, texts, theme, objects }: { text: TextContent; texts: readonly TextContent[]; theme: Theme; objects: SlideObject[] }) {
  const editing = useEditor((s) => s.editing);
  const align = commonParagraphValue(theme, texts, "align");
  // Как в Keynote: в «Тексте» таблицы нет списков и буквицы, отступ абзаца — только при вводе.
  const table = objects.length > 0 && objects.every((o) => o.content.type === "table");
  const canShift = (delta: number) => (editing ? true : !table && canShiftLevels(texts, delta, theme));
  // Как у Keynote: кнопка есть, только когда среди языков системы есть язык справа налево.
  const rightToLeft = useRightToLeftLanguages();
  // Как у Keynote: у абзаца справа налево кнопки отступа меняются ролями — стрелка влево
  // увеличивает отступ (он идёт от правого края), вправо — уменьшает. Роли — по первому абзацу,
  // подсказки остаются по месту кнопки (knS2-mix-he: левая — «Уменьшить отступ»), а имя для чтения
  // с экрана говорит, что кнопка делает.
  useTextDirectionsVersion();
  const rightToLeftParagraph = firstParagraphDirection(texts, theme, (t) => cachedTextDirection(t) ?? "ltr") === "rtl";
  const indentButton = (delta: number, label: string) => ({
    label,
    ariaLabel: delta > 0 ? "Увеличить отступ (Tab)" : "Уменьшить отступ (⇧Tab)",
    on: false,
    disabled: !canShift(delta),
    onChange: () => shiftLevel(delta),
  });
  return (
    <>
      <FontSection text={texts} theme={theme} objects={objects} />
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
              { ...indentButton(rightToLeftParagraph ? 1 : -1, "Уменьшить отступ (⇧Tab)"), icon: InspIcon.indentLess() },
              { ...indentButton(rightToLeftParagraph ? -1 : 1, "Увеличить отступ (Tab)"), icon: InspIcon.indentMore() },
            ]}
          />
          {rightToLeft && !table ? (
            <ToggleGroup
              label="Направление абзаца"
              items={[{ label: "Изменить направление текста.", on: false, onChange: () => reverseTextDirection(), icon: InspIcon.paragraphDirection() }]}
            />
          ) : null}
        </div>
        <div className="insp-line">
          <Segmented
            wide
            label="Вертикальное выравнивание"
            value={text.verticalAlign}
            onChange={(a) => formatContent({ verticalAlign: a })}
            options={[
              { value: "top", label: "Сверху", icon: InspIcon.vTop() },
              { value: "middle", label: "Посередине", icon: InspIcon.vMiddle() },
              { value: "bottom", label: "Снизу", icon: InspIcon.vBottom() },
            ]}
          />
        </div>
        {table && objects.length === 1 ? <CellWrapCheckbox object={objects[0]} /> : null}
      </Section>
      <SpacingSection text={texts} theme={theme} />
      {table ? null : <ListSection text={texts} theme={theme} />}
      {dropCapShown(objects) ? <DropCapSection text={text} theme={theme} /> : null}
    </>
  );
}
