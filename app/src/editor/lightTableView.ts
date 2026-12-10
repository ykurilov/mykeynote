// «Вид › Световой стол» из документа; переключение видов меню «Вид»
// (в историю отмены не встаёт).
import type { ViewSettings } from "../bindings/ViewSettings";
import { useDocument } from "../core/store";
import { useEditor } from "./editorState";
import { lightTableArrowStep, lightTableOn, skippedHiddenOf, withLightTable, type LightTablePatch } from "./logic/lightTable";

export const useLightTableOn = (): boolean => useDocument((s) => lightTableOn(s.documentPresentation?.view));

export function saveLightTable(patch: LightTablePatch): Promise<unknown> {
  const doc = useDocument.getState();
  const current = doc.documentPresentation?.view;
  if (!current) return Promise.resolve(null);
  const next = withLightTable(current, patch);
  if (JSON.stringify(next) === JSON.stringify(current)) return Promise.resolve(null);
  return doc.execute({ type: "setView", view: next });
}

/** «Навигатор» / «Только слайд» — и уход со светового стола. */
export const showSlideView = (navigatorHidden: boolean): Promise<unknown> => saveLightTable({ on: false, navigatorHidden });

/** Как у Keynote: смена режима через «Вид» отдаёт фокус ленте (плашка выбранного слайда синяя);
 *  выбор уже включённого режима фокус не трогает. Смену видно по виду до команды: документ обновляется позже. */
export function switchViewFocusingRibbon(next: (view: ViewSettings) => ViewSettings, save: () => Promise<unknown>): Promise<void> {
  const view = useDocument.getState().documentPresentation?.view;
  const changes = view !== undefined && JSON.stringify(next(view)) !== JSON.stringify(view);
  return save().then(() => {
    if (changes) useEditor.setState({ focus: "navigator" });
  });
}

/** «Вид › Навигатор». */
export const showNavigator = (): Promise<void> =>
  switchViewFocusingRibbon((view) => withLightTable(view, { on: false, navigatorHidden: false }), () => showSlideView(false));

/** Двойной щелчок по миниатюре: этот слайд текущий, вид — прежний. */
export function leaveLightTable(slide: string): Promise<unknown> {
  useDocument.getState().selectSlide(slide);
  return saveLightTable({ on: false });
}

// Столбцов в сетке стола сейчас — их знает только сам стол, по ширине окна; нужны стрелкам ↑ ↓.
let columns = 1;
export const setLightTableColumns = (n: number): void => {
  columns = n;
};

/** Стрелка при фокусе на столе: id слайда, null — некуда; undefined — стол выключен. */
export function lightTableArrowTarget(key: string): string | null | undefined {
  const { presentation, currentSlide, documentPresentation } = useDocument.getState();
  const view = documentPresentation?.view;
  if (!presentation || !lightTableOn(view)) return undefined;
  const hideSkipped = skippedHiddenOf(view);
  const order = presentation.slides.filter((s) => !(hideSkipped && s.skipped)).map((s) => s.id);
  return lightTableArrowStep(order, currentSlide, key, columns);
}
