// «Галерея изображений», как в Keynote 14.5: кадры в одной рамке, виден один.
// У видимого кадра подпись — подпись объекта (её правят прямо на слайде); при смене кадра
// в режиме «Своя для каждого изображения» подписи меняются местами — так же делает ядро
// (`SlideObject::show_gallery_image`).
import type { Build } from "../../bindings/Build";
import type { BuildEffect } from "../../bindings/BuildEffect";
import type { GalleryDirection } from "../../bindings/GalleryDirection";
import type { GalleryImage } from "../../bindings/GalleryImage";
import type { GalleryObject } from "../../bindings/GalleryObject";
import type { GalleryTransition } from "../../bindings/GalleryTransition";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import { moveBuild } from "./buildOrder";
import { newBuildId, plainText } from "./objects";

/** Длительность смены кадра галереи по умолчанию в Keynote 14.5 (0,5 с). */
export const GALLERY_TRANSITION_DEFAULT_MS = 500;
/** «Дистанция перемещения» по умолчанию в Keynote 14.5 (100 %). */
export const GALLERY_TRAVEL_DISTANCE_DEFAULT = 100;

export type GalleryTransitionKind = GalleryTransition["type"];

export function galleryTransitionOf(g: GalleryObject): GalleryTransition {
  return g.transition ?? { type: "appear" };
}

export function makeGalleryTransition(kind: GalleryTransitionKind, direction: GalleryDirection = "left"): GalleryTransition {
  switch (kind) {
    case "none":
      return { type: "none" };
    case "appear":
      return { type: "appear" };
    case "dissolve":
      return { type: "dissolve", durationMs: GALLERY_TRANSITION_DEFAULT_MS };
    case "fadeAndMove":
      return { type: "fadeAndMove", durationMs: GALLERY_TRANSITION_DEFAULT_MS, direction, travelDistance: GALLERY_TRAVEL_DISTANCE_DEFAULT };
    case "moveIn":
      return { type: "moveIn", durationMs: GALLERY_TRANSITION_DEFAULT_MS, direction };
  }
}

type Size = { width: number; height: number };

/** Подпись галереи: по центру под рамкой, 24 пт (замер k58). */
export function galleryCaptionText(text: string): TextContent {
  const t = plainText("caption", text);
  t.paragraphStyle = { align: "center" };
  t.charStyle = { ...t.charStyle, fontSize: 24 };
  t.insets = { top: 4, right: 4, bottom: 6, left: 4 };
  return t;
}

/** Нетронутая заготовка подписи: пустой текст, «Подпись» ядро рисует подсказкой только в редакторе. */
export function galleryCaptionPlaceholder(): TextContent {
  return galleryCaptionText("");
}

function newId(): string {
  return typeof crypto !== "undefined" && typeof crypto.randomUUID === "function"
    ? `o-${crypto.randomUUID().slice(0, 8)}`
    : `o-${Math.random().toString(36).slice(2, 10)}`;
}

/** Новая пустая галерея — как «Вставить › Галерея изображений» в Keynote 14.5:
 *  на слайде 1920×1080 рамка 1731×609 по центру, верх на 215; «Подпись» включена. */
export function createGalleryObject(slide: Size): SlideObject {
  const width = (slide.width * 1731) / 1920;
  const height = (slide.height * 609) / 1080;
  return {
    id: newId(),
    frame: { x: (slide.width - width) / 2, y: (slide.height * 215) / 1080, width, height, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    caption: galleryCaptionPlaceholder(),
    content: { type: "gallery", images: [], current: 0, captionPerImage: true },
  };
}

export function galleryOf(o: SlideObject): GalleryObject | null {
  return o.content.type === "gallery" ? o.content : null;
}

export function currentIndex(g: GalleryObject): number {
  return Math.min(g.current, Math.max(0, g.images.length - 1));
}

function withGallery(o: SlideObject, g: GalleryObject, caption: TextContent | undefined = o.caption): SlideObject {
  return { ...o, caption, content: { type: "gallery", ...g } };
}

/** Показать кадр `index`: со сменой подписей при «Своей для каждого изображения». */
export function setGalleryCurrent(o: SlideObject, index: number): SlideObject {
  const g = galleryOf(o);
  if (!g || index < 0 || index >= g.images.length) return o;
  const old = currentIndex(g);
  if (old === index || !g.captionPerImage || !o.caption) return withGallery(o, { ...g, current: index });
  const images = g.images.map((img, i) => {
    if (i === old) return { ...img, caption: o.caption };
    if (i === index) return { ...img, caption: undefined };
    return img;
  });
  return withGallery(o, { ...g, images, current: index }, g.images[index].caption ?? galleryCaptionPlaceholder());
}

/** Стрелки «назад» и «вперёд»: в пределах списка, без перехода по кругу. */
export function stepGallery(o: SlideObject, delta: -1 | 1): SlideObject {
  const g = galleryOf(o);
  if (!g) return o;
  const next = currentIndex(g) + delta;
  return next < 0 || next >= g.images.length ? o : setGalleryCurrent(o, next);
}

/** Добавить кадры в конец; видимым становится последний, как при вставке в выделенную галерею в Keynote. */
export function addGalleryImages(o: SlideObject, added: { media: string; fileName?: string }[]): SlideObject {
  const g = galleryOf(o);
  if (!g || !added.length) return o;
  const images: GalleryImage[] = [...g.images, ...added.map((a) => ({ media: a.media, description: "", ...(a.fileName ? { fileName: a.fileName } : {}) }))];
  return setGalleryCurrent(withGallery(o, { ...g, images }), images.length - 1);
}

/** Убрать кадр («−»); убрали видимый — виден следующий (у последнего — предыдущий). */
export function removeGalleryImage(o: SlideObject, index: number): SlideObject {
  const g = galleryOf(o);
  if (!g || index < 0 || index >= g.images.length) return o;
  const shown = currentIndex(g);
  if (index !== shown) {
    const images = g.images.filter((_, i) => i !== index);
    return withGallery(o, { ...g, images, current: index < shown ? shown - 1 : shown });
  }
  const next = index + 1 < g.images.length ? index + 1 : index - 1;
  const moved = next >= 0 ? setGalleryCurrent(o, next) : o;
  const mg = galleryOf(moved)!;
  const images = mg.images.filter((_, i) => i !== index);
  return withGallery(moved, { ...mg, images, current: Math.max(0, next > index ? index : next) });
}

/** Перетащить кадр в списке; видимым остаётся тот же кадр на новом месте. */
export function moveGalleryImage(o: SlideObject, from: number, to: number): SlideObject {
  const g = galleryOf(o);
  if (!g || from === to || from < 0 || to < 0 || from >= g.images.length || to >= g.images.length) return o;
  const images = [...g.images];
  const [img] = images.splice(from, 1);
  images.splice(to, 0, img);
  const s = currentIndex(g);
  const current = s === from ? to : from < s && s <= to ? s - 1 : to <= s && s < from ? s + 1 : s;
  return withGallery(o, { ...g, images, current });
}

/** «Описание изображения» кадра. */
export function setGalleryImageDescription(o: SlideObject, index: number, description: string): SlideObject {
  const g = galleryOf(o);
  if (!g || !g.images[index]) return o;
  return withGallery(o, { ...g, images: g.images.map((img, i) => (i === index ? { ...img, description } : img)) });
}

/** «Своя для каждого изображения» (true) или «Единая для всех изображений». */
export function setGalleryCaptionMode(o: SlideObject, perImage: boolean): SlideObject {
  const g = galleryOf(o);
  return g ? withGallery(o, { ...g, captionPerImage: perImage }) : o;
}

/** Эффект смены кадра галереи («Анимация › Действие»). */
export function setGalleryTransition(o: SlideObject, transition: GalleryTransition): SlideObject {
  const g = galleryOf(o);
  if (!g) return o;
  return withGallery(o, { ...g, transition });
}

function galleryBuildEffect(tr: GalleryTransition): BuildEffect {
  switch (tr.type) {
    case "dissolve":
      return { type: "dissolve" };
    case "fadeAndMove":
      return { type: "fadeAndMove", direction: tr.direction };
    case "moveIn":
      return { type: "moveIn", direction: tr.direction, bounce: false };
    default:
      return { type: "appear" };
  }
}

function galleryBuildDurationMs(tr: GalleryTransition): number {
  return tr.type === "none" || tr.type === "appear" ? 0 : tr.durationMs;
}

/** Все сборки смены кадров галереи в списке сборок слайда (`phase: "action"`), в порядке их показа. */
export function galleryActionBuildsOf(builds: readonly Build[], objectId: string): Build[] {
  return builds.filter((b) => b.object === objectId && b.phase === "action");
}

/** Первая сборка смены кадра галереи в списке сборок слайда (`phase: "action"`). */
export function galleryActionBuildOf(builds: readonly Build[], objectId: string): Build | undefined {
  return builds.find((b) => b.object === objectId && b.phase === "action");
}

/** Номер шага (с 0) конкретной сборки смены кадра среди всех `action`-сборок этой галереи. */
export function galleryStepIndexOf(builds: readonly Build[], build: Build): number {
  let step = 0;
  for (const b of builds) {
    if (b.object === build.object && b.phase === "action") {
      if (b.id === build.id) return step;
      step++;
    }
  }
  return 0;
}

/** Строка смены кадра, которую Keynote 14.5 выделяет у галереи: та, что уводит с видимого кадра.
 *  На последнем кадре такой строки нет. */
export function galleryRowOfShownFrame(builds: readonly Build[], object: SlideObject): Build | null {
  const g = galleryOf(object);
  if (!g) return null;
  return galleryActionBuildsOf(builds, object.id)[currentIndex(g)] ?? null;
}

/** Сборка смены кадра галереи (строка кадра в окне «Порядок»). */
export function isGalleryStepBuild(build: Build, object: SlideObject | undefined): boolean {
  return build.phase === "action" && !!object && galleryOf(object) !== null;
}

/** Удалить строку из окна «Порядок» (клавиша Delete), как Keynote 14.5: строка кадра галереи
 *  убирает всё действие галереи — все её строки, эффект становится «Нет»; другие строки удаляются по одной. */
export function deleteBuildRow(slide: Slide, buildId: string): { builds: Build[]; object?: SlideObject } | null {
  const build = slide.builds.find((b) => b.id === buildId);
  if (!build) return null;
  const object = slide.objects.find((o) => o.id === build.object);
  if (object && isGalleryStepBuild(build, object)) {
    return {
      builds: slide.builds.filter((b) => !(b.object === object.id && b.phase === "action")),
      object: setGalleryTransition(object, { type: "none" }),
    };
  }
  return { builds: slide.builds.filter((b) => b.id !== buildId) };
}

/** Создать сборку смены кадра галереи для размещения в `slide.builds`. */
export function makeGalleryActionBuild(objectId: string, transition: GalleryTransition): Build {
  return {
    id: newBuildId(),
    object: objectId,
    phase: "action",
    effect: galleryBuildEffect(transition),
    trigger: { type: "onClick" },
    durationMs: galleryBuildDurationMs(transition),
    delivery: "allAtOnce",
  };
}

/** Синхронизировать отдельные сборки смены кадров галереи в `slide.builds` (по одной на каждый
 *  переход между соседними кадрами, всего `images.length - 1`, как в Keynote 14.5):
 *  «Нет» (или < 2 кадров) убирает все сборки галереи; иначе существующие обновляются на месте
 *  (сохраняя `id`, позицию и `trigger`), недостающие вставляются сразу после последней существующей
 *  сборки галереи (или в конец списка), лишние хвостовые удаляются. */
export function syncGalleryBuilds(builds: readonly Build[], object: SlideObject, transition: GalleryTransition): Build[] | null {
  const g = galleryOf(object);
  if (!g) return null;
  const need = transition.type === "none" || g.images.length < 2 ? 0 : g.images.length - 1;
  const positions: number[] = [];
  for (let i = 0; i < builds.length; i++) {
    if (builds[i].object === object.id && builds[i].phase === "action") positions.push(i);
  }
  if (need === 0) {
    return positions.length ? builds.filter((b) => !(b.object === object.id && b.phase === "action")) : null;
  }
  const effect = galleryBuildEffect(transition);
  const effectJson = JSON.stringify(effect);
  const durationMs = galleryBuildDurationMs(transition);
  let changed = false;
  const next = builds.slice();
  const keepCount = Math.min(positions.length, need);
  for (let k = 0; k < keepCount; k++) {
    const pos = positions[k];
    const cur = next[pos];
    if (cur.durationMs !== durationMs || JSON.stringify(cur.effect) !== effectJson) {
      next[pos] = { ...cur, effect, durationMs };
      changed = true;
    }
  }
  if (positions.length > need) {
    let kept = 0;
    const trimmed = next.filter((b) => {
      if (b.object === object.id && b.phase === "action") {
        kept++;
        return kept <= need;
      }
      return true;
    });
    return trimmed;
  }
  if (positions.length < need) {
    const add = need - positions.length;
    const insertAt = positions.length ? positions[positions.length - 1] + 1 : next.length;
    const extras = Array.from({ length: add }, () => makeGalleryActionBuild(object.id, transition));
    next.splice(insertAt, 0, ...extras);
    return next;
  }
  return changed ? next : null;
}

/** Переставить конкретную сборку смены кадра галереи (`buildId`, либо первую) на позицию `toIndex`
 *  в списке сборок слайда (как `moveBuild`). Если в старом файле сборок ещё не было, они
 *  материализуются по числу смен кадров. */
export function reorderGalleryBuild(builds: readonly Build[], object: SlideObject, toIndex: number, buildId?: string): Build[] {
  const g = galleryOf(object);
  if (!g || g.images.length < 2) return builds.slice();
  const tr = galleryTransitionOf(g);
  if (tr.type === "none") return builds.slice();
  const base = syncGalleryBuilds(builds, object, tr) ?? builds.slice();
  const from = buildId
    ? base.findIndex((b) => b.id === buildId)
    : base.findIndex((b) => b.object === object.id && b.phase === "action");
  if (from < 0) return base;
  return moveBuild(base, from, toIndex);
}
