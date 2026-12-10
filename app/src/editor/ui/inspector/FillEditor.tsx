// Заливка, как в списке Keynote: вид заливки и ряды под ним — цвет, градиент,
// сложный градиент, картинка со способом заполнения, масштабом и наложением цвета.
// Общая для фона слайда, фигуры и текстового поля.
import { open } from "@tauri-apps/plugin-dialog";
import { notifyConversionNotes } from "../../conversionNotice";

import type { Fill } from "../../../bindings/Fill";
import type { GradientStop } from "../../../bindings/GradientStop";
import type { ImageFit } from "../../../bindings/ImageFit";
import { core } from "../../../core/api";
import { useDocument } from "../../../core/store";
import { IMAGE_EXTENSIONS } from "../../actions";
import { ColorWell, NumberField, Select, Slider } from "../controls";
import { AdvancedGradient, type AdvancedGradientFill } from "./AdvancedGradient";
import { GradientLine } from "./GradientLine";

export type FillKind = "none" | "solid" | "gradient" | "advancedGradient" | "image" | "advancedImage";

/** Пункты списка заливки, как у Keynote. */
export const ALL_FILL_KINDS: { value: FillKind; label: string; disabled?: boolean }[] = [
  { value: "none", label: "Нет" },
  { value: "solid", label: "Заливка цветом" },
  { value: "gradient", label: "Заливка градиентом" },
  { value: "advancedGradient", label: "Сложная заливка градиентом" },
  { value: "image", label: "Заливка изображением" },
  { value: "advancedImage", label: "Сложная заливка изображением" },
];

/** Где стоит заливка: у фигуры, текстового поля и ячейки ряды картинки другие, чем у фона слайда. */
export type FillPlace = "object" | "background";

/** Способы изображения в порядке меню Keynote; у объектов Keynote называет последние два короче. */
const FIT_OPTIONS: Record<FillPlace, { value: ImageFit; label: string }[]> = {
  background: [
    { value: "original", label: "Исходный размер" },
    { value: "stretch", label: "Растянуть" },
    { value: "tile", label: "Мозаика" },
    { value: "cover", label: "Масштабировать до заполнения" },
    { value: "contain", label: "Масштабировать по размеру" },
  ],
  object: [
    { value: "original", label: "Исходный размер" },
    { value: "stretch", label: "Растянуть" },
    { value: "tile", label: "Мозаика" },
    { value: "cover", label: "Заполнить" },
    { value: "contain", label: "Вместить" },
  ],
};

/** «Масштаб» действует только у «Исходного размера» и «Мозаики»: у фона его иначе нет, у объекта он серый. */
const hasScale = (fit: ImageFit) => fit === "original" || fit === "tile";

type ImageFill = Extract<Fill, { type: "image" }>;

/** Масштаб в процентах; 100% хранится как «нет масштаба». */
const withScale = (fill: ImageFill, percent: number): Fill => {
  const p = Math.min(400, Math.max(1, Math.round(percent)));
  const { scale: _old, ...rest } = fill;
  return p === 100 ? rest : { ...rest, scale: p / 100 };
};

/** Шкала ползунка «Масштаб» как у Keynote: 0–200 %, 100 % посередине; поле принимает и больше. */
const SCALE_SLIDER_MAX = 200;

/** Цвет поверх картинки у новой «Сложной заливки изображением». */
const DEFAULT_TINT = "#00000080";

/** Новый цвет наложения: из окна «Цвета» — со своей прозрачностью, из таблички — с прежней. */
const tintWithHex = (tint: string, hex: string) => (hex.length === 9 ? hex : hex.slice(0, 7) + (tint.length === 9 ? tint.slice(7) : ""));

/** Вид заливки для списка; незнакомое (несколько разных, динамический фон) — «mixed». */
export function fillKindOf(fill: Fill): FillKind | "mixed" {
  switch (fill.type) {
    case "none":
    case "solid":
      return fill.type;
    case "radialGradient":
      return "advancedGradient";
    case "linearGradient":
      return fill.stops.length > 2 || fill.stops.some((s) => s.midpoint !== undefined) ? "advancedGradient" : "gradient";
    case "image":
      return fill.tint ? "advancedImage" : "image";
    default:
      return "mixed";
  }
}

/** Адрес картинки документа для окна (протокол `mkmedia`). */
export function mediaUrl(media: string): string {
  const doc = useDocument.getState().doc ?? "";
  return `mkmedia://localhost/${encodeURIComponent(doc)}/${encodeURIComponent(media)}`;
}

/** Диалог выбора картинки; в документ она попадает как медиафайл. */
export async function pickImageFill(): Promise<ImageFill | null> {
  const doc = useDocument.getState().doc;
  if (!doc) return null;
  const path = await open({ multiple: false, directory: false, filters: [{ name: "Картинки", extensions: IMAGE_EXTENSIONS }] });
  if (typeof path !== "string") return null;
  try {
    const added = await core.addMedia(doc, path);
    notifyConversionNotes([added]);
    return { type: "image", media: added.media.id, fit: "cover" };
  } catch (e) {
    useDocument.setState({ error: `Не удалось загрузить картинку: ${String((e as { message?: string })?.message ?? e)}` });
    return null;
  }
}

/** Первый цвет заливки — от него строятся цвет и градиент нового вида. */
function baseColor(fill: Fill): string {
  if (fill.type === "solid") return fill.color;
  if (fill.type === "linearGradient" || fill.type === "radialGradient") return fill.stops[0]?.color ?? "#ffffff";
  return "#ffffff";
}

/** Сложный градиент на двух точках, как у Keynote: те же точки и маркер середины между ними. */
const withMidpoint = (stops: GradientStop[]): GradientStop[] => stops.map((s, i) => (i < stops.length - 1 ? { ...s, midpoint: s.midpoint ?? 0.5 } : s));

/** Заливка после выбора вида в списке; null — выбор картинки отменён. */
export async function fillForKind(fill: Fill, kind: FillKind): Promise<Fill | null> {
  if (kind === "none") return { type: "none" };
  if (kind === "solid") return { type: "solid", color: baseColor(fill) };
  if (kind === "image" || kind === "advancedImage") {
    const advanced = kind === "advancedImage";
    // Картинка уже есть — меняется только наложение цвета, как у Keynote.
    const image = fill.type === "image" ? fill : await pickImageFill();
    if (!image) return null;
    const { tint, ...plain } = image;
    return advanced ? { ...plain, tint: tint ?? DEFAULT_TINT } : plain;
  }
  if (fill.type === "linearGradient" || fill.type === "radialGradient") {
    if (kind === "advancedGradient") return fillKindOf(fill) === "advancedGradient" ? fill : { ...fill, stops: withMidpoint(fill.stops) };
    const ends = [fill.stops[0], fill.stops[fill.stops.length - 1]].map(({ midpoint: _, ...s }) => s);
    return fill.type === "radialGradient" ? { type: "linearGradient", angle: 90, stops: ends } : { ...fill, stops: ends };
  }
  const color = baseColor(fill);
  const plain: Fill = { type: "linearGradient", angle: 90, stops: [{ offset: 0, color }, { offset: 1, color: "#1f2a44" }] };
  return kind === "advancedGradient" ? { ...plain, stops: withMidpoint(plain.stops) } : plain;
}

/** Ряды под списком вида: что настраивается у выбранной заливки. */
export function FillDetails({ fill, label, onChange, place = "object" }: { fill: Fill; label: string; onChange: (f: Fill, final: boolean) => void; place?: FillPlace }) {
  const kind = fillKindOf(fill);
  if (fill.type === "solid")
    return (
      <div className="insp-line">
        <ColorWell label={`${label}: цвет`} panelTitle="Заливка цветом" value={fill.color} onChange={(c) => onChange({ type: "solid", color: c }, false)} />
      </div>
    );
  if ((fill.type === "linearGradient" || fill.type === "radialGradient") && kind === "advancedGradient")
    return (
      <div className="insp-line">
        <AdvancedGradient fill={fill as AdvancedGradientFill} label={label} onChange={onChange} />
      </div>
    );
  if (fill.type === "linearGradient")
    return (
      <div className="insp-line">
        <GradientLine fill={fill} label={label} onChange={onChange} />
      </div>
    );
  if (fill.type !== "image") return null;
  const tint = fill.tint;
  const scale = Math.round((fill.scale ?? 1) * 100);
  const object = place === "object";
  const choose = (
    <button
      className="push-btn bg-image__choose"
      onClick={() =>
        void pickImageFill().then(
          (image) => image && onChange({ ...image, fit: fill.fit, ...(fill.scale !== undefined ? { scale: fill.scale } : {}), ...(tint ? { tint } : {}) }, true),
        )
      }
    >
      Выбрать…
    </button>
  );
  const tintWell = tint ? <ColorWell label={`${label}: цвет поверх изображения`} value={tint} onChange={(c) => onChange({ ...fill, tint: tintWithHex(tint, c) }, false)} /> : null;
  const scaleControls = (disabled: boolean) => (
    <>
      <Slider label={`${label}: масштаб`} min={0} max={SCALE_SLIDER_MAX} value={Math.min(scale, SCALE_SLIDER_MAX)} disabled={disabled} onChange={(v, final) => onChange(withScale(fill, v), final)} />
      <NumberField label={`${label}: масштаб, %`} value={scale} min={1} max={400} step={1} suffix="%" width={64} disabled={disabled} onCommit={(v) => onChange(withScale(fill, v), true)} />
    </>
  );
  return (
    <>
      <div className="insp-line bg-image">
        {object ? (
          <span className="bg-image__well bg-image__well--framed" aria-label={`${label}: изображение`}>
            <span style={{ backgroundImage: `url(${mediaUrl(fill.media)})` }} />
          </span>
        ) : (
          <span className="bg-image__well" style={{ backgroundImage: `url(${mediaUrl(fill.media)})` }} aria-label={`${label}: изображение`} />
        )}
        <span className="bg-image__controls">
          <Select<ImageFit>
            label={`${label}: масштаб изображения`}
            width="100%"
            value={fill.fit}
            options={FIT_OPTIONS[place]}
            onChange={(fit) => {
              const { scale, ...rest } = fill;
              onChange(hasScale(fit) && scale !== undefined ? { ...rest, fit, scale } : { ...rest, fit }, true);
            }}
          />
          {object && tintWell ? (
            <span className="bg-image__choose-row">
              {choose}
              {tintWell}
            </span>
          ) : (
            choose
          )}
        </span>
      </div>
      {!object && tint ? (
        <div className="insp-line bg-scale">
          <span className="bg-scale__label">Наложение цвета</span>
          {tintWell}
          <NumberField
            label={`${label}: непрозрачность цвета`}
            value={Math.round((parseInt(tint.length === 9 ? tint.slice(7) : "ff", 16) / 255) * 100)}
            min={0}
            max={100}
            step={1}
            suffix="%"
            width={64}
            onCommit={(v) => onChange({ ...fill, tint: tint.slice(0, 7) + Math.round((Math.min(100, Math.max(0, v)) / 100) * 255).toString(16).padStart(2, "0") }, true)}
          />
        </div>
      ) : null}
      {object ? (
        <>
          <div className="insp-line bg-scale-title">Масштаб</div>
          <div className="insp-line bg-scale">{scaleControls(!hasScale(fill.fit))}</div>
        </>
      ) : hasScale(fill.fit) ? (
        <div className="insp-line bg-scale">
          <span className="bg-scale__label">Масштаб</span>
          {scaleControls(false)}
        </div>
      ) : null}
    </>
  );
}
