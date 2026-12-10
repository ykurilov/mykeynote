// Общие части инспектора: шапки, тело, меню, выбор, заливка.
import { type MouseEvent, type ReactNode } from "react";
import type { Fill } from "../../../bindings/Fill";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { Stroke } from "../../../bindings/Stroke";
import { useDocument } from "../../../core/store";
import { useEditor } from "../../editorState";
import { allObjects } from "../../logic/arrange";
import { Select } from "../controls";
import { ALL_FILL_KINDS, FillDetails, fillForKind, fillKindOf, mediaUrl, type FillKind } from "./FillEditor";
import { popupMenu, type MenuEntry } from "../Popover";
import { docColorCss } from "../../logic/docColor";
import { gradientCssStops } from "../../logic/gradientStops";

// ---------- Общие части

/** Шапка с серым заголовком по центру («Слайд», «Переходы»). */
export function Heading({ children }: { children: ReactNode }) {
  return (
    <div className="insp-header">
      <h2 className="insp-header__title">{children}</h2>
    </div>
  );
}

/** Шапка с вкладками: выбранная — синяя «пилюля». `fit` — ширина вкладок по
 *  тексту (длинное название не влезает в равную долю: «Изображение»). */
export function Tabs<T extends string>({
  tabs,
  value,
  onChange,
  fit,
}: {
  tabs: readonly (readonly [T, string])[];
  value: T;
  fit?: boolean;
  onChange: (t: T) => void;
}) {
  const at = tabs.findIndex(([t]) => t === value);
  return (
    <div className={`insp-header insp-header--tabs ${fit ? "insp-header--fit" : ""}`} role="tablist">
      {tabs.map(([t, label], i) => (
        <button
          key={t}
          role="tab"
          aria-selected={t === value}
          className={`insp-tab ${t === value ? "insp-tab--on" : ""} ${i > 0 && i !== at && i - 1 !== at ? "insp-tab--divided" : ""}`}
          onMouseDown={(e) => e.preventDefault()}
          onClick={() => onChange(t)}
        >
          <span className="insp-tab__pill">{label}</span>
        </button>
      ))}
    </div>
  );
}

export function Body({
  children,
  footer,
}: {
  children: ReactNode;
  footer?: ReactNode;
}) {
  return (
    <div className="inspector__body">
      <div className="inspector__content">{children}</div>
      {footer}
    </div>
  );
}

/** Меню под элементом, как выпадающие списки Keynote. */
export const menuBelow = (e: MouseEvent<HTMLElement>, items: MenuEntry[]) => {
  const r = e.currentTarget.getBoundingClientRect();
  void popupMenu(items, r.left, r.bottom + 4);
};

export function useSelection() {
  const { presentation, currentSlide } = useDocument();
  const selectedIds = useEditor((s) => s.selectedObjects);
  const slide = presentation?.slides.find((s) => s.id === currentSlide) ?? null;
  const objects =
    allObjects(slide?.objects ?? []).filter((o) => selectedIds.includes(o.id));
  return { presentation, slide, objects };
}

export const keyFor = (objects: SlideObject[], field: string) =>
  `${field}:${objects.map((o) => o.id).join(",")}`;

/** Образец справа от заголовка раздела («Заливка», «Обрамление», «Тень»):
 *  белая плашка; «нет» — красная диагональ, несколько разных — три точки. */
export function PreviewWell({ kind, background, children }: { kind: "none" | "mixed" | "value"; background?: string; children?: ReactNode }) {
  return (
    <span className={`preview-well preview-well--${kind}`} style={background ? { background } : undefined} aria-hidden>
      {kind === "mixed" ? <span className="preview-well__dots" /> : children}
    </span>
  );
}

export function fillCss(fill: Fill): string | undefined {
  if (fill.type === "solid") return docColorCss(fill.color);
  if (fill.type === "linearGradient")
    return `linear-gradient(${90 + fill.angle}deg, ${gradientCssStops(fill.stops)})`;
  if (fill.type === "radialGradient") return `radial-gradient(farthest-corner, ${gradientCssStops(fill.stops)})`;
  if (fill.type === "image") {
    const tint = fill.tint ? `linear-gradient(${docColorCss(fill.tint)}, ${docColorCss(fill.tint)}), ` : "";
    return `${tint}center / cover no-repeat url(${mediaUrl(fill.media)}), #8a8a8a`;
  }
  return undefined;
}

/** Заливка как в Keynote (фигура, текстовое поле, ячейка таблицы): список вида заливки на всю ширину,
 *  под ним ряды выбранного вида. */
export function FillControl({ fill, onChange, label }: { fill: Fill; onChange: (f: Fill, final: boolean) => void; label: string }) {
  return (
    <>
      <div className="insp-line">
        <Select<FillKind>
          label={label}
          value={fillKindOf(fill)}
          options={ALL_FILL_KINDS}
          onChange={(v) => void fillForKind(fill, v).then((f) => f && onChange(f, true))}
          width="100%"
        />
      </div>
      <FillDetails fill={fill} label={label} onChange={onChange} />
    </>
  );
}

export function objectFill(o: SlideObject): Fill | null {
  if (o.content.type === "text" || o.content.type === "shape")
    return o.content.fill;
  return null;
}
export function objectStroke(o: SlideObject): Stroke | undefined | null {
  const c = o.content;
  if (c.type === "text" || c.type === "shape" || c.type === "image" || c.type === "video" || c.type === "webVideo" || c.type === "liveVideo")
    return c.stroke;
  if (c.type === "table") return c.border;
  return null;
}
export function withStroke(
  o: SlideObject,
  stroke: Stroke | undefined,
): SlideObject {
  const c = o.content;
  if (c.type === "text" || c.type === "shape" || c.type === "image" || c.type === "video" || c.type === "webVideo" || c.type === "liveVideo")
    return { ...o, content: { ...c, stroke } };
  if (c.type === "table") return { ...o, content: { ...c, border: stroke } };
  return o;
}

export type Edit = (
  field: string,
  f: (o: SlideObject) => SlideObject,
  final: boolean,
  label: string,
) => void;
