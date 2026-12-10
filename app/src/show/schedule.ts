// Расписание появления объектов на слайде: какие анимации идут по какому
// щелчку и когда внутри шага. Чистые функции — без DOM.
import type { Build } from "../bindings/Build";
import type { BuildEffect } from "../bindings/BuildEffect";
import type { BuildPhase } from "../bindings/BuildPhase";
import type { BuildTrigger } from "../bindings/BuildTrigger";
import type { ChartKind } from "../bindings/ChartKind";
import type { GalleryTransition } from "../bindings/GalleryTransition";
import type { TextAnimation } from "../bindings/TextAnimation";
import type { TextContent } from "../bindings/TextContent";
import type { TextUnit } from "../bindings/TextUnit";
import type { ObjectId, Slide, SlideObject } from "../core/types";

/** Что анимируется: объект целиком или один его абзац. */
export interface BuildTarget {
  object: ObjectId;
  paragraph?: number;
  /** Ячейка таблицы «строка,столбец» (левый верхний угол). */
  cell?: string;
  /** Часть диаграммы: `bg` фон, `sNcK` элемент, `sN-` линия серии (как `Build::chart_steps`); `iK` — кадр галереи. */
  part?: string;
}

export interface ScheduledAnimation {
  target: BuildTarget;
  phase: BuildPhase;
  effect: BuildEffect;
  /** Начало от начала шага, мс. */
  startMs: number;
  durationMs: number;
  /** Для действия — его номер среди действий объекта (по порядку сборок). */
  actionIndex?: number;
  /** Текст по словам или буквам: пауза между началами единиц и длительность одной. */
  text?: { unit: Exclude<TextUnit, "object">; staggerMs: number; unitMs: number };
  /** Анимация смены кадра «Галереи изображений» (положение и ширина рамки для расчёта сдвига до края слайда). */
  gallery?: { transition: GalleryTransition; x: number; width: number };
}

/** Объект с действиями: откуда считать поворот и масштаб, его непрозрачность и все его действия по порядку. */
export interface Actor {
  center: { x: number; y: number };
  baseOpacity: number;
  actions: BuildEffect[];
}

/** «По выделенному пункту»: прежний пункт гаснет, пока появляется новый. */
export interface ScheduledDim {
  target: BuildTarget;
  startMs: number;
  durationMs: number;
}

/** Насколько видны приглушённые пункты. */
export const DIMMED_OPACITY = 0.35;

export interface ClickStep {
  /** Идёт сам сразу после входа на слайд, без щелчка. */
  auto: boolean;
  animations: ScheduledAnimation[];
  /** Пункты, которые гаснут на этом шаге. */
  dims?: ScheduledDim[];
  /** Когда закончится последняя анимация шага, мс. */
  durationMs: number;
}

export interface SlideSchedule {
  steps: ClickStep[];
  /** Цели, скрытые до своего первого появления. */
  initiallyHidden: BuildTarget[];
  /** Объекты с действиями. */
  actors: Map<ObjectId, Actor>;
}

export const targetKey = (t: BuildTarget) =>
  t.part !== undefined ? `${t.object}$${t.part}` : t.cell !== undefined ? `${t.object}@${t.cell}` : t.paragraph === undefined ? t.object : `${t.object}#${t.paragraph}`;

/** Текст объекта: надпись или фигура с текстом. */
function bodyText(object: SlideObject): TextContent | undefined {
  const c = object.content;
  return c.type === "text" ? c.text : c.type === "shape" ? (c.text ?? undefined) : undefined;
}

/** Номера непустых абзацев текстового объекта (пустые строки не анимируются отдельно). */
function paragraphIndexes(object: SlideObject): number[] | null {
  const text = bodyText(object);
  if (!text) return null;
  const paragraphs = text.body.paragraphs;
  return paragraphs.flatMap((p, i) => (p.runs.some((r) => r.text.trim() !== "") ? [i] : []));
}

interface Unit {
  target: BuildTarget;
  build: Build;
  trigger: BuildTrigger;
  /** Пункты прошлого шага, которые гаснут вместе с появлением этого. */
  dims?: BuildTarget[];
  /** Эффект смены кадра «Галереи изображений». */
  gallery?: { transition: GalleryTransition; x: number; width: number };
}

const BY_PARAGRAPH = new Set<Build["delivery"]>(["byParagraph", "byParagraphGroup", "byHighlightedParagraph"]);

/** Шаги появления по пунктам (как `Build::paragraph_steps` в модели): в режиме групп
 *  подпункты идут вместе со своим пунктом; диапазон оставляет только шаги с N по M. */
export function paragraphSteps(build: Build, object: SlideObject): number[][] {
  const text = bodyText(object);
  if (build.phase === "action" || !BY_PARAGRAPH.has(build.delivery) || !text) return [];
  const paragraphs = text.body.paragraphs;
  const steps: number[][] = [];
  let headLevel = 0;
  for (const i of paragraphIndexes(object) ?? []) {
    const level = paragraphs[i].level;
    if (build.delivery === "byParagraphGroup" && steps.length > 0 && level > headLevel) {
      steps[steps.length - 1].push(i);
    } else {
      steps.push([i]);
      headLevel = level;
    }
  }
  const range = build.range;
  if (!range) return steps;
  const first = Math.max(range.first, 1) - 1;
  const last = Math.min(range.last, steps.length);
  return first < last ? steps.slice(first, last) : [];
}

/** Левые верхние углы ячеек таблицы по порядку чтения (как `TableObject::cell_origins`). */
function cellOrigins(object: SlideObject): [number, number][] {
  if (object.content.type !== "table") return [];
  const { rows, columns } = object.content;
  const taken = rows.map(() => columns.map(() => false));
  const out: [number, number][] = [];
  rows.forEach((row, r) => {
    let c = 0;
    for (const cell of row.cells) {
      while (c < columns.length && taken[r][c]) c++;
      if (c >= columns.length) break;
      const cEnd = Math.min(c + Math.max(1, cell.colSpan), columns.length);
      const rEnd = Math.min(r + Math.max(1, cell.rowSpan), rows.length);
      for (let rr = r; rr < rEnd; rr++) for (let cc = c; cc < cEnd; cc++) taken[rr][cc] = true;
      out.push([r, c]);
      c = cEnd;
    }
  });
  return out;
}

/** Шаги таблицы по строкам, столбцам или ячейкам (как `Build::table_steps`): ячейки шага «строка,столбец». */
export function tableSteps(build: Build, object: SlideObject): string[][] {
  const d = build.delivery;
  if (build.phase === "action" || object.content.type !== "table" || (d !== "byRow" && d !== "byColumn" && d !== "byCell")) return [];
  const cells = cellOrigins(object);
  const lines = d === "byRow" ? object.content.rows.length : object.content.columns.length;
  let steps: [number, number][][] =
    d === "byCell" ? cells.map((c) => [c]) : Array.from({ length: lines }, (_, k) => cells.filter((c) => c[d === "byRow" ? 0 : 1] === k));
  steps = steps.filter((s) => s.length > 0);
  const range = build.range;
  if (range) {
    const first = Math.max(range.first, 1) - 1;
    const last = Math.min(range.last, steps.length);
    steps = first < last ? steps.slice(first, last) : [];
  }
  return steps.map((s) => s.map(([r, c]) => `${r},${c}`));
}

const AXIS_CHART_DELIVERIES: Build["delivery"][] = ["allAtOnce", "backgroundFirst", "bySeries", "byCategory", "bySeriesElement", "byCategoryElement"];

/** Подачи диаграммы, как у Keynote (`BuildDelivery::chart_options`): у круговой и кольцевой — «По сегментам». */
export function chartDeliveries(kind: ChartKind): Build["delivery"][] {
  return kind === "pie" || kind === "donut" ? ["allAtOnce", "bySegment"] : AXIS_CHART_DELIVERIES;
}

/** Шаги диаграммы по частям (как `Build::chart_steps`): фон, затем элементы серий и наборов; линия серии — с её первым элементом. */
export function chartSteps(build: Build, object: SlideObject): string[][] {
  const d = build.delivery;
  if (build.phase === "action" || object.content.type !== "chart" || d === "allAtOnce" || !chartDeliveries(object.content.kind).includes(d)) return [];
  const chart = object.content;
  const round = chart.kind === "pie" || chart.kind === "donut";
  const xy = chart.kind === "scatter" || chart.kind === "bubble";
  const series = round ? Math.min(1, chart.series.length) : chart.series.length;
  const sets = Math.max(0, ...chart.series.map((s) => s.values.length), xy ? 0 : chart.categories.length);
  const present = (s: number, k: number) => {
    const v = chart.series[s].values[k];
    return v !== null && v !== undefined && (!round || v > 0);
  };
  const seen = new Set<number>();
  const parts = (pairs: [number, number][]) =>
    pairs.filter(([s, k]) => present(s, k)).flatMap(([s, k]) => {
      const keys = [`s${s}c${k}`];
      if (!seen.has(s)) {
        seen.add(s);
        keys.push(`s${s}-`);
      }
      return keys;
    });
  const range = (n: number) => Array.from({ length: n }, (_, i) => i);
  const bySeries = (s: number) => range(sets).map((k): [number, number] => [s, k]);
  const bySet = (k: number) => range(series).map((s): [number, number] => [s, k]);
  let steps: string[][] = [["bg"]];
  if (d === "backgroundFirst") steps.push(parts(range(series).flatMap(bySeries)));
  else if (d === "bySeries") steps.push(...range(series).map((s) => parts(bySeries(s))));
  else if (d === "byCategory") steps.push(...range(sets).map((k) => parts(bySet(k))));
  else if (d === "bySeriesElement") steps.push(...range(series).flatMap(bySeries).map((p) => parts([p])));
  else if (d === "byCategoryElement") steps.push(...range(sets).flatMap(bySet).map((p) => parts([p])));
  else {
    // У круговой фон (легенда, название) приходит с первой долей.
    steps.push(...range(sets).map((k) => parts([[0, k]])));
    steps = steps.filter((s) => s.length > 0);
    if (steps.length > 1) steps = [[...steps[0], ...steps[1]], ...steps.slice(2)];
  }
  steps = steps.filter((s) => s.length > 0);
  const r = build.range;
  if (!r) return steps;
  const first = Math.max(r.first, 1) - 1;
  const last = Math.min(r.last, steps.length);
  return first < last ? steps.slice(first, last) : [];
}

/** Build «по пунктам» раскладывается на щелчки: первый абзац шага — по щелчку, его подпункты — вместе с ним. */
function expand(build: Build, object: SlideObject): Unit[] {
  const parts = chartSteps(build, object);
  if (parts.length > 0)
    return parts.flatMap((step, si) =>
      step.map((part, pi): Unit => ({
        target: { object: build.object, part },
        build,
        trigger: pi > 0 ? { type: "withPrevious" } : si === 0 ? build.trigger : { type: "onClick" },
      })),
    );
  const cells = tableSteps(build, object);
  if (cells.length > 0)
    return cells.flatMap((step, si) =>
      step.map((cell, ci): Unit => ({
        target: { object: build.object, cell },
        build,
        trigger: ci > 0 ? { type: "withPrevious" } : si === 0 ? build.trigger : { type: "onClick" },
      })),
    );
  const steps = paragraphSteps(build, object);
  if (steps.length === 0) return [{ target: { object: build.object }, build, trigger: build.trigger }];
  const highlighted = build.delivery === "byHighlightedParagraph" && build.phase === "in";
  return steps.flatMap((step, si) =>
    step.map((paragraph, pi): Unit => ({
      target: { object: build.object, paragraph },
      build,
      trigger: pi > 0 ? { type: "withPrevious" } : si === 0 ? build.trigger : { type: "onClick" },
      ...(highlighted && si > 0 && pi === 0 ? { dims: steps[si - 1].map((p) => ({ object: build.object, paragraph: p })) } : {}),
    })),
  );
}

/** Эффекты запуска и остановки фильма/аудио не скрывают объект и срабатывают мгновенно (как в Keynote). */
export const MEDIA_PLAYBACK_EFFECTS: readonly BuildEffect["type"][] = ["startMovie", "stopMovie", "startAudio", "stopAudio"];

export function isMediaPlaybackEffect(e: BuildEffect): boolean {
  return MEDIA_PLAYBACK_EFFECTS.includes(e.type);
}

const effectiveDuration = (b: Build) => (b.effect.type === "appear" || isMediaPlaybackEffect(b.effect) ? 0 : Math.max(0, b.durationMs));

/** Расписание единиц текста: при заданной задержке — шаг по ней, иначе единицы укладываются в долю `spanShare` длительности, и каждая идёт долю `unitShare`. */
export function unitTiming(t: TextAnimation, durationMs: number, units: number, unitShare = 0.5, spanShare = 1): { staggerMs: number; unitMs: number; totalMs: number } {
  const gaps = Math.max(0, units - 1);
  if (t.delayMs !== undefined) return { staggerMs: t.delayMs, unitMs: durationMs, totalMs: durationMs + gaps * t.delayMs };
  // Допуск: доля из деления (2000 × 0,45 = 899,99…) не должна терять миллисекунду.
  const unitMs = gaps === 0 ? durationMs : Math.floor(durationMs * unitShare + 1e-6);
  return { staggerMs: gaps === 0 ? 0 : Math.max(0, Math.floor((durationMs * spanShare - unitMs) / gaps)), unitMs, totalMs: durationMs };
}

/** Сколько слов или букв (без пробелов) в абзаце или во всём тексте объекта. */
function unitCount(object: SlideObject, paragraph: number | undefined, unit: TextUnit): number {
  const text = bodyText(object);
  if (!text) return 0;
  const paragraphs = text.body.paragraphs;
  const texts = (paragraph === undefined ? paragraphs : [paragraphs[paragraph]]).map((p) => (p?.runs ?? []).map((r) => r.text).join(""));
  return texts.reduce((n, t) => n + (unit === "word" ? t.split(/\s+/).filter(Boolean).length : [...t.replace(/\s+/g, "")].length), 0);
}

/** Текстовые эффекты Keynote («Клавиатура», «Мерцание», «Сверкание»): только для текста. */
export const TEXT_EFFECTS: readonly BuildEffect["type"][] = ["keyboard", "shimmer", "sparkle"];
/** Эффекты, которые у Keynote всегда идут по буквам: текстовые и «Прилет». */
export const LETTER_EFFECTS: readonly BuildEffect["type"][] = [...TEXT_EFFECTS, "flyIn", "orbital", "spinAndScale"];
/** Эффекты без выбора «Анимация текста» у Keynote: по буквам, «Жалюзи» (K80) и «Прорисовка линии» (K14.5). */
export const NO_TEXT_CHOICE: readonly BuildEffect["type"][] = [...LETTER_EFFECTS, "blinds", "lineDraw"];

/**
 * Темп «Клавиатуры» на показе Keynote (K71, обычная скорость, 3 и 6 с): первая буква — к ~0,15 с,
 * последняя — за ~1,25 с до конца, но не раньше 60 % длительности; курсор гаснет за ~0,55 с до конца.
 */
export function keyboardPace(durationMs: number): { leadMs: number; typingEndMs: number; cursorEndMs: number } {
  const typingEndMs = Math.round(Math.max(durationMs * 0.6, durationMs - 1250));
  return {
    leadMs: Math.round(Math.min(150, durationMs * 0.05)),
    typingEndMs,
    cursorEndMs: Math.round(Math.max(durationMs - 550, (typingEndMs + durationMs) / 2)),
  };
}

/** «Сверкание» на показе Keynote (K66): волна открывает текст за первые ~55% длительности. */
const SPARKLE_SPAN_SHARE = 0.55;

/** «Прилет» на показе Keynote (15 букв за 4 с): буква летит ~1 с, все сели к ~3,2 с. */
const FLY_IN_SPAN_SHARE = 0.8;
const FLY_IN_UNIT_SHARE = 0.25;

/** Доля длительности, за которую открываются все единицы текста; остаток — пауза до конца эффекта. */
export function spanShare(effect: BuildEffect["type"]): number {
  return effect === "sparkle" ? SPARKLE_SPAN_SHARE : effect === "flyIn" ? FLY_IN_SPAN_SHARE : 1;
}

/**
 * Доля длительности на одну букву: «Клавиатура» — остаток после печати (`keyboardPace`),
 * «Сверкание» открывает текст узкой волной, остальные — половина.
 */
export function unitShare(effect: BuildEffect["type"], units: number, durationMs: number): number {
  if (effect === "keyboard") {
    if (units <= 1 || durationMs <= 0) return 1;
    const pace = keyboardPace(durationMs);
    return 1 - (pace.typingEndMs - pace.leadMs) / durationMs;
  }
  if (effect === "sparkle") return 0.12;
  if (effect === "flyIn") return FLY_IN_UNIT_SHARE;
  // «По кругу»: все буквы кружат разом всю длительность.
  if (effect === "orbital") return 1;
  return 0.5;
}

/** Подача текста на показе (как `Build::effective_text_animation` в модели). */
export function effectiveTextAnimation(b: Build): TextAnimation | undefined {
  if (b.phase === "action") return undefined;
  if (LETTER_EFFECTS.includes(b.effect.type)) {
    const delayMs = b.textAnimation?.delayMs;
    return delayMs === undefined ? { unit: "character" } : { unit: "character", delayMs };
  }
  if (NO_TEXT_CHOICE.includes(b.effect.type)) return undefined;
  return b.textAnimation?.unit === "object" ? undefined : b.textAnimation;
}

/** Длительность анимации цели и, для текста по словам и буквам, расписание единиц. */
function unitPlan(unit: Unit, object: SlideObject | undefined): { durationMs: number; text?: ScheduledAnimation["text"] } {
  const duration = effectiveDuration(unit.build);
  const t = effectiveTextAnimation(unit.build);
  if (!t || t.unit === "object" || !object || !bodyText(object)) return { durationMs: duration };
  const count = unitCount(object, unit.target.paragraph, t.unit);
  const timing = unitTiming(t, duration, count, unitShare(unit.build.effect.type, count, duration), spanShare(unit.build.effect.type));
  return { durationMs: timing.totalMs, text: { unit: t.unit, staggerMs: timing.staggerMs, unitMs: timing.unitMs } };
}

/** Ключ предпросмотра смены кадра галереи для `previewBuilds(slide.id, [galleryPreviewId(obj.id)])`. */
export const galleryPreviewId = (objectId: ObjectId): string => `__gallery-preview-${objectId}`;

function galleryTransitionDurationMs(tr: GalleryTransition): number {
  return tr.type === "none" || tr.type === "appear" ? 0 : tr.durationMs;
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

function makeGalleryStepUnits(
  obj: SlideObject,
  k: number,
  trigger: Unit["trigger"],
  buildId?: string,
): Unit[] {
  if (obj.content.type !== "gallery" || obj.content.images.length < 2 || k < 1 || k >= obj.content.images.length) return [];
  const tr: GalleryTransition = obj.content.transition ?? { type: "appear" };
  if (tr.type === "none") return [];
  const durationMs = galleryTransitionDurationMs(tr);
  const effect = galleryBuildEffect(tr);
  const x = obj.frame?.x ?? 94.5;
  const width = obj.frame?.width ?? 1731;
  const gallery = tr.type === "appear" ? undefined : { transition: tr, x, width };
  const id = buildId ?? `__gallery-${obj.id}-${k}`;
  const frame = (i: number, phase: BuildPhase, frameTrigger: Unit["trigger"]): Unit => ({
    target: { object: obj.id, part: `i${i}` },
    build: { id, object: obj.id, phase, effect, durationMs, trigger: frameTrigger, delivery: "allAtOnce" },
    trigger: frameTrigger,
    gallery,
  });
  return [frame(k, "in", trigger), frame(k - 1, "out", { type: "withPrevious" })];
}

function pushGalleryUnits(units: Unit[], obj: SlideObject, previewOnly: boolean): void {
  if (obj.content.type !== "gallery" || obj.content.images.length < 2) return;
  const count = previewOnly ? Math.min(obj.content.images.length, 2) : obj.content.images.length;
  for (let k = 1; k < count; k++) {
    units.push(...makeGalleryStepUnits(obj, k, { type: "onClick" }));
  }
}

export function buildSchedule(slide: Slide): SlideSchedule {
  return buildScheduleWithOptions(slide, true);
}

function buildScheduleWithOptions(
  slide: Slide,
  includeImplicitMedia: boolean,
  previewGalleryIds?: Set<string>,
  galleryStepByBuildId?: Map<string, number>,
): SlideSchedule {
  const objects = new Map(slide.objects.map((o) => [o.id, o]));
  const galleryStepCount = new Map<string, number>();
  const previewGalleryFirstFrom = new Map<string, number>();
  const units = slide.builds.flatMap((b) => {
    const object = objects.get(b.object);
    if (!object) return [];
    if (object.content.type === "gallery" && b.phase === "action") {
      const k = galleryStepByBuildId?.get(b.id) ?? (galleryStepCount.get(object.id) ?? 0) + 1;
      galleryStepCount.set(object.id, k);
      const stepUnits = makeGalleryStepUnits(object, k, b.trigger, b.id);
      if (stepUnits.length && !previewGalleryFirstFrom.has(object.id)) {
        previewGalleryFirstFrom.set(object.id, k - 1);
      }
      return stepUnits;
    }
    return expand(b, object);
  });

  // Видео и аудио без явной сборки запуска получают неявный шаг по щелчку (как в Keynote 14).
  if (includeImplicitMedia) {
    const explicitStart = new Set(
      slide.builds
        .filter((b) => b.effect.type === "startMovie" || b.effect.type === "startAudio")
        .map((b) => b.object),
    );
    for (const obj of slide.objects) {
      if (obj.content.type !== "video" && obj.content.type !== "audio") continue;
      if (explicitStart.has(obj.id)) continue;
      const effect: BuildEffect = obj.content.type === "video" ? { type: "startMovie" } : { type: "startAudio" };
      units.push({
        target: { object: obj.id },
        build: {
          id: `__implicit-media-${obj.id}`,
          object: obj.id,
          phase: "in",
          effect,
          durationMs: 0,
          trigger: { type: "onClick" },
          delivery: "allAtOnce",
        },
        trigger: { type: "onClick" },
      });
    }
  }

  // Галерея листается щелчками: если в `slide.builds` нет явных сборок смены кадра (старые файлы),
  // добавляем все шаги в конец после сборок слайда («Появление» по умолчанию; «Нет» не листает). Кадры — части `iK`.
  if (includeImplicitMedia) {
    for (const obj of slide.objects) {
      if (!galleryStepCount.has(obj.id)) pushGalleryUnits(units, obj, false);
    }
  } else if (previewGalleryIds && previewGalleryIds.size > 0) {
    for (const obj of slide.objects) {
      if (!galleryStepCount.has(obj.id) && previewGalleryIds.has(galleryPreviewId(obj.id))) {
        pushGalleryUnits(units, obj, true);
        if (!previewGalleryFirstFrom.has(obj.id)) previewGalleryFirstFrom.set(obj.id, 0);
      }
    }
  }

  const steps: ClickStep[] = [];
  const actors = new Map<ObjectId, Actor>();
  let prevStart = 0;
  let prevEnd = 0;
  for (const unit of units) {
    const plan = unitPlan(unit, objects.get(unit.build.object));
    const duration = unit.gallery ? unit.build.durationMs : plan.durationMs;
    let start: number;
    if (unit.trigger.type === "onClick" || steps.length === 0) {
      steps.push({ auto: unit.trigger.type !== "onClick", animations: [], durationMs: 0 });
      start = unit.trigger.type === "afterPrevious" ? unit.trigger.delayMs : 0;
    } else if (unit.trigger.type === "withPrevious") {
      start = prevStart;
    } else {
      start = prevEnd + unit.trigger.delayMs;
    }
    const step = steps[steps.length - 1];
    const animation: ScheduledAnimation = { target: unit.target, phase: unit.build.phase, effect: unit.build.effect, startMs: start, durationMs: duration };
    if (plan.text) animation.text = plan.text;
    if (unit.gallery) animation.gallery = unit.gallery;
    if (unit.build.phase === "action") {
      const object = objects.get(unit.build.object)!;
      const actor = actors.get(object.id) ?? actorOf(object);
      actors.set(object.id, actor);
      animation.actionIndex = actor.actions.length;
      actor.actions.push(unit.build.effect);
    }
    step.animations.push(animation);
    if (unit.dims) (step.dims ??= []).push(...unit.dims.map((target) => ({ target, startMs: start, durationMs: duration })));
    step.durationMs = Math.max(step.durationMs, start + duration);
    prevStart = start;
    prevEnd = start + duration;
  }

  const firstPhase = new Map<string, { target: BuildTarget; phase: BuildPhase }>();
  for (const unit of units) {
    if (unit.build.phase === "action" || isMediaPlaybackEffect(unit.build.effect)) continue;
    const key = targetKey(unit.target);
    if (!firstPhase.has(key)) firstPhase.set(key, { target: unit.target, phase: unit.build.phase });
  }
  const initiallyHidden = [...firstPhase.values()].filter((f) => f.phase === "in").map((f) => f.target);
  if (!includeImplicitMedia && previewGalleryFirstFrom.size > 0) {
    const hiddenKeys = new Set(initiallyHidden.map(targetKey));
    for (const [objId, visibleIdx] of previewGalleryFirstFrom) {
      const obj = objects.get(objId);
      if (!obj || obj.content.type !== "gallery") continue;
      for (let i = 0; i < obj.content.images.length; i++) {
        if (i === visibleIdx) continue;
        const target: BuildTarget = { object: objId, part: `i${i}` };
        const key = targetKey(target);
        if (!hiddenKeys.has(key)) {
          hiddenKeys.add(key);
          initiallyHidden.push(target);
        }
      }
    }
  }
  return { steps, initiallyHidden, actors };
}

function actorOf(o: SlideObject): Actor {
  const f = o.frame;
  return { center: { x: f.x + f.width / 2, y: f.y + f.height / 2 }, baseOpacity: o.opacity, actions: [] };
}

/** «Просмотреть»: только выбранные анимации слайда, все шаги подряд без щелчков.
 *  Объекты без выбранных анимаций стоят, как на холсте. */
export function previewSchedule(slide: Slide, buildIds: string[]): SlideSchedule {
  const picked = new Set(buildIds);
  const objects = new Map(slide.objects.map((o) => [o.id, o]));
  const stepByBuildId = new Map<string, number>();
  const counts = new Map<string, number>();
  for (const b of slide.builds) {
    const obj = objects.get(b.object);
    if (obj?.content.type === "gallery" && b.phase === "action") {
      const k = (counts.get(obj.id) ?? 0) + 1;
      counts.set(obj.id, k);
      stepByBuildId.set(b.id, k);
    }
  }
  const schedule = buildScheduleWithOptions(
    { ...slide, builds: slide.builds.filter((b) => picked.has(b.id)) },
    false,
    picked,
    stepByBuildId,
  );
  for (const step of schedule.steps) step.auto = true;
  return schedule;
}

/** После исчезновения объект скрыт; после «Дрейфа» тоже: он проплывает слайд насквозь (как у Keynote). */
export function leavesHidden(effect: BuildEffect, phase: BuildPhase): boolean {
  return phase === "out" || (phase === "in" && effect.type === "drift");
}

/** Ключи целей, скрытых после того, как сыграно `stepsDone` шагов. */
export function hiddenAfter(schedule: SlideSchedule, stepsDone: number): Set<string> {
  const hidden = new Set(schedule.initiallyHidden.map(targetKey));
  for (const step of schedule.steps.slice(0, stepsDone)) {
    for (const a of [...step.animations].sort((x, y) => x.startMs + x.durationMs - (y.startMs + y.durationMs))) {
      if (a.phase === "action" || isMediaPlaybackEffect(a.effect)) continue;
      if (leavesHidden(a.effect, a.phase)) hidden.add(targetKey(a.target));
      else hidden.delete(targetKey(a.target));
    }
  }
  return hidden;
}

/** Ключи пунктов, приглушённых после того, как сыграно `stepsDone` шагов. */
export function dimmedAfter(schedule: SlideSchedule, stepsDone: number): Set<string> {
  return new Set(schedule.steps.slice(0, stepsDone).flatMap((s) => (s.dims ?? []).map((d) => targetKey(d.target))));
}

/** С какого шага слайд «стоит» после входа: шаги без щелчка уже сыграны. */
export function restingStep(schedule: SlideSchedule): number {
  return schedule.steps[0]?.auto ? 1 : 0;
}
