// «Пункты и списки»: тип, символ и его цвет, вид и начало нумерации, отступ маркера и текста.
import type { Bullet } from "../../../../bindings/Bullet";
import type { ListNumberFormat } from "../../../../bindings/ListNumberFormat";
import { defaultNumberIndent, NUMBER_FORMATS, numberedBullet, numberLabel, numberText, parseNumberText, type NumberedBullet } from "../../../logic/listNumbering";
import type { TextContent } from "../../../../bindings/TextContent";
import type { Theme } from "../../../../bindings/Theme";
import { commonBulletColor, commonCharValue, commonParagraphValue, defaultTextIndent } from "../../../logic/textStyle";
import { formatParagraph } from "../../../textFormat";
import { shownListStyleOf } from "../../../logic/listStyleEdits";
import { resolveParagraphStyle } from "../../../logic/textStyle";
import type { ParagraphStyle } from "../../../../bindings/ParagraphStyle";
import { ListStylePicker } from "./ListStylePicker";
import { BulletPicturePicker } from "./BulletPicturePicker";
import { BULLET_GALLERY, BULLET_PICTURE_DEFAULT_SIZE } from "../../../logic/bulletPictures";
import { pickBulletPictureFile } from "../../../actions";
import { Captioned, Checkbox, ColorWell, ComboField, NumberField, Radio, Section, Select } from "../../controls";

const BULLET_CHARS = ["•", "◦", "▪", "▸", "–", "✓", "★"];

/** Пункт меню «Тип пункта» у Keynote: четыре первых номера, «1. 2. 3. 4.», «(a) (b) (c) (d)». */
const formatKey = (f: ListNumberFormat) => `${f.kind}-${f.wrap}`;
const FORMAT_OPTIONS = NUMBER_FORMATS.map((f) => ({ value: formatKey(f), label: [1, 2, 3, 4].map((n) => numberLabel(f, n)).join(" ") }));

export function ListSection({ text, theme }: { text: TextContent | readonly TextContent[]; theme: Theme }) {
  const bullet = commonParagraphValue(theme, text, "bullet");
  const kind = bullet === "mixed" ? "mixed" : bullet.type;
  const bulletIndent = commonParagraphValue(theme, text, "bulletIndent");
  const textIndent = commonParagraphValue(theme, text, "textIndent");
  const bulletSize = commonParagraphValue(theme, text, "bulletSize");
  const bulletShift = commonParagraphValue(theme, text, "bulletShift");
  const size = commonCharValue(theme, text, "fontSize");
  const defaultText = Math.round(defaultTextIndent(typeof size === "number" ? size : 24));
  const chars = bullet !== "mixed" && bullet.type === "char" && !BULLET_CHARS.includes(bullet.char) ? [bullet.char, ...BULLET_CHARS] : BULLET_CHARS;
  const texts = Array.isArray(text) ? (text as readonly TextContent[]) : [text as TextContent];
  const shownAll = texts.map((t) => shownListStyleOf(theme, t));
  const shown = shownAll.every((v) => JSON.stringify(v) === JSON.stringify(shownAll[0])) ? (shownAll[0] ?? null) : "mixed";
  // Как у Keynote: правка списка у текста без своего стиля оставляет показанное имя со «*» («Нет*»).
  const unnamed = texts.some((t) => resolveParagraphStyle(theme, t, t.body.paragraphs[0]?.style).listStyle == null);
  const formatList = (patch: ParagraphStyle) =>
    formatParagraph(unnamed && shown !== "mixed" && shown ? { ...patch, listStyle: shown.name } : patch);
  const set = (b: Bullet) => formatList({ bullet: b });

  // Как у Keynote: «Пункты‑картинки» берут первую картинку галереи и «Размер» 80 %.
  const choose = (k: string) =>
    k === "image"
      ? formatList({ bullet: { type: "image", picture: BULLET_GALLERY[0] }, bulletSize: BULLET_PICTURE_DEFAULT_SIZE })
      : set(k === "none" ? { type: "none" } : k === "char" ? { type: "char", char: "•" } : numberedBullet());
  const picture = bullet === "mixed" ? "mixed" : bullet.type === "image" ? bullet.picture : null;
  const numbered = bullet !== "mixed" && bullet.type === "numbered" ? bullet : null;
  const setNumbered = (patch: Partial<NumberedBullet>) => numbered && set({ ...numbered, ...patch });

  return (
    <Section
      title="Пункты и списки"
      className="insp-section--list"
      collapsible
      aside={<ListStylePicker theme={theme} shown={shown} />}
    >
      <div className="insp-line">
        <Select
          label="Вид пунктов"
          width="100%"
          value={kind}
          onChange={choose}
          options={[
            { value: "none", label: "Без пунктов" },
            { value: "char", label: "Текстовые пункты" },
            { value: "image", label: "Пункты‑картинки" },
            { value: "numbered", label: "Цифры" },
          ]}
        />
      </div>
      <div className="insp-line insp-line--indent">
        <span className="insp-row__label">Отступ:</span>
        <Captioned caption={kind === "numbered" ? "Число" : "Пункт"}>
          <NumberField label="Отступ маркера" value={bulletIndent === "mixed" ? "mixed" : (bulletIndent ?? 0)} min={0} max={500} suffix="пт" width={78} onCommit={(n) => formatList({ bulletIndent: n })} />
        </Captioned>
        <Captioned caption="Текст">
          <NumberField label="Отступ текста" value={textIndent === "mixed" ? "mixed" : (textIndent ?? (kind === "none" ? 0 : defaultText))} min={0} max={500} suffix="пт" width={78} onCommit={(n) => formatList({ textIndent: n })} />
        </Captioned>
      </div>
      {kind === "char" && bullet !== "mixed" && bullet.type === "char" ? (
        <div className="insp-line insp-line--indent insp-line--bullet-char">
          <span className="insp-row__label">Пункт:</span>
          <ComboField label="Тип пункта" width={78} value={bullet.char} options={chars} onCommit={(c) => set({ type: "char", char: c })} />
          {/* Как у Keynote: цвет пунктов справа от символа; пока свой не задан — цвет текста. */}
          <ColorWell label="Цвет пункта" value={commonBulletColor(theme, text)} onChange={(c) => formatList({ bulletColor: c })} />
        </div>
      ) : null}
      {picture ? (
        <div className="insp-line insp-line--indent">
          <span className="insp-row__label">Текущее изображение:</span>
          <BulletPicturePicker
            picture={picture}
            onPick={(p) => set({ type: "image", picture: p })}
            onCustom={() => void pickBulletPictureFile().then((media) => media && set({ type: "image", picture: { kind: "custom", media } }))}
          />
        </div>
      ) : null}
      {kind === "char" || kind === "image" ? (
        <div className="insp-line insp-line--indent insp-line--bullet-size">
          <Captioned caption="Размер">
            <NumberField label="Размер пункта" value={bulletSize === "mixed" ? "mixed" : Math.round(bulletSize * 100)} min={10} max={400} suffix="%" width={78} onCommit={(n) => formatList({ bulletSize: n / 100 })} />
          </Captioned>
          <Captioned caption="Выровнять">
            <span className="insp-bullet-shift">
              {/* Серая стрелка ↕ слева от поля, как у Keynote: 7×13 pt, залитые наконечники и тонкий стержень. */}
              <svg width="7" height="13" viewBox="0 0 7 13" aria-hidden fill="currentColor"><path d="M3.5 0 7 4H0zM0 9h7l-3.5 4zM2.9 3.5h1.2v6H2.9z" /></svg>
              <NumberField label="Выровнять пункт" value={bulletShift === "mixed" ? "mixed" : bulletShift} min={-1000} max={1000} suffix="пт" width={68} onCommit={(n) => formatList({ bulletShift: n })} />
            </span>
          </Captioned>
        </div>
      ) : null}
      {numbered ? (
        <>
          {/* «Цифры» Keynote: «Номер:» — размер и цвет, затем вид номера, многоуровневость и начало. */}
          <div className="insp-line insp-line--indent">
            <span className="insp-row__label">Номер:</span>
            <Captioned caption="Размер">
              <NumberField label="Размер номера" value={bulletSize === "mixed" ? "mixed" : Math.round(bulletSize * 100)} min={10} max={400} suffix="%" width={78} onCommit={(n) => formatList({ bulletSize: n / 100 })} />
            </Captioned>
            <ColorWell label="Цвет номера" value={commonBulletColor(theme, text)} onChange={(c) => formatList({ bulletColor: c })} />
          </div>
          <div className="insp-line">
            <Select
              label="Тип пункта"
              width="100%"
              value={formatKey(numbered.format)}
              onChange={(k) => {
                const format = NUMBER_FORMATS.find((f) => formatKey(f) === k);
                if (!format) return;
                // Как у Keynote: у римских цифр «Число» по умолчанию 36 пт, у остальных 0 — своё значение остаётся.
                const own = bulletIndent === "mixed" || (bulletIndent != null && bulletIndent !== defaultNumberIndent(numbered.format));
                const next = defaultNumberIndent(format);
                formatList(own || next === (bulletIndent ?? 0) ? { bullet: { ...numbered, format } } : { bullet: { ...numbered, format }, bulletIndent: next });
              }}
              options={FORMAT_OPTIONS}
            />
          </div>
          <Checkbox checked={numbered.tiered} onChange={(v) => setNumbered({ tiered: v })}>
            Многоуровневая нумерация
          </Checkbox>
          <Radio checked={!numbered.restart} onChange={() => setNumbered({ restart: false })}>
            Продолжать с предыдущей
          </Radio>
          <Radio
            checked={numbered.restart}
            onChange={() => setNumbered({ restart: true })}
            after={<NumberField
                label="Начальный номер"
                value={numbered.start}
                min={0}
                max={9999}
                width={64}
                disabled={!numbered.restart}
                shownAs={(n) => numberText(numbered.format.kind, n)}
                readAs={(raw) => parseNumberText(numbered.format.kind, raw)}
                onCommit={(n) => setNumbered({ start: Math.round(n) })}
              />}
          >
            Начать с:
          </Radio>
        </>
      ) : null}
    </Section>
  );
}
