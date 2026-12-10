// «Интервалы»: Строки / Ровно / Не менее со значением, до и после абзаца.
import { useRef } from "react";
import type { LineSpacingRule } from "../../../../bindings/LineSpacingRule";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { editorApi } from "../../../editorApi";
import { paragraphLineQuery } from "../../../logic/paragraphLayout";
import { commonCharValue, commonParagraphValue } from "../../../logic/textStyle";
import { formatParagraph } from "../../../textFormat";
import { NumberField, Row, Section, Select } from "../../controls";

const RULES: { value: LineSpacingRule; label: string }[] = [
  { value: "multiple", label: "Строки" },
  { value: "exactly", label: "Ровно" },
  { value: "atLeast", label: "Не менее" },
];

export function SpacingSection({ text, theme }: { text: TextContent | readonly TextContent[]; theme: Theme }) {
  const rule = commonParagraphValue(theme, text, "lineSpacingRule");
  const lineSpacing = commonParagraphValue(theme, text, "lineSpacing");
  const before = commonParagraphValue(theme, text, "spaceBefore");
  const after = commonParagraphValue(theme, text, "spaceAfter");
  const size = commonCharValue(theme, text, "fontSize");

  // Текст, к которому относится инспектор сейчас: ответ ядра приходит позже, выбор мог смениться.
  const current = useRef(text);
  current.current = text;
  const changeRule = async (next: LineSpacingRule) => {
    if (lineSpacing === "mixed" || rule === "mixed") return formatParagraph({ lineSpacingRule: next });
    // Значение пересчитывается, чтобы строки не прыгали: высота строки при новом правиле — та же,
    // что сейчас. Строки шрифта и обратный пересчёт в «Строки ×N» — у ядра, как на слайде.
    const asked = text;
    const content = Array.isArray(asked) ? asked[0] : (asked as TextContent);
    const p = content?.body.paragraphs[0] ?? { runs: [], style: {}, level: 0 };
    const query = paragraphLineQuery(theme, content, p);
    if (typeof size === "number") query.style.fontSize = size;
    const [lines] = await editorApi.lineBoxes([{ ...query, rule, value: lineSpacing }]).catch(() => []);
    // Пока ждали ядро, выбор сменился: правило выбирали для прежнего текста — новый не трогаем.
    if (current.current !== asked) return;
    if (!lines) return formatParagraph({ lineSpacingRule: next });
    const value = next === "multiple" ? lines.multiple : lines.next.height;
    formatParagraph({ lineSpacingRule: next, lineSpacing: Math.round(value * 100) / 100 });
  };

  return (
    <Section title="Интервалы" collapsible className="insp-section--spacing">
      <div className="insp-line insp-line--ends">
        <Select label="Правило межстрочного интервала" width={97} value={rule} options={RULES} onChange={changeRule} />
        <NumberField
          label="Межстрочный интервал"
          value={lineSpacing}
          min={rule === "multiple" ? 0.5 : 1}
          max={rule === "multiple" ? 10 : 2000}
          step={rule === "multiple" ? 0.1 : 1}
          suffix={rule === "multiple" || rule === "mixed" ? undefined : "пт"}
          width={64}
          onCommit={(s) => formatParagraph({ lineSpacing: s })}
        />
      </div>
      <Row label="Перед абзацем">
        <NumberField label="Перед абзацем" value={before} min={0} max={500} suffix="пт" width={64} onCommit={(s) => formatParagraph({ spaceBefore: s })} />
      </Row>
      <Row label="После абзаца">
        <NumberField label="После абзаца" value={after} min={0} max={500} suffix="пт" width={64} onCommit={(s) => formatParagraph({ spaceAfter: s })} />
      </Row>
    </Section>
  );
}
