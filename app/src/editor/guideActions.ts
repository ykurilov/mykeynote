// «Вид › Направляющие», как у Keynote 14.5 (k100): спрятать и показать свои направляющие,
// направляющие макета, очистить свои на текущем слайде (один шаг отмены).
import { useDocument } from "../core/store";
import type { ViewSettings } from "../bindings/ViewSettings";

type GuideFlag = "guidesHidden" | "layoutGuidesShown";

const view = () => useDocument.getState().documentPresentation?.view;

/** Флажок вида окна: в историю отмены не встаёт. */
export function setGuideView(flag: GuideFlag, on: boolean) {
  const v = view();
  if (!v || (v[flag] ?? false) === on) return Promise.resolve(null);
  const { [flag]: _old, ...rest } = v;
  const next: ViewSettings = on ? { ...rest, [flag]: true } : rest;
  return useDocument.getState().execute({ type: "setView", view: next });
}

export const guidesHidden = () => view()?.guidesHidden ?? false;

export const toggleGuides = () => setGuideView("guidesHidden", !guidesHidden());

export const toggleLayoutGuides = () => setGuideView("layoutGuidesShown", !(view()?.layoutGuidesShown ?? false));

/** «Очистить все направляющие на слайде» — у Keynote «Отменить очистку всех направляющих». */
export function clearSlideGuides() {
  const { presentation, currentSlide, execute } = useDocument.getState();
  const slide = presentation?.slides.find((s) => s.id === currentSlide);
  if (!slide || !(slide.guides?.length ?? 0)) return Promise.resolve(null);
  // Пакет со своим названием, как Command::clear_guides в ядре: одна линия — тоже «очистка», не «удаление».
  return execute({ type: "batch", label: "очистку всех направляющих", commands: [{ type: "setGuides", slide: slide.id, guides: [] }] });
}
