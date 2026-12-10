// Шестерёнка «Шрифта»: окно «Дополнительные параметры текста», как у Keynote.
import type { Capitalization } from "../../../../bindings/Capitalization";
import type { Ligatures } from "../../../../bindings/Ligatures";
import type { TextContent } from "../../../../bindings/TextContent";
import type { TextOutline } from "../../../../bindings/TextOutline";
import type { TextScript } from "../../../../bindings/TextScript";
import type { TextShadow } from "../../../../bindings/TextShadow";
import type { Theme } from "../../../../bindings/Theme";
import { commonCharValue } from "../../../logic/textStyle";
import { formatChar } from "../../../textFormat";
import { shadowAngle, shadowDistance, shadowOpacity, withPolar, withShadowColor, withShadowOpacity } from "../../../logic/shadow";
import type { Shadow } from "../../../../bindings/Shadow";
import { Captioned, Checkbox, ColorWell, NumberField, Row, Select } from "../../controls";
import { AngleKnob } from "../AngleKnob";
import { dashOptions } from "../linePictures";
import { PictureSelect } from "../PictureSelect";

export const SCRIPT_OPTIONS: { value: TextScript; label: string }[] = [
  { value: "none", label: "По умолчанию" },
  { value: "superscript", label: "Надстрочная" },
  { value: "subscript", label: "Подстрочная" },
];

export const CAPS_OPTIONS: { value: Capitalization; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "allCaps", label: "Все прописные" },
  { value: "smallCaps", label: "Малые прописные" },
  { value: "titleCase", label: "Для заголовков (англ. формат)" },
  { value: "startCase", label: "Каждое слово с прописной" },
];

export const LIGATURE_OPTIONS: { value: Ligatures; label: string }[] = [
  { value: "default", label: "По умолчанию" },
  { value: "none", label: "Не применять" },
  { value: "all", label: "Использовать все" },
];

/** Контур и тень, которые ставит флажок Keynote, как Default в mk-model. */
export const DEFAULT_OUTLINE: TextOutline = { on: true, color: "#000000", width: 1, dash: "solid" };
const D = 5 * Math.SQRT1_2;
export const DEFAULT_TEXT_SHADOW: TextShadow = { on: true, color: "#000000", offsetX: Math.round(D * 1e6) / 1e6, offsetY: -Math.round(D * 1e6) / 1e6, blur: 1 };

/** Тень текста через помощники тени фигур (те же поля сдвига и цвета). */
const asShadow = (t: TextShadow) => ({ color: t.color, offsetX: t.offsetX, offsetY: t.offsetY, blur: t.blur }) as Shadow;
const fromShadow = (t: TextShadow, s: Shadow): TextShadow => ({ ...t, color: s.color, offsetX: s.offsetX, offsetY: s.offsetY });

/** Межзнаковый интервал Keynote — в процентах кегля; модель хранит пункты. */
export const spacingPercent = (pt: number, size: number) => (size > 0 ? Math.round((pt / size) * 1000) / 10 : 0);

export function TextOptions({ text, theme }: { text: TextContent | readonly TextContent[]; theme: Theme }) {
  const v = <K extends "fontSize" | "letterSpacing" | "baselineShift" | "capitalization" | "script" | "ligatures" | "outline" | "textShadow" | "highlight">(k: K) =>
    commonCharValue(theme, text, k);
  const size = v("fontSize");
  const sizeNow = size === "mixed" ? 0 : size;
  const spacing = v("letterSpacing");
  const outline = v("outline");
  const shadow = v("textShadow");
  const highlight = v("highlight");
  const ol = outline === "mixed" ? null : outline;
  const sh = shadow === "mixed" ? null : shadow;
  const olOn = outline === "mixed" ? "mixed" : ol!.on;
  const shOn = shadow === "mixed" ? "mixed" : sh!.on;
  const setOutline = (patch: Partial<TextOutline>) => formatChar({ outline: { ...(ol ?? DEFAULT_OUTLINE), on: true, ...patch } });
  const setShadow = (next: (s: TextShadow) => TextShadow) => formatChar({ textShadow: next({ ...(sh ?? DEFAULT_TEXT_SHADOW), on: true }) });
  return (
    <>
      <div className="text-options__title">Дополнительные параметры текста</div>
      <Row label="Межзнаковый интервал">
        <NumberField
          label="Межзнаковый интервал"
          value={spacing === "mixed" || size === "mixed" ? "mixed" : spacingPercent(spacing, sizeNow)}
          min={-50}
          max={500}
          suffix="%"
          width={72}
          onCommit={(pct) => formatChar({ letterSpacing: Math.round((pct / 100) * sizeNow * 1000) / 1000 })}
        />
      </Row>
      <Row label="Сдвиг базовой линии">
        <NumberField label="Сдвиг базовой линии" value={v("baselineShift")} min={-200} max={200} step={1} suffix="пт" width={72} onCommit={(s) => formatChar({ baselineShift: s })} />
      </Row>
      <div className="text-options__gap" />
      <div className="text-options__pick">
        <span className="insp-row__label">Базовая линия</span>
        <Select label="Базовая линия" width={217} value={v("script")} options={SCRIPT_OPTIONS} onChange={(s) => formatChar({ script: s })} />
      </div>
      <div className="text-options__pick">
        <span className="insp-row__label">Прописные</span>
        <Select label="Прописные" width={217} value={v("capitalization")} options={CAPS_OPTIONS} onChange={(c) => formatChar({ capitalization: c })} />
      </div>
      <div className="text-options__pick">
        <span className="insp-row__label">Лигатуры</span>
        <Select label="Лигатуры" width={217} value={v("ligatures")} options={LIGATURE_OPTIONS} onChange={(l) => formatChar({ ligatures: l })} />
      </div>
      <Checkbox checked={olOn} onChange={(on) => formatChar({ outline: { ...(ol ?? DEFAULT_OUTLINE), on } })}>
        Контурный
      </Checkbox>
      {olOn === true && ol ? (
        <div className="insp-line insp-line--spread text-options__outline">
          <PictureSelect label="Стиль контура" width={68} value={ol.dash} options={dashOptions} onChange={(dash) => setOutline({ dash })} />
          <ColorWell label="Цвет контура" value={ol.color} onChange={(color) => setOutline({ color })} />
          <NumberField label="Толщина контура" value={ol.width} min={0} max={100} step={1} suffix="пт" width={72} onCommit={(width) => setOutline({ width })} />
        </div>
      ) : null}
      <Checkbox checked={shOn} onChange={(on) => formatChar({ textShadow: { ...(sh ?? DEFAULT_TEXT_SHADOW), on } })}>
        С тенью
      </Checkbox>
      {shOn === true && sh ? (
        <>
          <div className="insp-grid insp-grid--three text-options__shadow">
            <Captioned caption="Размывание">
              <NumberField label="Размывание тени" value={sh.blur} min={0} max={100} suffix="пт" width={74} onCommit={(blur) => setShadow((s) => ({ ...s, blur }))} />
            </Captioned>
            <Captioned caption="Сдвиг">
              <NumberField label="Сдвиг тени" value={shadowDistance(asShadow(sh))} min={0} max={1000} suffix="пт" width={74} onCommit={(d) => setShadow((s) => fromShadow(s, withPolar(asShadow(s), shadowAngle(asShadow(s)), d)))} />
            </Captioned>
            <Captioned caption="Непрозрачность">
              <NumberField label="Непрозрачность тени" value={shadowOpacity(asShadow(sh))} min={0} max={100} suffix="%" width={74} onCommit={(p) => setShadow((s) => fromShadow(s, withShadowOpacity(asShadow(s), p)))} />
            </Captioned>
          </div>
          <div className="insp-line insp-line--spread text-options__angle">
            <span className="shadow-row__angle">
              <span className="insp-row__label">Угол:</span>
              <AngleKnob label="Угол тени" angle={shadowAngle(asShadow(sh))} onChange={(a) => setShadow((s) => fromShadow(s, withPolar(asShadow(s), a, shadowDistance(asShadow(s)))))} />
              <NumberField label="Угол тени, градусы" value={shadowAngle(asShadow(sh))} min={0} max={359} suffix="°" width={74} onCommit={(a) => setShadow((s) => fromShadow(s, withPolar(asShadow(s), a, shadowDistance(asShadow(s)))))} />
            </span>
            <ColorWell label="Цвет тени" value={sh.color} onChange={(c) => setShadow((s) => fromShadow(s, withShadowColor(asShadow(s), c)))} />
          </div>
        </>
      ) : null}
      <div className="insp-line insp-line--spread text-options__highlight">
        <span className="insp-row__label">Фон текста</span>
        <ColorWell label="Фон текста" value={highlight} onChange={(c) => formatChar({ highlight: c })} />
      </div>
    </>
  );
}
