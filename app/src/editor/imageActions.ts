// Действия вкладки «Изображение» и режимы картинки на холсте: правка маски
// и Мгновенная альфа. Режим — здесь, а не в editorState: холст читает его
// через `useImageMode` и зовёт функции ниже (контракт — в описании режима).
import { open } from "@tauri-apps/plugin-dialog";
import { notifyConversionNotes } from "./conversionNotice";
import { create } from "zustand";

import type { Crop } from "../bindings/Crop";
import type { ImageAdjustments } from "../bindings/ImageAdjustments";
import type { SlideObject } from "../bindings/SlideObject";
import { core } from "../core/api";
import { errorMessage } from "../core/errors";
import { useDocument } from "../core/store";
import { IMAGE_EXTENSIONS, seal, selectedObjects, updateObjects } from "./actions";
import { editorApi } from "./editorApi";
import { useEditor } from "./editorState";
import {
  alphaCutAt,
  cropForImageRect,
  replacedImage,
  scaleImageInMask,
  setAdjustments,
  toleranceForDrag,
  withAdjustments,
  withAlphaCut,
  withLastAlphaCut,
  withoutAlpha,
  withBackgroundRemoved,
  withBackgroundRestored,
  type Rect,
} from "./logic/imageEdit";
import { latestOnly } from "./logic/latestOnly";

/** Режим картинки на холсте:
 *  * `mask` — «Редактировать маску»: рамка объекта — маска, картинку внутри
 *    двигают и масштабируют (`setMaskImageRect`, `setMaskScale`), рамку маски
 *    тянут обычными ручками; Готово — `finishImageMode()`.
 *  * `instantAlpha` — «Мгновенная альфа»: щелчок или протяжка по картинке
 *    (`alphaPointerDown` / `alphaPointerMove` / `alphaPointerUp`), «Сбросить» —
 *    `resetInstantAlpha`, «Готово» — `finishImageMode()`. */
export type ImageMode = { kind: "mask" | "instantAlpha"; object: string } | null;

interface ImageModeState {
  mode: ImageMode;
  /** Окно «Настройки изображения» открыто. */
  adjustOpen: boolean;
  /** «Удалить фон» доступен (macOS 14 или новее); `undefined` — ещё не спросили окно. */
  backgroundRemoval?: boolean;
}

export const useImageMode = create<ImageModeState>(() => ({ mode: null, adjustOpen: false }));

/** Спросить окно, умеет ли система вырезать предмет; не ответило — считаем, что нет. */
export async function loadBackgroundRemoval() {
  let available = false;
  try {
    available = await editorApi.backgroundRemovalAvailable();
  } catch {
    // Окно не ответило — вырезать нечем.
  }
  useImageMode.setState({ backgroundRemoval: available });
}

export function startImageMode(kind: "mask" | "instantAlpha", object: string) {
  useImageMode.setState({ mode: { kind, object } });
}

export function finishImageMode() {
  alphaDrag = null;
  if (useImageMode.getState().mode) useImageMode.setState({ mode: null });
  void seal();
}

export const toggleAdjustWindow = (open?: boolean) =>
  useImageMode.setState((s) => ({ adjustOpen: open ?? !s.adjustOpen }));

// Режим заканчивается, как в Keynote, когда картинку перестают выделять.
useEditor.subscribe((s) => {
  const mode = useImageMode.getState().mode;
  if (mode && !(s.selectedObjects.length === 1 && s.selectedObjects[0] === mode.object)) finishImageMode();
});

// ---------- Правки

/** Частые правки (ползунок, протяжка) — ядру только последняя из накопившихся. */
const sendLive = latestOnly((p: { ids: string[]; f: (o: SlideObject) => SlideObject; key: string; label: string }) =>
  updateObjects(p.f, { ids: p.ids, coalesceKey: p.key, label: p.label }),
);

/** Правка картинок: `final` — конец серии (отпустили ползунок), один шаг отмены. */
export async function editImages(ids: string[], field: string, f: (o: SlideObject) => SlideObject, final: boolean, label: string) {
  const key = `image-${field}:${ids.join(",")}`;
  await sendLive({ ids, f, key, label });
  if (final) {
    await sendLive.flush();
    await seal();
  }
}

export const adjust = (ids: string[], patch: Partial<ImageAdjustments>, final: boolean, label: string) =>
  editImages(ids, "adjust", (o) => withAdjustments(o, patch), final, label);

export const resetAdjustments = (ids: string[]) => editImages(ids, "reset", (o) => setAdjustments(o, null), true, "сброс изображения");

/** «Улучшить»: ядро считает уровни по гистограмме, остальные регулировки остаются. */
export async function enhance(objects: SlideObject[]) {
  const doc = useDocument.getState().doc;
  if (!doc) return;
  const found = await Promise.all(
    objects.map(async (o) => (o.content.type === "image" ? [o.id, await editorApi.imageEnhance(doc, o.content.media).catch(() => null)] as const : null)),
  );
  const auto = new Map(found.filter((x) => x && x[1]).map((x) => [x![0], x![1]!]));
  if (!auto.size) return;
  await editImages(
    [...auto.keys()],
    "enhance",
    (o) => {
      const a = auto.get(o.id)!;
      return withAdjustments(o, { blackLevel: a.blackLevel, whiteLevel: a.whiteLevel, shadows: a.shadows, saturation: a.saturation });
    },
    true,
    "Улучшить",
  );
}

/** Картинки, которые сейчас вырезаются: повторное нажатие не запускает второе вырезание. */
const cutting = new Set<string>();

/** «Удалить фон», как в Keynote: предмет остаётся, остальное прозрачное, и сразу
 *  открывается Мгновенная альфа — добрать цвета щелчком. Вырез — всегда из
 *  исходного файла. Отказ (предмет не найден, старая macOS, огромная картинка)
 *  показан сообщением, Мгновенная альфа всё равно открывается. */
export async function removeBackground(object: SlideObject) {
  const doc = useDocument.getState().doc;
  if (!doc || object.content.type !== "image" || cutting.has(object.id)) return;
  const source = object.content.originalMedia ?? object.content.media;
  cutting.add(object.id);
  try {
    const cut = await editorApi.imageRemoveBackground(doc, source);
    await editImages([object.id], "remove-background", (o) => withBackgroundRemoved(o, cut.id), true, "удаление фона");
  } catch (e) {
    useDocument.setState({ error: errorMessage(e) });
  } finally {
    cutting.delete(object.id);
  }
  startImageMode("instantAlpha", object.id);
}

/** «Сбросить фон»: вернуть исходный файл; Мгновенная альфа остаётся. */
export const resetBackground = (ids: string[]) => editImages(ids, "background-reset", withBackgroundRestored, true, "сброс фона");

/** «Сбросить» в полосе после «Удалить фон»: картинка как до удаления — исходный файл, без выбранных цветов. */
export const undoBackgroundRemoval = (object: string) =>
  editImages([object], "background-reset", (o) => withoutAlpha(withBackgroundRestored(o)), true, "сброс фона");

/** «Заменить»: выбрать файл тем же окном, что «Вставить → Выбрать…»; рамка, маска и стиль остаются. */
export async function replaceImage(object: SlideObject) {
  const doc = useDocument.getState().doc;
  if (!doc || object.content.type !== "image") return;
  const path = await open({ multiple: false, directory: false, filters: [{ name: "Картинки", extensions: IMAGE_EXTENSIONS }] });
  if (typeof path !== "string") return;
  try {
    const added = await core.addMedia(doc, path);
    await editImages([object.id], "replace", (o) => replacedImage(o, added.media, path), true, "замену изображения");
    notifyConversionNotes([added]);
  } catch (e) {
    useDocument.setState({ error: `Не удалось заменить картинку: ${String((e as { message?: string })?.message ?? e)}` });
  }
}

export const setDescription = (id: string, description: string) =>
  editImages([id], "alt", (o) => (o.content.type === "image" ? { ...o, content: { ...o.content, description } } : o), true, "Описание картинки");

// ---------- Маска (для холста)

/** Картинка внутри маски переехала или изменила размер (`r` — в точках слайда,
 *  без поворота рамки). Картинка остаётся не меньше маски. */
export const setMaskImageRect = (object: string, r: Rect, final: boolean) =>
  editImages([object], "mask", (o) => (o.content.type === "image" ? { ...o, content: { ...o.content, crop: cleanCrop(cropForImageRect(o.frame, r)) } } : o), final, "Маска");

/** Ползунок масштаба режима маски: 1 — картинка вписана в маску, как у Keynote. */
export const setMaskScale = (object: string, scale: number, final: boolean) =>
  editImages([object], "mask", (o) => (o.content.type === "image" ? { ...o, content: { ...o.content, crop: cleanCrop(scaleImageInMask(o.frame, o.content.crop, scale)) } } : o), final, "Маска");

const cleanCrop = (c: Crop) => (c.left || c.top || c.right || c.bottom ? c : undefined);

// ---------- Мгновенная альфа (для холста)

let alphaDrag: { object: string; x: number; y: number; everywhere: boolean } | null = null;

const objectById = (id: string) => selectedObjects().find((o) => o.id === id);

/** Нажали на картинку в режиме Мгновенной альфы. `local` — точка в рамке
 *  объекта без поворота (от левого верхнего угла рамки, в точках слайда);
 *  `everywhere` — нажата Option: этот цвет по всей картинке. */
export function alphaPointerDown(object: string, local: { x: number; y: number }, everywhere: boolean) {
  const o = objectById(object);
  if (!o) return;
  const at = alphaCutAt(o, local);
  alphaDrag = { object, x: local.x, y: local.y, everywhere };
  void editImages([object], "alpha", (x) => withAlphaCut(x, { ...at, tolerance: toleranceForDrag(0), everywhere }), false, "Мгновенная альфа");
}

/** Тянут мышью: допуск растёт с расстоянием (`distance` — в точках экрана). */
export function alphaPointerMove(distance: number) {
  const d = alphaDrag;
  const o = d && objectById(d.object);
  if (!d || !o) return;
  const at = alphaCutAt(o, d);
  void editImages([d.object], "alpha", (x) => withLastAlphaCut(x, { ...at, tolerance: toleranceForDrag(distance), everywhere: d.everywhere }), false, "Мгновенная альфа");
}

export function alphaPointerUp() {
  if (!alphaDrag) return;
  const id = alphaDrag.object;
  alphaDrag = null;
  void editImages([id], "alpha", (o) => o, true, "Мгновенная альфа");
}

export const resetInstantAlpha = (object: string) => editImages([object], "alpha-reset", withoutAlpha, true, "сброс Мгновенной альфы");
