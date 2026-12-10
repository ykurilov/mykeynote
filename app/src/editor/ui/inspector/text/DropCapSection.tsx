// «Буквица» как в Keynote: флажок и справа кнопка с образцом. Кнопка открывает
// варианты высоты буквы в строках; выбор сразу включает буквицу.
import { useState } from "react";

import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { commonParagraphValue } from "../../../logic/textStyle";
import { formatParagraph } from "../../../textFormat";
import { Checkbox, Section } from "../../controls";
import { InspIcon } from "../../Icons";
import { Popover } from "../../Popover";

const DEFAULT_LINES = 3;
const LINE_CHOICES = [2, 3, 4, 5];

/** Образец буквицы: крупная «А» и строки текста справа и снизу. */
function dropCapSample(lines: number) {
  const rows = Math.max(lines, 2) + 1;
  return (
    <svg width="34" height="22" viewBox="0 0 34 22" aria-hidden="true">
      <text x="0" y={Math.min(4 + lines * 4, 16)} fontSize={Math.min(6 + lines * 4, 16)} fontFamily="-apple-system, sans-serif" fill="currentColor">
        A
      </text>
      {Array.from({ length: rows }, (_, i) => (
        <rect key={i} x={i < lines ? 13 : 0} y={2 + i * (18 / rows)} width={i < lines ? 21 : 34} height="1.6" rx="0.8" fill="currentColor" opacity="0.55" />
      ))}
    </svg>
  );
}

export function DropCapSection({ text, theme }: { text: TextContent; theme: Theme }) {
  const [open, setOpen] = useState(false);
  const lines = commonParagraphValue(theme, text, "dropCapLines");
  const shown = lines === "mixed" || lines === 0 ? DEFAULT_LINES : lines;
  return (
    <Section>
      <div className="insp-row drop-cap">
        <Checkbox checked={lines === "mixed" ? "mixed" : lines > 0} onChange={(on) => formatParagraph({ dropCapLines: on ? DEFAULT_LINES : 0 })}>
          Буквица
        </Checkbox>
        <span className="gear-anchor">
          <button
            className="drop-cap__preset"
            title="Набор параметров буквицы"
            aria-label="Набор параметров буквицы"
            aria-expanded={open}
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => setOpen(!open)}
          >
            {dropCapSample(shown)}
            {InspIcon.chevronDown()}
          </button>
          {open ? (
            <Popover onClose={() => setOpen(false)} align="right" className="drop-cap__menu">
              {LINE_CHOICES.map((n) => (
                <button
                  key={n}
                  className="drop-cap__choice"
                  aria-label={`Буквица на ${n} строки`}
                  aria-pressed={lines === n}
                  onMouseDown={(e) => e.preventDefault()}
                  onClick={() => {
                    formatParagraph({ dropCapLines: n });
                    setOpen(false);
                  }}
                >
                  {dropCapSample(n)}
                  <span>{n} строки</span>
                </button>
              ))}
            </Popover>
          ) : null}
        </span>
      </div>
    </Section>
  );
}
