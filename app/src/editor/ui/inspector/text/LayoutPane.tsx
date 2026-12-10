// «Макет» как в Keynote: столбцы, текстовая вставка, автоподбор, отступы, границы и фон абзаца.
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { commonParagraphValue } from "../../../logic/textStyle";
import { formatContent, formatParagraph } from "../../../textFormat";
import { Captioned, Checkbox, NumberField, Row, Section } from "../../controls";
import { ParagraphBorderSection } from "./ParagraphBorderSection";

export function LayoutPane({ text, texts, theme, isText }: { text: TextContent; texts: readonly TextContent[]; theme: Theme; isText: boolean }) {
  const { insets } = text;
  const sameInsets = insets.top === insets.right && insets.right === insets.bottom && insets.bottom === insets.left;
  const first = commonParagraphValue(theme, texts, "firstLineIndent");
  const left = commonParagraphValue(theme, texts, "leftIndent");
  const right = commonParagraphValue(theme, texts, "rightIndent");

  return (
    <>
      <Section
        className="insp-section--columns"
        title="Столбцы"
        collapsible
        startCollapsed
        aside={<NumberField label="Колонки" value={text.columns} min={1} max={8} width={62} onCommit={(n) => formatContent({ columns: Math.round(n) })} />}
      >
        {text.columns > 1 ? (
          <Row label="Промежуток">
            <NumberField label="Промежуток между колонками" value={text.columnGap} min={0} max={200} suffix="пт" width={78} onCommit={(n) => formatContent({ columnGap: n })} />
          </Row>
        ) : null}
      </Section>
      <Section className="insp-section--inset">
        <Row label="Текстовая вставка">
          <NumberField
            label="Поля текста"
            value={sameInsets ? insets.top : "mixed"}
            min={0}
            max={400}
            suffix="пт"
            width={62}
            onCommit={(n) => formatContent({ insets: { top: n, right: n, bottom: n, left: n } })}
          />
        </Row>
      </Section>
      <Section className="insp-section--autofit">
        <Checkbox
          checked={text.autofit === "shrinkText"}
          onChange={(on) => formatContent({ autofit: on ? "shrinkText" : isText ? "growHeight" : "none" })}
        >
          Автоподбор размера текста
        </Checkbox>
      </Section>
      <Section title="Отступы" collapsible className="insp-section--indents">
        <div className="insp-grid insp-grid--three">
          <Captioned caption="Первый">
            <NumberField label="Отступ первой строки" value={first} min={-500} max={500} suffix="пт" width={74.5} onCommit={(n) => formatParagraph({ firstLineIndent: n })} />
          </Captioned>
          <Captioned caption="Слева">
            <NumberField label="Отступ слева" value={left} min={0} max={500} suffix="пт" width={74.5} onCommit={(n) => formatParagraph({ leftIndent: n })} />
          </Captioned>
          <Captioned caption="Справа">
            <NumberField label="Отступ справа" value={right} min={0} max={500} suffix="пт" width={74.5} onCommit={(n) => formatParagraph({ rightIndent: n })} />
          </Captioned>
        </div>
      </Section>
      <ParagraphBorderSection texts={texts} theme={theme} />
    </>
  );
}
