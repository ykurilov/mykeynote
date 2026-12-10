// «Тень» во вкладке «Стиль», как у Keynote: вид тени, под ним ряды «Размывание», «Сдвиг»,
// «Непрозрачность» (подпись сверху, бегунок и поле), внизу «Угол:» с ручкой (у контактной —
// «Перспектива:») и цвет. У искривлённой вместо размывания — бегунок «Вогнутая — Выпуклая».
import type { Shadow } from "../../../bindings/Shadow";
import type { SlideObject } from "../../../bindings/SlideObject";
import {
  keynoteShadow,
  type ShadowKindName,
  shadowAngle,
  shadowDistance,
  shadowKindOf,
  shadowOpacity,
  withPolar,
  withShadowColor,
  withShadowOpacity,
} from "../../logic/shadow";
import { ColorWell, NumberField, Section, Select, Slider } from "../controls";
import { AngleKnob } from "./AngleKnob";
import { type Edit, PreviewWell } from "./common";

const KINDS: { value: ShadowKindName; label: string }[] = [
  { value: "none", label: "Нет тени" },
  { value: "drop", label: "Тень" },
  { value: "contact", label: "Контактная тень" },
  { value: "curved", label: "Искривленная тень" },
];

export function ShadowSection({ object, edit }: { object: SlideObject; edit: Edit }) {
  const s = object.shadow ?? undefined;
  const kind = shadowKindOf(s);
  const set = (f: (s: Shadow) => Shadow, final: boolean, field = "shadow") =>
    edit(field, (o) => ({ ...o, shadow: f(o.shadow ?? s!) }), final, "Тень");
  const polar = (angle: number, distance: number, final: boolean) => set((x) => withPolar(x, angle, distance), final);
  // Контактная тень лежит под объектом: «Сдвиг» — вниз от нижнего края, может уйти и вверх.
  const signed = kind === "contact" || kind === "curved";
  const distance = s ? (kind === "contact" ? s.offsetY : shadowDistance(s)) : 0;
  const setDistance = (v: number, final: boolean) =>
    kind === "contact" ? set((x) => ({ ...x, offsetX: 0, offsetY: v }), final) : polar(s ? shadowAngle(s) : 270, v, final);
  return (
    <Section
      className="insp-section--look insp-section--shadow"
      title="Тень"
      collapsible
      aside={s ? <PreviewWell kind="value"><span className={`preview-well__shadow preview-well__shadow--${kind}`} /></PreviewWell> : <PreviewWell kind="none" />}
    >
      <div className="insp-line">
        <Select
          label="Тень"
          width="100%"
          value={kind}
          options={KINDS}
          onChange={(v) => edit("shadow", (o) => ({ ...o, shadow: v === "none" ? undefined : keynoteShadow(v) }), true, "Тень")}
        />
      </div>
      {s && kind === "curved" ? (
        <>
          <div className="shadow-row__ends">
            <span>Вогнутая</span>
            <span>Выпуклая</span>
          </div>
          <div className="insp-line shadow-row__curve">
            <Slider
              label="Кривая тени"
              centered
              min={-100}
              max={100}
              value={Math.round((s.kind?.type === "curved" ? s.kind.curve : 0) * 100)}
              onChange={(v, final) => set((x) => ({ ...x, kind: { type: "curved", curve: v / 100 } }), final)}
            />
          </div>
        </>
      ) : null}
      {s && kind !== "curved" ? (
        <SliderRow caption="Размывание" label="Размывание тени" value={s.blur} max={100} suffix="пт" onChange={(v, final) => set((x) => ({ ...x, blur: v }), final)} />
      ) : null}
      {s ? (
        <SliderRow
          caption="Сдвиг"
          label="Сдвиг тени"
          value={distance}
          min={signed ? -50 : 0}
          max={signed ? 50 : 100}
          centered={signed}
          suffix="пт"
          onChange={setDistance}
        />
      ) : null}
      {s ? <SliderRow caption="Непрозрачность" label="Непрозрачность тени" value={shadowOpacity(s)} max={100} suffix="%" onChange={(v, final) => set((x) => withShadowOpacity(x, v), final)} /> : null}
      {s ? (
        <div className="insp-line insp-line--spread shadow-row__bottom">
          {kind === "contact" ? (
            <span className="shadow-row__angle">
              <span className="insp-row__label">Перспектива:</span>
              <NumberField
                label="Перспектива тени"
                value={s.kind?.type === "contact" ? s.kind.perspective : 10}
                min={0}
                max={90}
                suffix="°"
                width={62}
                onCommit={(v) => set((x) => ({ ...x, kind: { type: "contact", perspective: v } }), true)}
              />
            </span>
          ) : (
            <span className="shadow-row__angle">
              <span className="insp-row__label">Угол:</span>
              <AngleKnob label="Угол тени" angle={shadowAngle(s)} onChange={(a) => polar(a, shadowDistance(s), true)} />
              <NumberField label="Угол тени, градусы" value={shadowAngle(s)} min={0} max={359} suffix="°" width={62} onCommit={(a) => polar(a, shadowDistance(s), true)} />
            </span>
          )}
          <ColorWell label="Цвет тени" value={s.color} onChange={(col) => set((x) => withShadowColor(x, col), false, "shadowColor")} />
        </div>
      ) : null}
    </Section>
  );
}

/** Ряд Keynote: подпись сверху, ниже бегунок и поле с единицей. */
function SliderRow({
  caption,
  label,
  value,
  min = 0,
  max,
  centered,
  suffix,
  onChange,
}: {
  caption: string;
  label: string;
  value: number;
  min?: number;
  max: number;
  centered?: boolean;
  suffix: string;
  onChange: (v: number, final: boolean) => void;
}) {
  const shown = Math.round(value * 10) / 10;
  return (
    <div className="shadow-row">
      <div className="shadow-row__caption">{caption}</div>
      <div className="insp-line insp-line--spread">
        <Slider label={label} value={Math.min(max, Math.max(min, shown))} min={min} max={max} centered={centered} onChange={onChange} />
        <NumberField label={`${label}, ${suffix}`} value={shown} min={centered ? -1000 : min} max={suffix === "%" ? 100 : 1000} suffix={suffix} width={64} onCommit={(v) => onChange(v, true)} />
      </div>
    </div>
  );
}
