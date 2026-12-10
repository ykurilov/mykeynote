// Действия редактора: собирают команды ядра из выбора и шлют их.
// Окно ничего не меняет у себя — новое состояние придёт событием ядра.
import { message, open } from "@tauri-apps/plugin-dialog";

import type { AlignEdge } from "../bindings/AlignEdge";
import type { Command } from "../bindings/Command";
import type { DistributeAxis } from "../bindings/DistributeAxis";
import type { Frame } from "../bindings/Frame";
import type { MediaId } from "../bindings/MediaId";
import type { Slide } from "../bindings/Slide";
import type { SlideObject } from "../bindings/SlideObject";
import type { TableStyle } from "../bindings/TableStyle";
import type { TextContent } from "../bindings/TextContent";
import { core } from "../core/api";
import { useDocument } from "../core/store";
import { notifyConversionNotes } from "./conversionNotice";
import { useEditor } from "./editorState";
import { editorApi } from "./editorApi";
import type { ShapeCombine } from "../bindings/ShapeCombine";
import type { CombineFailure } from "../bindings/CombineFailure";
import type { CombinedShape } from "../bindings/CombinedShape";
import { CLIPBOARD_MIME, parseClipboard, serializeObjects } from "./logic/clipboard";
import { parseSlidesClip, serializeSlides } from "./logic/slidesClip";
import { allObjects, findObject, brokenApartCommand, breakApartTarget, canCombine, canDistribute, canGroup, canUngroup, combinedCommand, combineProblemText, evenAxis } from "./logic/arrange";
import type { Point } from "./logic/geometry";
import type { TableKind } from "./logic/tableKinds";
import { visibleSlideCentre } from "./ui/visibleSlideCentre";
import { layerMove, type LayerAction } from "./logic/layers";
import { IMAGE_EXTENSIONS } from "./logic/media";
import { parseWebVideoUrl } from "./logic/webVideo";
import { useAppSettings } from "../prefs/appSettings";
import { cloneForPaste, newBuildId, newChartObject, newConnectionLine,
  newFreeConnectionLine, newImageObject, newLibraryShapeObject, newObjectId, newShapeObject, newSlideId, newTableObjectLikeKeynote, newTextBox, pastedTextBox, fitTextBox, fitTextToContent, isEmptyText, withTextBoxPrompt, canToggleLineType, toggledLineType, type ConnectionKind, type ShapeKind } from "./logic/objects";
import type { LibraryShape } from "./logic/shapeLibrary";
import { withFileName } from "./logic/imageEdit";
import { insertRow, scaleTable, tableSize, toGrid, updateCell } from "./logic/table";
import { tableCellUnder } from "./logic/cellSelection";
import { newTableFromData, parseTableText } from "./logic/tableClipboard";
import { growRowsToText } from "./logic/tableFit";
import { clipCells, copyCells, pasteIntoCells } from "./tableCommands";
import { clearSelectedCells, fillCellsWithImage, fillSelectedCellsWithImage } from "./cellActions";
import { chartSample, isRoundChart } from "./logic/chart";
import type { Color } from "../bindings/Color";
import type { ChartKind } from "../bindings/ChartKind";
import { groupHidden, indentChanges, slideDrop, slideDropLabel } from "./logic/slideGroups";
import { copyLayout, copyName, defaultReplacement, layoutSurface, placeholderCommand, slidesOnLayout, surfaceLayout } from "./logic/layouts";
import type { Layout } from "../bindings/Layout";
import type { PlaceholderKind } from "../bindings/PlaceholderKind";
import { takeMatchStyle } from "./matchStylePaste";

const doc = () => useDocument.getState();
/** Высота текста при ширине `width`; без документа — 0. */
export const measureText = (text: TextContent, width: number) => {
  const d = doc().doc;
  return d ? editorApi.measureText(d, text, width) : Promise.resolve(0);
};
/** Высота текста ячейки таблицы при ширине `width` (без зазора под последней строкой); без документа — 0. */
export const measureCellText = (text: TextContent, width: number) => {
  const d = doc().doc;
  return d ? editorApi.measureCellText(d, text, width) : Promise.resolve(0);
};
const ed = () => useEditor.getState();

export function currentSlide(): Slide | null {
  const { presentation, currentSlide } = doc();
  return presentation?.slides.find((s) => s.id === currentSlide) ?? null;
}

/** Выбранные объекты, которые ещё есть на текущем слайде (в порядке слоёв). */
export function selectedObjects(): SlideObject[] {
  const slide = currentSlide();
  if (!slide) return [];
  const ids = new Set(ed().selectedObjects);
  return allObjects(slide.objects).filter((o) => ids.has(o.id));
}

/** Шаг истории под своей подписью «Правка › Отменить <label>», как у Keynote. */
export const labeled = (command: Command, label?: string): Command => (label ? { type: "batch", label, commands: [command] } : command);

export function execute(command: Command, coalesceKey?: string) {
  return doc().execute(command, coalesceKey);
}

// ---------- Слайды

export function goToSlide(id: string) {
  doc().selectSlide(id);
  useEditor.setState({ selectedSlides: [id], slideAnchor: id, selectedObjects: [], editing: null, activeCell: null });
}

/** Выбранные в ленте слайды, которые ещё есть; если ничего — текущий. */
export function selectedSlideIds(): string[] {
  const { presentation, currentSlide: cur } = doc();
  if (!presentation) return [];
  const set = new Set(ed().selectedSlides);
  const ids = presentation.slides.filter((s) => set.has(s.id)).map((s) => s.id);
  return ids.length ? ids : cur ? [cur] : [];
}

export async function addSlide(layout?: string) {
  if (doc().layoutMode) return addLayout();
  const { presentation, currentSlide: cur } = doc();
  if (!presentation) return;
  const curSlide = presentation.slides.find((s) => s.id === cur);
  // Как в Keynote: новый слайд после текущего; макет — как у текущего, кроме титульного.
  const chosen = layout ?? (curSlide && curSlide.layout !== "title" ? curSlide.layout : "title-body");
  const index = presentation.slides.findIndex((s) => s.id === cur);
  const result = await execute({ type: "insertSlide", index: index + 1, layout: chosen });
  const created = result?.createdSlides[0];
  if (!created) return;
  goToSlide(created);
  // Как в Keynote: и после ленты слайдов набранный текст идёт в заголовок нового слайда.
  useEditor.setState({ focus: "canvas" });
}

export async function duplicateSlides() {
  if (doc().layoutMode) return duplicateLayouts();
  const slides = selectedSlideIds();
  if (!slides.length) return;
  const result = await execute({ type: "duplicateSlides", slides });
  if (result?.createdSlides.length) {
    doc().selectSlide(result.createdSlides[0]);
    useEditor.setState({ selectedSlides: result.createdSlides, slideAnchor: result.createdSlides[0], selectedObjects: [] });
  }
}

export async function deleteSlides(label?: string) {
  if (doc().layoutMode) return askDeleteLayout();
  const { presentation } = doc();
  const slides = selectedSlideIds();
  if (!presentation || !slides.length) return;
  await execute(labeled({ type: "deleteSlides", slides }, label));
  useEditor.setState({ selectedSlides: [], selectedObjects: [] });
}

export async function setSlidesSkipped(skipped: boolean) {
  const slides = selectedSlideIds();
  if (!slides.length) return;
  const commands: Command[] = slides.map((slide) => ({ type: "setSlideSkipped", slide, skipped }));
  await execute(commands.length === 1 ? commands[0] : { type: "batch", label: "пропуск слайдов", commands });
}

/** Группа слайдов: Tab — сдвинуть выбранные вправо (в группу), Shift+Tab — влево. */
export async function indentSlides(delta: 1 | -1) {
  const p = doc().presentation;
  if (!p || doc().layoutMode) return;
  const changes = indentChanges(p.slides, new Set(selectedSlideIds()), delta);
  if (!changes.length) return;
  const commands: Command[] = changes.map(({ slide, indent }) => ({ type: "setSlideIndent", slide, indent }));
  await execute(commands.length === 1 ? commands[0] : { type: "batch", label: "перемещение слайдов", commands });
}

/** Свернуть или развернуть группу; если текущий слайд спрятался — перейти на её заголовок. */
export async function setSlideCollapsed(slide: string, collapsed: boolean) {
  await execute({ type: "setSlideCollapsed", slide, collapsed });
  const p = doc().presentation;
  const cur = doc().currentSlide;
  if (p && cur && groupHidden(p.slides).has(cur)) {
    useEditor.setState({ selectedSlides: [slide], slideAnchor: slide });
    doc().selectSlide(slide);
  }
}

export async function moveSlides(slides: string[], toIndex: number) {
  if (doc().layoutMode) return moveLayouts(slides, toIndex);
  await execute({ type: "moveSlides", slides, toIndex });
}

/**
 * Бросок слайдов в ленте: новое место и уровень вложения одной операцией —
 * отменяется одним шагом, подпись как в Keynote. `insertAt` — место в полной ленте.
 */
export async function dropSlides(dragged: string[], insertAt: number, level: number) {
  const p = doc().presentation;
  if (!p || doc().layoutMode || !dragged.length) return;
  const plan = slideDrop(p.slides, dragged, insertAt, level);
  const commands: Command[] = [];
  if (plan.toIndex !== null) commands.push({ type: "moveSlides", slides: plan.moving, toIndex: plan.toIndex });
  for (const { slide, indent } of plan.indents) commands.push({ type: "setSlideIndent", slide, indent });
  if (commands.length) await execute({ type: "batch", label: slideDropLabel(dragged.length), commands });
}

// ---------- Объекты

/** `paste` — вставка из буфера: медиафайлы скопированного приходят из буфера (в том числе из другого документа). */
export async function insertObjects(objects: SlideObject[], opts: { edit?: boolean; label?: string; paste?: boolean } = {}) {
  const slide = currentSlide();
  if (!slide || !objects.length) return;
  const command = labeled({ type: "insertObjects", slide: slide.id, objects }, opts.label);
  const result = await (opts.paste ? doc().executePaste(command) : execute(command));
  if (!result) return;
  const ids = objects.map((o) => o.id);
  useEditor.setState({ selectedObjects: ids, focus: "canvas", activeCell: null, editing: opts.edit ? { kind: "text", object: ids[0], selectAll: true } : null });
}

export const slideSize = () => doc().presentation?.slideSize ?? { width: 1920, height: 1080 };
const theme = () => doc().presentation!.theme;

/** Блок с кнопки «Текст», как в Keynote: по размеру текста «Текст» в стиле темы,
 *  посередине видимой части слайда. */
export async function insertTextBox(at: Point | undefined = visibleSlideCentre(slideSize())) {
  const d = doc().doc;
  const box = newTextBox(slideSize(), at);
  // Размер — по подсказке «Текст», как блок виден на холсте.
  const measure = (t: TextContent, w: number) => editorApi.measureText(d!, withTextBoxPrompt(t), w);
  const fitted = d ? await fitTextBox(box, slideSize(), at, measure).catch(() => box) : box;
  // Как в Keynote: блок выбран как объект, набор текста заменяет подсказку; «Формат» — на «Тексте».
  await insertObjects([{ ...box, frame: fitted.frame }]);
  if (useEditor.getState().selectedObjects[0] === box.id) useEditor.setState({ insertedTextBox: box.id });
}
export const insertShape = (kind: ShapeKind) => insertObjects([newShapeObject(kind, slideSize(), theme())]);

/** Фигура из окна «Фигура»: у «Основных» — как кнопкой вида, у остальных разделов — по рисунку каталога. */
export const insertLibraryShape = (shape: LibraryShape) =>
  shape.kind ? insertShape(shape.kind) : insertObjects([newLibraryShapeObject(shape.geometry, shape.aspect, slideSize(), theme())]);

/** Фигура из «Моих фигур»: вид и размер как при сохранении, посередине слайда. */
export async function insertUserShape(id: string) {
  const d = doc().doc;
  if (!d) return;
  const o = await editorApi.prepareUserShape(d, id);
  const { width, height } = slideSize();
  await insertObjects([{ ...o, frame: { ...o.frame, x: (width - o.frame.width) / 2, y: (height - o.frame.height) / 2 } }]);
}

/** «Формат › Фигуры и линии › Сохранить в Моих фигурах»: выбранная фигура — в личную библиотеку программы. */
export async function saveSelectionToMyShapes() {
  const d = doc().doc;
  const slide = currentSlide();
  const [o] = selectedObjects();
  if (!d || !slide || o?.content.type !== "shape") return;
  await editorApi.saveUserShape(d, slide.id, o.id);
}

/** «Вставить → Линия → Соединительная прямая/кривая», как в Keynote: между двумя выбранными объектами, иначе свободная посередине слайда. */
export async function insertConnectionLine(kind: ConnectionKind = "straight") {
  const chosen = selectedObjects();
  await insertObjects([chosen.length === 2 ? newConnectionLine(chosen[0].id, chosen[1].id, theme(), kind, slideSize()) : newFreeConnectionLine(slideSize(), theme(), kind)]);
}

/** «Вставить → Линия → Линия с двумя стрелками». */
export async function insertDoubleArrowLine() {
  const line = newShapeObject("line", slideSize(), theme());
  if (line.content.type === "shape") line.content = { ...line.content, geometry: { type: "line", arrowStart: true, arrowEnd: true } };
  await insertObjects([line]);
}

/** Диаграмма вида `kind` с образцом данных, как новая диаграмма Keynote; `colors` — цвета стиля из окна «Диаграмма». */
export const insertChart = (kind: ChartKind, colors?: readonly Color[]) => {
  const chart = chartSample(kind);
  const count = isRoundChart(kind) ? chart.categories.length : chart.series.length;
  if (colors?.length) chart.colors = Array.from({ length: count }, (_, i) => colors[i % colors.length]);
  return insertObjects([newChartObject(chart, slideSize())]);
};
/** Таблица как в Keynote (5×4, первый стиль темы, заголовки строки и столбца); из окошка «Таблица» — стиль страницы и вид образца. */
export const insertTable = (style?: TableStyle, kind: TableKind = "headers") => {
  const themeStyles = doc().presentation?.theme.tableStyles ?? [];
  return insertObjects([newTableObjectLikeKeynote(slideSize(), style ? [style] : themeStyles, kind)]);
};

// Как в Keynote: TIFF, HEIC и PDF ядро переводит в PNG или JPEG при вставке.
export { IMAGE_EXTENSIONS };

export async function insertImageFromDialog() {
  const path = await open({ multiple: true, directory: false, filters: [{ name: "Картинки", extensions: IMAGE_EXTENSIONS }] });
  const paths = Array.isArray(path) ? path : typeof path === "string" ? [path] : [];
  await insertImagesFromPaths(paths);
}

export async function insertImagesFromPaths(paths: string[], at?: Point) {
  const d = doc().doc;
  if (!d) return;
  const images = paths.filter((p) => IMAGE_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""));
  if (!images.length) {
    if (paths.length) useDocument.setState({ error: "Можно вставить только картинки: PNG, JPEG, GIF, WebP или SVG" });
    return;
  }
  // Как у Keynote: брошенные на галерею или вставленные в выбранную галерею картинки становятся её кадрами.
  const gallery = galleryTarget(at);
  if (gallery) return (await import("./galleryActions")).addGalleryFiles(gallery.id, images);
  try {
    const scaleToFit = useAppSettings.getState().scalePlacedImagesToFit;
    const addedList = await Promise.all(images.map((p) => core.addMedia(d, p)));
    await insertObjects(
      addedList.map((added, i) =>
        withFileName(
          newImageObject(added.media, slideSize(), at ? { x: at.x + i * 30, y: at.y + i * 30 } : undefined, scaleToFit),
          images[i],
        ),
      ),
    );
    notifyConversionNotes(addedList);
  } catch (e) {
    useDocument.setState({ error: `Не удалось вставить картинку: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** Галерея, в которую идут картинки: под точкой броска, а без точки — единственная выбранная. */
function galleryTarget(at?: Point): SlideObject | null {
  const slide = currentSlide();
  if (!slide) return null;
  if (at) {
    const hit = [...slide.objects].reverse().find((o) => {
      const f = o.frame;
      return o.content.type === "gallery" && !o.locked && at.x >= f.x && at.x <= f.x + f.width && at.y >= f.y && at.y <= f.y + f.height;
    });
    return hit ?? null;
  }
  const sel = selectedObjects();
  return sel.length === 1 && sel[0].content.type === "gallery" && !sel[0].locked ? sel[0] : null;
}

export async function insertImageBytes(bytes: Uint8Array) {
  const d = doc().doc;
  if (!d) return;
  const gallery = galleryTarget();
  if (gallery) return (await import("./galleryActions")).addGalleryBytes(gallery.id, bytes);
  try {
    const scaleToFit = useAppSettings.getState().scalePlacedImagesToFit;
    const added = await editorApi.addMediaBytes(d, bytes);
    await insertObjects([newImageObject(added.media, slideSize(), undefined, scaleToFit)]);
    notifyConversionNotes([added]);
  } catch (e) {
    useDocument.setState({ error: `Не удалось вставить картинку: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** Вставка картинки из буфера: на выбранные ячейки — их заливкой, как в Keynote; иначе — на слайд. */
async function pasteImageBytes(bytes: Uint8Array) {
  const d = doc().doc;
  if (!d) return;
  if (!ed().activeCell || ed().focus === "navigator") return insertImageBytes(bytes);
  try {
    const scaleToFit = useAppSettings.getState().scalePlacedImagesToFit;
    const added = await editorApi.addMediaBytes(d, bytes);
    if (!(await fillSelectedCellsWithImage(added.media.id))) {
      await insertObjects([newImageObject(added.media, slideSize(), undefined, scaleToFit)]);
    }
    notifyConversionNotes([added]);
  } catch (e) {
    useDocument.setState({ error: `Не удалось вставить картинку: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** «Просмотреть»: проиграть анимации слайда на холсте (повторное нажатие — заново). */
export function previewBuilds(slide: string, builds: string[]) {
  if (!builds.length) return;
  useEditor.setState({ buildPreview: { slide, builds, nonce: Date.now() } });
}

/** «Просмотреть» у перехода: сыграть переход к слайду на холсте. */
export function previewTransition(slide: string) {
  useEditor.setState({ transitionPreview: { slide, nonce: Date.now() } });
}

const AUDIO_EXTENSIONS = ["mp3", "m4a", "aac", "wav", "aif", "aiff", "caf", "flac"];

/** «Аудио» → «Саундтрек»: добавить песни в конец списка (окно выбора файлов). */
export async function addSoundtrackFromDialog() {
  const picked = await open({ multiple: true, directory: false, filters: [{ name: "Аудио", extensions: AUDIO_EXTENSIONS }] });
  const paths = Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : [];
  await addSoundtrackFiles(paths);
}

export async function addSoundtrackFiles(paths: string[]) {
  const d = doc().doc;
  const show = doc().presentation?.show;
  if (!d || !show || !paths.length) return;
  try {
    const addedList = await Promise.all(paths.map((p) => core.addMedia(d, p)));
    const added = addedList.map((item, i) => ({ media: item.media.id, name: paths[i].split(/[\\/]/).pop() ?? paths[i] }));
    const st = show.soundtrack;
    // Первая песня включает саундтрек: иначе добавленное не зазвучит.
    const mode = st.mode === "off" && st.tracks.length === 0 ? "playOnce" : st.mode;
    await execute({ type: "setShowSettings", settings: { ...show, soundtrack: { ...st, mode, tracks: [...st.tracks, ...added] } } });
    notifyConversionNotes(addedList);
  } catch (e) {
    useDocument.setState({ error: `Не удалось добавить аудио: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** Поставить картинку в заполнитель-картинку (или вместо картинки), как в Keynote:
 *  рамка та же, картинка её заполняет. Без пути — окно выбора файла. */
/** «Пользовательская картинка…» пунктов‑картинок: файл из окна выбора в медиатеку документа. */
export async function pickBulletPictureFile(): Promise<MediaId | null> {
  const d = doc().doc;
  if (!d) return null;
  const picked = await open({ multiple: false, directory: false, filters: [{ name: "Картинки", extensions: IMAGE_EXTENSIONS }] });
  if (typeof picked !== "string") return null;
  try {
    const added = await core.addMedia(d, picked);
    notifyConversionNotes([added]);
    return added.media.id;
  } catch (e) {
    useDocument.setState({ error: `Не удалось вставить картинку: ${String((e as { message?: string })?.message ?? e)}` });
    return null;
  }
}

export async function replaceImage(object: string, path?: string) {
  const d = doc().doc;
  const slide = currentSlide();
  if (!d || !slide) return;
  let file = path;
  if (!file) {
    const picked = await open({ multiple: false, directory: false, filters: [{ name: "Картинки", extensions: IMAGE_EXTENSIONS }] });
    if (typeof picked !== "string") return;
    file = picked;
  }
  if (!IMAGE_EXTENSIONS.includes(file.split(".").pop()?.toLowerCase() ?? "")) {
    useDocument.setState({ error: "Можно вставить только картинки: PNG, JPEG, GIF, WebP или SVG" });
    return;
  }
  try {
    const added = await core.addMedia(d, file);
    await execute({ type: "replaceImage", slide: slide.id, object, media: added.media.id });
    useEditor.setState({ selectedObjects: [object], activeCell: null });
    notifyConversionNotes([added]);
  } catch (e) {
    useDocument.setState({ error: `Не удалось вставить картинку: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

/** Перетащили файлы на слайд: картинка, брошенная на заполнитель-картинку, встаёт
 *  в него, остальные вставляются как обычно. */
export async function dropImages(paths: string[], at?: Point) {
  const slide = currentSlide();
  const target = at && slide ? mediaPlaceholderAt(slide.objects, at) : undefined;
  const image = paths.find((p) => IMAGE_EXTENSIONS.includes(p.split(".").pop()?.toLowerCase() ?? ""));
  const cell = at && slide && image ? tableCellUnder(slide.objects, at) : null;
  if (cell && image) {
    // Как в Keynote: картинка, брошенная на ячейку таблицы, становится её заливкой.
    const d = doc().doc;
    if (!d) return;
    try {
      const added = await core.addMedia(d, image);
      await fillCellsWithImage(cell.object, { row: cell.row, col: cell.col, rowEnd: cell.row, colEnd: cell.col }, added.media.id);
      notifyConversionNotes([added]);
    } catch (e) {
      useDocument.setState({ error: `Не удалось вставить картинку: ${String((e as { message?: string })?.message ?? e)}` });
    }
    const rest = paths.filter((p) => p !== image);
    if (rest.length) await insertImagesFromPaths(rest, at);
    return;
  }
  if (!target || !image) return insertImagesFromPaths(paths, at);
  await replaceImage(target, image);
  const rest = paths.filter((p) => p !== image);
  if (rest.length) await insertImagesFromPaths(rest, at);
}

/** Верхний заполнитель-картинка под точкой слайда. */
export function mediaPlaceholderAt(objects: SlideObject[], p: Point): string | undefined {
  for (let i = objects.length - 1; i >= 0; i--) {
    const o = objects[i];
    const f = o.frame;
    const inside = p.x >= f.x && p.x <= f.x + f.width && p.y >= f.y && p.y <= f.y + f.height;
    if (!inside) continue;
    return o.placeholder === "media" ? o.id : undefined;
  }
  return undefined;
}

export async function deleteObjects(label?: string) {
  const slide = currentSlide();
  const objects = selectedObjects().map((o) => o.id);
  if (!slide || !objects.length) return;
  await execute(labeled({ type: "deleteObjects", slide: slide.id, objects }, label));
  useEditor.setState({ selectedObjects: [], editing: null, activeCell: null });
}

/** Заменить объекты целиком (частичную правку собирает `edit`). */
export function updateObjects(edit: (o: SlideObject) => SlideObject, opts: { ids?: string[]; coalesceKey?: string; label?: string } = {}): Promise<void> {
  // Замер рамки асинхронный: правки идут по очереди, и каждая читает слайд после предыдущей.
  const ids = new Set(opts.ids ?? ed().selectedObjects);
  return queued(() => applyObjectEdit(edit, ids, opts));
}

async function applyObjectEdit(edit: (o: SlideObject) => SlideObject, ids: Set<string>, opts: { coalesceKey?: string; label?: string }) {
  const slide = currentSlide();
  if (!slide) return;
  const d = doc().doc;
  const measure = (t: TextContent, w: number) => (d ? editorApi.measureText(d, t, w) : Promise.reject(new Error("нет документа")));
  const size = slideSize();
  const objects = await Promise.all(
    allObjects(slide.objects)
      .filter((o) => ids.has(o.id))
      .map((o) => {
        const next = edit(o);
        return fitTextToContent(o, next, size, measure).catch(() => next);
      }),
  );
  if (!objects.length) return;
  const cmd: Command = { type: "updateObjects", slide: slide.id, objects };
  await execute(opts.label ? { type: "batch", label: opts.label, commands: [cmd] } : cmd, opts.coalesceKey);
}

/** Новые рамки; у таблицы колонки и строки растягиваются под рамку. */
export function framesCommand(slide: Slide, frames: { id: string; frame: Frame }[]): Command {
  const tables = frames.filter((f) => findObject(slide.objects, f.id)?.content.type === "table");
  // Как у Keynote: ширина, заданная рукой, больше не следует за текстом.
  const unfitted = frames.filter((f) => {
    const o = findObject(slide.objects, f.id);
    return o?.content.type === "text" && o.content.text.autoWidth && Math.abs(f.frame.width - o.frame.width) > 0.01;
  });
  const plain = frames.filter((f) => !tables.includes(f) && !unfitted.includes(f));
  const commands: Command[] = [];
  if (plain.length) commands.push({ type: "setObjectFrames", slide: slide.id, frames: plain });
  if (unfitted.length) {
    commands.push({
      type: "updateObjects",
      slide: slide.id,
      objects: unfitted.map(({ id, frame }) => {
        const o = findObject(slide.objects, id)!;
        if (o.content.type !== "text") return o;
        const { autoWidth: _w, ...text } = o.content.text;
        return { ...o, frame, content: { ...o.content, text } };
      }),
    });
  }
  if (tables.length) {
    commands.push({
      type: "updateObjects",
      slide: slide.id,
      objects: tables.map(({ id, frame }) => {
        const o = findObject(slide.objects, id)!;
        if (o.content.type !== "table") return o;
        const { type: _t, ...table } = o.content;
        return { ...o, frame, content: { type: "table", ...scaleTable(table, frame.width, frame.height) } };
      }),
    });
  }
  return commands.length === 1 ? commands[0] : { type: "batch", label: "перемещение", commands };
}

export async function nudge(dx: number, dy: number) {
  const slide = currentSlide();
  const objects = selectedObjects().filter((o) => !o.locked);
  if (!slide || !objects.length) return;
  await execute(framesCommand(slide, objects.map((o) => ({ id: o.id, frame: { ...o.frame, x: o.frame.x + dx, y: o.frame.y + dy } }))), `nudge:${slide.id}`);
}

const LAYER_LABELS: Record<LayerAction, string> = {
  front: "перемещение на передний план",
  back: "перемещение на задний план",
  forward: "перемещение вперёд",
  backward: "перемещение назад",
};

export async function layer(action: LayerAction) {
  const slide = currentSlide();
  if (!slide) return;
  const move = layerMove(slide.objects.map((o) => o.id), ed().selectedObjects, action);
  if (move) await execute(labeled({ type: "moveObjects", slide: slide.id, ...move }, LAYER_LABELS[action]));
}

export function selectAllObjects() {
  const slide = currentSlide();
  if (slide) useEditor.setState({ selectedObjects: slide.objects.map((o) => o.id), focus: "canvas", editing: null });
}

export async function duplicateObjects() {
  const objects = selectedObjects();
  if (!objects.length) return;
  await insertObjects(cloneForPaste(objects, 1), { label: "дублирование" });
}

/** ⌘D: объекты на слайде или слайды в ленте — смотря где фокус. */
export async function duplicateSelection() {
  if (ed().focus === "navigator" || !ed().selectedObjects.length) await duplicateSlides();
  else await duplicateObjects();
}

export async function deleteSelection(label?: string) {
  if (ed().focus === "navigator") await deleteSlides(label);
  else await deleteObjects(label);
}

// ---------- Буфер обмена

/** Свой буфер: на случай, когда система не отдаёт данные окну. */
let internalClipboard: string | null = null;

/** Ядро сняло копию документа для картинки в буфере: «Вырезать» удаляет только после этого. */
let pictureSnapshot: Promise<void> = Promise.resolve();

export function copySelection(data?: DataTransfer | null): boolean {
  let text: string | null = null;
  // Выбраны ячейки — копируются они, а не вся таблица.
  const cells = ed().focus !== "navigator" ? copyCells() : null;
  if (cells) {
    internalClipboard = cells.own;
    if (data) {
      data.setData(CLIPBOARD_MIME, cells.own);
      data.setData("text/plain", cells.text);
    }
    return true;
  }
  let copied: { slides: Slide[]; objects: SlideObject[] } = { slides: [], objects: [] };
  if (ed().focus === "navigator") {
    const ids = new Set(selectedSlideIds());
    const slides = doc().presentation?.slides.filter((s) => ids.has(s.id)) ?? [];
    if (slides.length) {
      text = serializeSlides(slides);
      copied = { slides, objects: [] };
    }
  } else {
    const objects = selectedObjects();
    const slide = currentSlide();
    if (objects.length && slide) {
      text = serializeObjects(objects, slide.id);
      copied = { slides: [], objects };
    }
  }
  if (!text) return false;
  // Медиафайлы скопированного запоминает ядро: вставка в другой документ получит их и после закрытия этого.
  const source = doc().doc;
  if (source) void core.copyClipboardMedia(source, copied.slides, copied.objects).catch(() => {});
  internalClipboard = text;
  useEditor.setState({ pasteCount: 0 });
  if (data) {
    // Служебная строка — только в своём типе. Другим приложениям, как у Keynote, — лишь текст объектов.
    data.setData(CLIPBOARD_MIME, text);
    const plain = copied.objects.length ? plainTextOfSelection() : null;
    if (plain) data.setData("text/plain", plain);
    // Картинку рисует ядро и добавляет к записи буфера WebKit; копию документа оно снимает сразу.
    const pictured = copied.slides[0]?.id ?? currentSlide()?.id;
    if (source && pictured) pictureSnapshot = core.clipboardAddPicture(source, pictured, copied.objects.map((o) => o.id)).catch(() => {});
  }
  return true;
}

function plainTextOfSelection(): string | null {
  const texts = selectedObjects()
    .map((o) => (o.content.type === "text" ? o.content.text : o.content.type === "shape" ? o.content.text : undefined))
    .filter((t): t is TextContent => !!t)
    .map((t) => t.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n"));
  return texts.length ? texts.join("\n") : null;
}

export async function cutSelection(data?: DataTransfer | null) {
  if (!copySelection(data)) return;
  await pictureSnapshot;
  // Вырезанные ячейки пустеют, таблица остаётся.
  if (ed().activeCell) await clearSelectedCells("вырезание");
  else await deleteSelection("вырезание");
}

function freshSlide(s: Slide): Slide {
  const ids = new Map<string, string>();
  const objects = s.objects.map((o) => {
    const id = newObjectId();
    ids.set(o.id, id);
    return { ...structuredClone(o), id };
  });
  const builds = s.builds.filter((b) => ids.has(b.object)).map((b) => ({ ...b, id: newBuildId(), object: ids.get(b.object)! }));
  return { ...structuredClone(s), id: newSlideId(), objects, builds };
}

/** В буфере есть что вставить (свой буфер); системный проверяет `clipboardHasContent`. */
export const hasInternalClipboard = () => !!internalClipboard;

/** `matchStyle` — «Вставить в текущем стиле»: в ячейки идёт только текст, оформление — их собственное. */
export async function pasteText(text: string | null, opts: { matchStyle?: boolean } = {}) {
  const source = text ?? internalClipboard;
  if (!source) return;
  if (ed().activeCell && ed().focus !== "navigator" && (await pasteIntoCells(source, opts.matchStyle))) return;
  // Скопированные ячейки или табличный текст на слайде — новая таблица.
  const tableData = clipCells(source) ?? parseTableText(source);
  if (tableData && ed().focus !== "navigator") {
    await insertObjects([newTableFromData(tableData, slideSize(), doc().presentation?.theme.tableStyles[0])]);
    return;
  }
  const clipSlides = parseSlidesClip(source);
  if (clipSlides) {
    if (doc().layoutMode) return; // слайды в ленту макетов не вставляются
    const { presentation, currentSlide: cur } = doc();
    if (!presentation) return;
    const at = presentation.slides.findIndex((s) => s.id === cur) + 1;
    const slides = clipSlides.map(freshSlide);
    const commands: Command[] = slides.map((slide, i) => ({ type: "addSlide", slide, index: at + i }));
    // Вставка не удалась — документ прежний, переходить некуда.
    if (!(await doc().executePaste({ type: "batch", label: "вставку", commands }))) return;
    goToSlide(slides[0].id);
    useEditor.setState({ selectedSlides: slides.map((s) => s.id), focus: "navigator" });
    return;
  }
  const clip = parseClipboard(source);
  if (clip) {
    const slide = currentSlide();
    if (!slide) return;
    const shift = clip.sourceSlide === slide.id ? ed().pasteCount + 1 : 0;
    useEditor.setState({ pasteCount: shift });
    await insertObjects(cloneForPaste(clip.objects, shift), { paste: true });
    return;
  }
  if (text && text.trim()) {
    await insertObjects([pastedTextBox(slideSize(), text.trim())]);
  }
}

export async function pasteFromEvent(data: DataTransfer | null) {
  const opts = { matchStyle: takeMatchStyle() };
  if (!data) return pasteText(null, opts);
  const own = data.getData(CLIPBOARD_MIME);
  if (own) return pasteText(own, opts);
  const image = Array.from(data.files).find((f) => f.type.startsWith("image/"));
  if (image) return pasteImageBytes(new Uint8Array(await image.arrayBuffer()));
  const text = data.getData("text/plain");
  if (text && useAppSettings.getState().pasteWebVideoLinks && parseWebVideoUrl(text.trim())) {
    const { insertWebVideoFromUrl } = await import("./mediaActions");
    const err = await insertWebVideoFromUrl(text.trim());
    if (!err) return;
  }
  return pasteText(text || null, opts);
}

// ---------- Текст

/** Текст объекта (текстовый блок или фигура). */
export function objectText(o: SlideObject): TextContent | undefined {
  return o.content.type === "text" ? o.content.text : o.content.type === "shape" ? o.content.text : undefined;
}


// Сохранения текста и правки объектов идут строго по очереди: замер рамки асинхронный, и
// поздняя правка не должна обогнать раннюю.
let textChain: Promise<unknown> = Promise.resolve();
const queued = <T>(job: () => Promise<T>): Promise<T> => {
  const next = textChain.then(job, job);
  textChain = next.catch(() => {});
  return next;
};
/** Дождаться, пока сохранится весь введённый текст (перед отменой). */
export const whenTextSaved = () => textChain;

/**
 * Новый текст объекта. Ввод склеивается в один шаг отмены до `final`. `startedEmpty` — блок был пуст,
 * когда правка началась: пустым после неё он остаётся (иначе исчезает), как у Keynote.
 */
export const commitObjectText = (id: string, text: TextContent, final: boolean, startedEmpty = false) =>
  queued(() => saveObjectText(id, text, final, startedEmpty));

async function saveObjectText(id: string, text: TextContent, final: boolean, startedEmpty: boolean) {
  const slide = currentSlide();
  const o = slide ? findObject(slide.objects, id) : undefined;
  const d = doc().doc;
  if (!slide || !o || !d) return;
  const content = o.content.type === "text" ? { ...o.content, text } : o.content.type === "shape" ? { ...o.content, text } : o.content;
  const typed = { ...o, content };
  // Как у Keynote: рамка по набранному тексту — ширина у блока «по тексту», высота у «растёт по тексту».
  const fitted = await fitTextToContent(o, typed, slideSize(), (t, w) => editorApi.measureText(d, t, w)).catch(() => typed);
  await execute(labeled({ type: "updateObjects", slide: slide.id, objects: [fitted] }, "ввод текста"), `text:${id}`);
  if (!final) return;
  await seal();
  if (o.content.type !== "text" || o.placeholder || !isEmptyText(text)) return;
  // Как в Keynote: блок, чей текст стёрли, исчезает; пустой с самого начала остаётся с подсказкой «Текст».
  // В обоих случаях он больше не выбран.
  if (!startedEmpty) await execute({ type: "deleteObjects", slide: slide.id, objects: [id] });
  const selected = useEditor.getState().selectedObjects;
  if (selected.length === 1 && selected[0] === id) useEditor.setState({ selectedObjects: [] });
}

export const commitCellText = (id: string, row: number, col: number, text: TextContent, final: boolean) => queued(() => saveCellText(id, row, col, text, final));

async function saveCellText(id: string, row: number, col: number, text: TextContent, final: boolean) {
  const slide = currentSlide();
  const o = slide ? findObject(slide.objects, id) : undefined;
  if (!slide || !o || o.content.type !== "table") return;
  const { type: _t, ...table } = o.content;
  // Как в Keynote: строка дорастает под набранный текст.
  const next = await growRowsToText(updateCell(table, row, col, (c) => ({ ...c, text })), (t, w) => measureCellText(t, w).catch(() => 0), { row, col });
  const frame = { ...o.frame, height: tableSize(next).height };
  await execute({ type: "updateObjects", slide: slide.id, objects: [{ ...o, frame, content: { type: "table", ...next } }] }, `cell:${id}`);
  // Формулы слайда показывают новый результат — их строки дорастают тем же шагом отмены.
  const d = doc().doc;
  if (d) await editorApi.growFormulaRows(d, slide.id, `cell:${id}`).catch(() => false);
  if (final) await seal();
}

/** Tab в таблице: следующая ячейка; после последней — новая строка. */
export async function nextCell(id: string, row: number, col: number, back: boolean) {
  await whenTextSaved();
  const slide = currentSlide();
  const o = slide ? findObject(slide.objects, id) : undefined;
  if (!slide || !o || o.content.type !== "table") return;
  const cols = o.content.columns.length;
  const rows = o.content.rows.length;
  // Клетки, закрытые объединённой ячейкой, Tab пропускает.
  const grid = toGrid(o.content);
  const covered = (i: number) => i >= 0 && i < rows * cols && !("cell" in grid[Math.floor(i / cols)][i % cols]);
  let index = row * cols + col + (back ? -1 : 1);
  while (covered(index)) index += back ? -1 : 1;
  if (index < 0) index = 0;
  if (index >= rows * cols) {
    const { type: _t, ...table } = o.content;
    const grown = insertRow(table, rows);
    const size = tableSize(grown);
    await execute({ type: "updateObjects", slide: slide.id, objects: [{ ...o, frame: { ...o.frame, height: size.height }, content: { type: "table", ...grown } }] }, `cell:${id}`);
  }
  useEditor.setState({ editing: { kind: "cell", object: id, row: Math.floor(index / cols), col: index % cols }, activeCell: null });
}

// ---------- Документ

/** Закончить склейку правок (отпустили мышь, ушли из текста). */
export async function seal() {
  const d = doc().doc;
  if (d) await core.seal(d).catch(() => {});
}

// ---------- Расстановка: выравнивание, распределение, группы

export async function alignSelection(edge: AlignEdge) {
  const slide = currentSlide();
  const objects = selectedObjects().filter((o) => !o.locked);
  if (!slide || !objects.length) return;
  await execute({ type: "alignObjects", slide: slide.id, objects: objects.map((o) => o.id), edge });
}

/** `"even"` — «Равномерно»: вдоль оси, по которой объекты разбросаны шире. */
export async function distributeSelection(axis: DistributeAxis | "even") {
  const slide = currentSlide();
  const objects = selectedObjects().filter((o) => !o.locked);
  if (!slide || !canDistribute(objects)) return;
  await execute({ type: "distributeObjects", slide: slide.id, objects: objects.map((o) => o.id), axis: axis === "even" ? evenAxis(objects) : axis });
}

export async function groupSelection() {
  const slide = currentSlide();
  const objects = selectedObjects();
  if (!slide || !canGroup(objects)) return;
  const result = await execute({ type: "groupObjects", slide: slide.id, objects: objects.map((o) => o.id) });
  if (result?.createdObjects.length) useEditor.setState({ selectedObjects: result.createdObjects, editing: null, activeCell: null });
}

export async function ungroupSelection() {
  const slide = currentSlide();
  const objects = selectedObjects();
  if (!slide || !canUngroup(objects)) return;
  const groups = objects.filter((o) => o.content.type === "group").map((o) => o.id);
  const result = await execute({ type: "ungroupObjects", slide: slide.id, groups });
  if (!result) return;
  const rest = objects.filter((o) => !groups.includes(o.id)).map((o) => o.id);
  useEditor.setState({ selectedObjects: [...rest, ...result.createdObjects], editing: null, activeCell: null });
}

const COMBINE_LABELS: Record<ShapeCombine, string> = {
  unite: "объединение фигур",
  intersect: "пересечение фигур",
  subtract: "вычитание фигур",
  exclude: "исключение фигур",
};

/** «Формат › Фигуры и линии»: выбранные фигуры слайда (не члены групп) — в одну, выбрана она. */
export async function combineSelection(op: ShapeCombine) {
  const slide = currentSlide();
  if (!slide) return;
  const ids = new Set(ed().selectedObjects);
  // Снизу вверх, как лежат на слайде.
  const objects = slide.objects.filter((o) => ids.has(o.id));
  const tell = (problem: CombineFailure | "inGroup") => message(combineProblemText(problem, op), { title: "MyKeynote", kind: "info" });
  // Выбраны фигуры внутри группы: у слайда их нет.
  if (objects.length !== ids.size) return void tell("inGroup");
  if (!canCombine(objects)) return;
  let result: CombinedShape;
  try {
    result = await editorApi.combineShapes(objects, op);
  } catch (failure) {
    return void tell(failure === "empty" || failure === "notShapes" ? failure : "failed");
  }
  await execute(combinedCommand(slide.id, objects, result, COMBINE_LABELS[op]));
  useEditor.setState({ selectedObjects: [objects[0].id], editing: null, activeCell: null });
}

/** «Формат › Фигуры и линии › Переключить тип линии»: угловая ↔ прямая/кривая, одним шагом отмены. */
export async function toggleLineTypeOfSelection() {
  if (!canToggleLineType(selectedObjects())) return;
  await updateObjects((o) => (o.content.type === "shape" ? { ...o, content: { ...o.content, geometry: toggledLineType(o) } } : o), { label: "изменение типа линии" });
}

/** «Формат › Фигуры и линии › Разъединить»: части фигуры — отдельными фигурами, выбраны все. */
export async function breakApartSelection() {
  const slide = currentSlide();
  const target = slide && breakApartTarget(slide.objects, ed().selectedObjects);
  if (!slide || !target) return;
  const { object: shape, index } = target;
  let parts: CombinedShape[];
  try {
    parts = await editorApi.breakApart(shape);
  } catch (failure) {
    // Одна часть (например, кольцо) или контур не посчитался — как у Keynote, ничего не меняется.
    if (failure === "tooManyParts") await message(combineProblemText(failure, "unite"), { title: "MyKeynote", kind: "info" });
    return;
  }
  // Пока ядро считало, фигуру могли изменить или убрать (агент, отмена): части — только от той же самой.
  const now = currentSlide();
  const fresh = now?.id === slide.id ? now.objects[index] : undefined;
  if (fresh?.id !== shape.id || (fresh !== shape && JSON.stringify(fresh) !== JSON.stringify(shape))) return;
  const ids = parts.slice(1).map(() => newObjectId());
  await execute(brokenApartCommand(slide.id, shape, index, parts, ids));
  useEditor.setState({ selectedObjects: [shape.id, ...ids], editing: null, activeCell: null });
}

// ---------- Режим «Редактировать макеты слайдов»

/** Войти в правку макетов (кнопка «Редактировать макет», меню «Вид»). */
export async function enterLayoutEditing(layout?: string) {
  await leaveTextEditing();
  await doc().enterLayoutMode(layout);
  const cur = doc().currentSlide;
  useEditor.setState({ selectedSlides: cur ? [cur] : [], slideAnchor: cur, selectedObjects: [], activeCell: null, focus: "canvas" });
}

/** «Готово» и Esc: назад к слайдам. */
export async function exitLayoutEditing() {
  await leaveTextEditing();
  await doc().exitLayoutMode();
  const cur = doc().currentSlide;
  useEditor.setState({ selectedSlides: cur ? [cur] : [], slideAnchor: cur, selectedObjects: [], activeCell: null, focus: "canvas" });
}

async function leaveTextEditing() {
  if (ed().editing) {
    (document.activeElement as HTMLElement | null)?.blur();
    useEditor.setState({ editing: null });
  }
  await whenTextSaved();
  await seal();
}

const currentLayout = () => {
  const { documentPresentation: p, currentSlide: cur } = doc();
  const id = surfaceLayout(cur);
  return p?.theme.layouts.find((l) => l.id === id) ?? null;
};

/** Вставить макет после текущего и показать его. */
async function insertLayout(layout: Layout) {
  const p = doc().documentPresentation;
  if (!p) return;
  const cur = currentLayout();
  const index = cur ? p.theme.layouts.findIndex((l) => l.id === cur.id) + 1 : p.theme.layouts.length;
  const result = await execute({ type: "addLayout", layout, index });
  if (result) goToSlide(layoutSurface(layout.id));
}

/** «Новый макет слайда»: копия текущего макета, как в Keynote. */
export async function addLayout() {
  const p = doc().documentPresentation;
  const cur = currentLayout();
  if (!p || !cur) return;
  await insertLayout(copyLayout(cur, copyName(p, "Новый макет")));
}

export async function duplicateLayouts() {
  const p = doc().documentPresentation;
  const cur = currentLayout();
  if (!p || !cur) return;
  await insertLayout(copyLayout(cur, copyName(p, cur.name)));
}

export async function moveLayouts(surfaces: string[], toIndex: number) {
  const layouts = surfaces.map(surfaceLayout).filter((l): l is string => !!l);
  if (!layouts.length) return;
  const commands: Command[] = layouts.map((layout, i) => ({ type: "moveLayout", layout, toIndex: toIndex + i }));
  await execute(commands.length === 1 ? commands[0] : { type: "batch", label: "перемещение макетов", commands });
}

export async function renameLayout(layout: string, name: string) {
  const l = doc().documentPresentation?.theme.layouts.find((x) => x.id === layout);
  const trimmed = name.trim();
  if (!l || !trimmed || trimmed === l.name) return;
  await execute({ type: "setLayoutName", layout, name: trimmed });
}

/** Удаление спрашивает замену для слайдов на этом макете (окно в ui/LayoutMode). */
export function askDeleteLayout() {
  const layout = currentLayout();
  const p = doc().documentPresentation;
  if (!layout || !p) return;
  if (p.theme.layouts.length < 2) {
    useDocument.setState({ error: "В теме должен остаться хотя бы один макет" });
    return;
  }
  // Как в Keynote: макет без слайдов удаляется сразу, для занятого — выбор замены.
  const replacement = defaultReplacement(p, layout.id);
  if (!slidesOnLayout(p, layout.id) && replacement) return void deleteLayout(layout.id, replacement);
  useEditor.setState({ layoutDialog: { kind: "delete", layout: layout.id } });
}

export async function deleteLayout(layout: string, replacement: string) {
  useEditor.setState({ layoutDialog: null, selectedObjects: [] });
  await execute({ type: "deleteLayout", layout, replacement });
}

export async function setLayoutPlaceholder(kind: PlaceholderKind, visible: boolean) {
  const p = doc().documentPresentation;
  const layout = currentLayout();
  if (!p || !layout) return;
  const command = placeholderCommand(p, layout.id, kind, visible);
  if (command) await execute(command);
}

/** Кнопка «Макеты» панели: выбранным слайдам (или текущему) — этот макет, одним шагом отмены. */
export async function setSlidesLayout(layout: string) {
  const slides = selectedSlideIds();
  if (!slides.length) return;
  const commands: Command[] = slides.map((slide) => ({ type: "setSlideLayout", slide, layout }));
  await doc().execute(commands.length === 1 ? commands[0] : { type: "batch", label: "смену макета", commands });
}
