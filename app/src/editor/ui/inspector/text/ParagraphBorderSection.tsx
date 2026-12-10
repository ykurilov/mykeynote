// «Границы абзаца» и «Фон абзаца» вкладки «Макет», как в Keynote: тип, цвет и толщина линии,
// стороны (над, под, слева, справа и все четыре), «Сдвиг границы», «Закругленные углы».
import type { DashStyle } from "../../../../bindings/DashStyle";
import type { ParagraphBorder } from "../../../../bindings/ParagraphBorder";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { commonParagraphValue } from "../../../logic/textStyle";
import { formatParagraph } from "../../../textFormat";
import { Checkbox, ColorWell, NumberField, Row, Section, ToggleGroup } from "../../controls";
import { dashOptions } from "../linePictures";
import { PictureSelect, type PictureOption } from "../PictureSelect";

/** Как в Keynote при выборе типа линии: чёрная 1 пт над текстом, сдвиг 6 пт. */
export const DEFAULT_PARAGRAPH_BORDER: ParagraphBorder = {
  stroke: { color: "#000000ff", width: 1, dash: "solid" },
  top: true,
  bottom: false,
  left: false,
  right: false,
  offset: 6,
  rounded: false,
};

const NO_LINE: PictureOption<DashStyle | "none"> = { value: "none", label: "Нет", picture: <span className="line-picture line-picture--none">Нет</span> };
const LINE_OPTIONS: PictureOption<DashStyle | "none">[] = [NO_LINE, ...dashOptions];

type Side = "top" | "bottom" | "left" | "right";
const SIDES: { side: Side; label: string; d: string }[] = [
  { side: "top", label: "Линия над текстом", d: "M2 2.5h12" },
  { side: "bottom", label: "Линия под текстом", d: "M2 13.5h12" },
  { side: "left", label: "Линия слева от текста", d: "M2.5 2v12" },
  { side: "right", label: "Линия справа от текста", d: "M13.5 2v12" },
];

function SideIcon({ d }: { d?: string }) {
  return (
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden>
      <rect x="2.5" y="2.5" width="11" height="11" fill="none" stroke="currentColor" strokeOpacity="0.35" strokeDasharray="1 1.5" />
      <path d={d ?? "M2.5 2.5h11v11h-11z"} fill="none" stroke="currentColor" strokeWidth="1.5" />
    </svg>
  );
}

export function ParagraphBorderSection({ texts, theme }: { texts: readonly TextContent[]; theme: Theme }) {
  const common = commonParagraphValue(theme, texts, "border");
  const background = commonParagraphValue(theme, texts, "background");
  const border = common === "mixed" ? null : common;
  const set = (patch: Partial<ParagraphBorder>) => formatParagraph({ border: { ...(border ?? DEFAULT_PARAGRAPH_BORDER), ...patch } });
  const kind = common === "mixed" ? "mixed" : border ? border.stroke.dash : "none";
  const isBox = !!border && border.top && border.bottom && border.left && border.right;

  return (
    <Section title="Границы абзаца" collapsible className="insp-section--paragraph-border">
      <div className="insp-line insp-line--spread">
        <PictureSelect
          label="Тип обводки"
          width={96}
          value={kind === "mixed" ? "none" : kind}
          options={LINE_OPTIONS}
          onChange={(dash) =>
            dash === "none" ? formatParagraph({ border: undefined }) : set({ stroke: { ...(border ?? DEFAULT_PARAGRAPH_BORDER).stroke, dash } })
          }
        />
        {border ? (
          <>
            <ColorWell label="Цвет обводки" value={border.stroke.color} onChange={(color) => set({ stroke: { ...border.stroke, color } })} />
            <NumberField label="Толщина обводки" value={border.stroke.width} min={0} max={100} step={1} suffix="пт" width={72} onCommit={(width) => set({ stroke: { ...border.stroke, width } })} />
          </>
        ) : null}
      </div>
      {border ? (
        <>
          <div className="insp-line">
            <ToggleGroup
              label="Границы абзаца"
              items={[
                ...SIDES.map(({ side, label, d }) => ({
                  on: border[side],
                  label,
                  icon: <SideIcon d={d} />,
                  // Без сторон нет и границы, как у Keynote снятие последней — «Нет».
                  onChange: (on: boolean) => {
                    const next = { ...border, [side]: on };
                    if (!next.top && !next.bottom && !next.left && !next.right) formatParagraph({ border: undefined });
                    else set({ [side]: on, rounded: on ? border.rounded : false });
                  },
                })),
                { on: isBox, label: "Все границы", icon: <SideIcon />, disabled: isBox, onChange: () => set({ top: true, bottom: true, left: true, right: true }) },
              ]}
            />
          </div>
          <Row label="Сдвиг границы">
            <NumberField label="Сдвиг границы" value={border.offset} min={0} max={100} step={1} suffix="пт" width={72} onCommit={(offset) => set({ offset })} />
          </Row>
          <Checkbox checked={border.rounded} disabled={!isBox} onChange={(rounded) => set({ rounded })}>
            Закругленные углы
          </Checkbox>
        </>
      ) : null}
      <div className="insp-line insp-line--spread">
        <span className="insp-row__label">Фон абзаца</span>
        <ColorWell
          label="Фон абзаца"
          value={background === "mixed" ? "mixed" : (background ?? "#00000000")}
          onChange={(c) => formatParagraph({ background: c.toLowerCase().endsWith("00") && c.length === 9 ? undefined : c })}
        />
      </div>
    </Section>
  );
}
