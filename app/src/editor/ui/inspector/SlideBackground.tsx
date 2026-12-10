// Раздел «Фон» панели «Слайд»: вид заливки, цвета, градиент, изображение.
import type { Fill } from "../../../bindings/Fill";
import type { Slide } from "../../../bindings/Slide";
import type { Presentation } from "../../../bindings/Presentation";
import { execute, seal } from "../../actions";

import { Section, Segmented, Select } from "../controls";
import { ALL_FILL_KINDS, FillDetails, fillForKind, fillKindOf, mediaUrl, type FillKind } from "./FillEditor";
import { DynamicBackground, firstDynamicBackground } from "./DynamicBackground";

export type BackgroundKind = FillKind;

/** Образец «Текущая заливка»: цвет, градиент или серый квадрат вместо картинки; «Нет» — белый с красной чертой. */
function FillPreview({ bg, themeColor }: { bg: Fill | undefined; themeColor: string }) {
  let style: React.CSSProperties;
  let cls = "fill-preview";
  if (!bg) style = { background: themeColor };
  else if (bg.type === "solid") style = { background: bg.color };
  else if (bg.type === "linearGradient") {
    const stops = bg.stops.map((s) => `${s.color} ${Math.round(s.offset * 100)}%`).join(", ");
    style = { background: `linear-gradient(${bg.angle + 90}deg, ${stops})` };
  } else if (bg.type === "radialGradient") {
    style = { background: `radial-gradient(farthest-corner, ${bg.stops.map((s) => `${s.color} ${Math.round(s.offset * 100)}%`).join(", ")})` };
  } else if (bg.type === "image") {
    const tint = bg.tint ? `linear-gradient(${bg.tint}, ${bg.tint}), ` : "";
    style = { background: `${tint}center / cover no-repeat url(${mediaUrl(bg.media)}), #8a8a8a` };
  }
  else {
    style = {};
    cls += " fill-preview--none";
  }
  return <span className={cls} style={style} aria-label="Текущая заливка" />;
}

export function SlideBackground({ presentation, slide }: { presentation: Presentation; slide: Slide }) {
  const bg = slide.background;
  const setBackground = (f: Fill | undefined, final = true) =>
    void execute(
      f ? { type: "setSlideBackground", slide: slide.id, background: f } : { type: "setSlideBackground", slide: slide.id },
      `bg:${slide.id}`,
    ).then(() => (final ? seal() : undefined));

  /** Фон без своей заливки — цвет темы; Keynote показывает его как «Заливка цветом». */
  const shown: Fill = bg && bg.type !== "dynamic" ? bg : { type: "solid", color: presentation.theme.palette.background };
  const changeKind = async (kind: BackgroundKind) => {
    const next = await fillForKind(shown, kind);
    if (next) setBackground(next);
  };

  /** «Динамический» ставит первый образец; «Стандартный» — снова фон темы. */
  const changeStandard = async (dynamic: boolean) => {
    if (dynamic === (bg?.type === "dynamic")) return;
    if (!dynamic) return setBackground(undefined);
    const first = await firstDynamicBackground();
    if (first) setBackground(first);
  };

  return (
    <Section title="Фон" className="slide-bg">
      <Segmented
        wide
        plain
        label="Тип фона"
        value={bg?.type === "dynamic" ? "dynamic" : "standard"}
        options={[
          { value: "standard", label: "Стандартный" },
          { value: "dynamic", label: "Динамический" },
        ]}
        onChange={(v) => void changeStandard(v === "dynamic")}
      />
      {bg?.type === "dynamic" ? <DynamicBackground fill={bg} onChange={setBackground} /> : null}
      {bg?.type === "dynamic" ? null : (
        <>
      <div className="insp-row fill-current">
        <span className="insp-row__label">Текущая заливка</span>
        <FillPreview bg={bg} themeColor={presentation.theme.palette.background} />
      </div>
      <div className="insp-line slide-bg__kind">
        <Select<BackgroundKind> label="Фон слайда" width="100%" value={fillKindOf(shown)} options={ALL_FILL_KINDS} onChange={(k) => void changeKind(k)} />
      </div>
      <FillDetails fill={shown} label="Фон" place="background" onChange={(f, final) => setBackground(f, final)} />
        </>
      )}
    </Section>
  );
}
