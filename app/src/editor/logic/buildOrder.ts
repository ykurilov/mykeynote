// Порядок сборок слайда: перестановка и «Начало» каждой сборки (окно «Порядок сборки»).
import type { Build } from "../../bindings/Build";
import type { BuildPhase } from "../../bindings/BuildPhase";
import type { Slide } from "../../bindings/Slide";
import type { SlideObject } from "../../bindings/SlideObject";
import { TEXT_EFFECTS } from "../../show/schedule";
import { actionLabel } from "./buildActions";
import buildDurations from "./fixtures/buildDurations.json";
import { newBuildId } from "./objects";

/** Эффекты появления, исчезновения и запуска/остановки медиа (действия — в buildActions). */
export type BuildKind = Exclude<Build["effect"]["type"], "move" | "rotate" | "resize" | "opacity" | "emphasis">;

export const MEDIA_PLAYBACK_KINDS: readonly BuildKind[] = ["startMovie", "stopMovie", "startAudio", "stopAudio"];
export const isMediaPlaybackKind = (k: BuildKind): boolean => (MEDIA_PLAYBACK_KINDS as readonly string[]).includes(k);

export const MEDIA_BUILD_LABELS: Partial<Record<BuildKind, string>> = {
  startMovie: "Начать фильм",
  stopMovie: "Остановить фильм",
  startAudio: "Запустить аудио",
  stopAudio: "Остановить аудио",
};

/** «Прорисовка линии» — отдельный пункт в самом верху меню сборки/разборки для линий, путей пера и фигур (Keynote 14.5). */
export const LINE_DRAW_OPTION: { value: BuildKind; label: string; group?: string } = {
  value: "lineDraw",
  label: "Прорисовка линии",
};

/** Поддерживает ли объект сборку/разборку «Прорисовка линии» (линии, пути пера, фигуры). */
export function isLineDrawObject(o: SlideObject): boolean {
  return o.content.type === "shape";
}

/** Разомкнутая линия или путь пера (показывает «От начала к концу / От конца к началу / От середины к концам» и флажок «Включить концы»). */
export function isOpenLineObject(o: SlideObject): boolean {
  if (o.content.type !== "shape") return false;
  const g = o.content.geometry;
  if (g.type === "line") return true;
  if (g.type === "path") return !/[Zz]\s*$/.test(g.d.trim());
  return false;
}

/** Эффекты сборки под названиями Keynote, по группам его меню и по алфавиту внутри группы. */
const APPEAR = "Появление и перемещение";
const TURN = "Перевернуть, повернуть и изменить масштаб";
const SPECIAL = "Специальные эффекты";
/** Эффекты сборки под названиями Keynote, по алфавиту внутри его групп. */
export const BUILDS: { value: BuildKind; label: string; group?: string }[] = [
  { value: "flash", label: "Вспышка", group: APPEAR },
  { value: "fadeAndScale", label: "Выцветание и масштаб", group: APPEAR },
  { value: "fadeAndMove", label: "Выцветание и перемещение", group: APPEAR },
  { value: "iris", label: "Диафрагма", group: APPEAR },
  { value: "drift", label: "Дрейф", group: APPEAR },
  { value: "driftAndScale", label: "Дрейф и масштабирование", group: APPEAR },
  { value: "keyboard", label: "Клавиатура", group: APPEAR },
  { value: "compress", label: "Компрессия", group: APPEAR },
  { value: "dissolve", label: "Наплыв", group: APPEAR },
  { value: "bounceIn", label: "Отскок", group: APPEAR },
  { value: "appear", label: "Появление", group: APPEAR },
  { value: "flyIn", label: "Прилет", group: APPEAR },
  { value: "blur", label: "Размывание", group: APPEAR },
  { value: "drop", label: "Сброс", group: APPEAR },
  { value: "moveIn", label: "Смещение внутрь", group: APPEAR },
  { value: "wipe", label: "Стирание", group: APPEAR },
  { value: "pivot", label: "Вращение", group: TURN },
  { value: "blinds", label: "Жалюзи", group: TURN },
  { value: "mirror", label: "Зеркально", group: TURN },
  { value: "twirl", label: "Кружение", group: TURN },
  { value: "spin", label: "Кручение", group: TURN },
  { value: "spinAndScale", label: "Кручение и масштабирование", group: TURN },
  { value: "cube", label: "Куб", group: TURN },
  { value: "scale", label: "Масштаб", group: TURN },
  { value: "scaleBig", label: "Масштаб (крупно)", group: TURN },
  { value: "orbital", label: "По кругу", group: TURN },
  { value: "expand", label: "Расширение", group: TURN },
  { value: "skid", label: "Занос", group: SPECIAL },
  { value: "shimmer", label: "Мерцание", group: SPECIAL },
  { value: "sparkle", label: "Сверкание", group: SPECIAL },
  { value: "squish", label: "Сдавливание", group: SPECIAL },
  { value: "swoosh", label: "Со свистом", group: SPECIAL },
];

/** У «Появления» и сборок запуска/остановки медиа Keynote не показывает длительность: эффект мгновенный. */
export const hasDuration = (k: BuildKind): boolean => k !== "appear" && !isMediaPlaybackKind(k);

/** Длительность новой сборки: у текстовых эффектов Keynote ставит свою (s64), у медиа-сборок — 0. Таблица общая с ядром
 * (`BuildEffect::keynote_default_ms`), Rust-тест сверяет их. */
export function defaultBuildMs(k: BuildKind): number {
  if (isMediaPlaybackKind(k)) return 0;
  return (buildDurations as Partial<Record<BuildKind, number>>)[k] ?? 1000;
}

/** Эффекты списка для объекта: «Клавиатура», «Мерцание», «Сверкание» — только у текста, как у Keynote. */
export function buildsFor(hasText: boolean): typeof BUILDS {
  return hasText ? BUILDS : BUILDS.filter((b) => !(TEXT_EFFECTS as readonly string[]).includes(b.value));
}

/** Эффекты сборки/разборки с учётом типа выделенных объектов (как в Keynote 14 для фильма и аудио). */
export function buildsForObjects(objects: readonly SlideObject[], phase: Exclude<BuildPhase, "action">): { value: BuildKind; label: string; group?: string }[] {
  if (objects.length > 0 && objects.every((o) => o.content.type === "audio")) {
    return phase === "in"
      ? [{ value: "startAudio", label: "Запустить аудио" }]
      : [{ value: "stopAudio", label: "Остановить аудио" }];
  }
  const base = buildsFor(objects.every((o) => o.content.type === "text" || (o.content.type === "shape" && o.content.text != null)));
  if (objects.length > 0 && objects.every((o) => o.content.type === "video")) {
    const mediaOpt = phase === "in"
      ? { value: "startMovie" as BuildKind, label: "Начать фильм" }
      : { value: "stopMovie" as BuildKind, label: "Остановить фильм" };
    return [mediaOpt, ...base];
  }
  if (objects.length > 0 && objects.every(isLineDrawObject)) {
    return [LINE_DRAW_OPTION, ...base];
  }
  return base;
}

export type StartChoice = Build["trigger"]["type"];

/** Переставляет сборку. Сборка, попавшая на первое место с другого, начинается по щелчку;
 *  уже стоявшая первой («После перехода») при перестановке других строк сохраняет свой запуск. */
export function moveBuild(builds: Build[], from: number, to: number): Build[] {
  if (from === to || from < 0 || to < 0 || from >= builds.length || to >= builds.length) return builds;
  const next = builds.slice();
  const [moved] = next.splice(from, 1);
  next.splice(to, 0, moved);
  const firstChanged = from === 0 || to === 0;
  return next.map((b, i) => (i === 0 && firstChanged && b.trigger.type !== "onClick" ? { ...b, trigger: { type: "onClick" } } : b));
}

/** Варианты «Начало» для сборки под номером `index` (с нуля): у первой — «По нажатию» или «После перехода»,
 *  у остальных — ссылка на предыдущую сборку (как в Keynote 14.5). */
export function startChoices(index: number): { value: StartChoice; label: string }[] {
  const onClick = { value: "onClick" as const, label: "По нажатию" };
  if (index === 0) return [onClick, { value: "afterPrevious", label: "После перехода" }];
  return [onClick, { value: "afterPrevious", label: `После сборки ${index}` }, { value: "withPrevious", label: `Вместе со сборкой ${index}` }];
}

/** Начинается ли видео/аудио по нажатию (замер Keynote 14.5):
 *  если у объекта нет сборки запуска или первая сборка запуска идёт `onClick` — `true`;
 *  если первая сборка запуска идёт автоматически (`afterPrevious` или `withPrevious`, в т.ч. после клик-сборки) — `false`. */
export function mediaStartsOnClick(slide: Slide, objectId: string): boolean {
  const start = slide.builds.find(
    (b) => b.object === objectId && (b.effect.type === "startMovie" || b.effect.type === "startAudio"),
  );
  return !start || start.trigger.type === "onClick";
}

/** Переключить «Начинать воспроизведение фильма/звука по нажатию» через список сборок слайда,
 *  как в Keynote 14.5: снятая галка переключает сборку запуска в `afterPrevious` или вставляет новую,
 *  не сдвигая момент запуска чужих сборок. */
export function withMediaStartOnClick(
  builds: readonly Build[],
  objectIds: readonly string[],
  isVideo: boolean,
  startOnClick: boolean,
): Build[] {
  const next = builds.slice();
  const isStart = (b: Build) => b.effect.type === "startMovie" || b.effect.type === "startAudio";
  const isStop = (b: Build) => b.effect.type === "stopMovie" || b.effect.type === "stopAudio";
  const isMedia = (b: Build) => isStart(b) || isStop(b);

  for (const id of objectIds) {
    const pos = next.findIndex((b) => b.object === id && isStart(b));
    if (startOnClick) {
      if (pos >= 0 && next[pos].trigger.type !== "onClick") {
        next[pos] = { ...next[pos], trigger: { type: "onClick" } };
      }
      continue;
    }
    if (pos >= 0) {
      if (next[pos].trigger.type === "onClick") {
        next[pos] = { ...next[pos], trigger: { type: "afterPrevious", delayMs: 0 } };
      }
      continue;
    }
    const created: Build = {
      id: newBuildId(),
      object: id,
      phase: "in",
      effect: isVideo ? { type: "startMovie" } : { type: "startAudio" },
      trigger: { type: "afterPrevious", delayMs: 0 },
      durationMs: 0,
      delivery: "allAtOnce",
    };
    let insertAt = -1;
    for (let i = next.length - 1; i >= 0; i--) {
      if (next[i].object === id && next[i].phase === "in" && !isMedia(next[i])) {
        insertAt = i + 1;
        while (insertAt < next.length && next[insertAt].trigger.type === "withPrevious") {
          insertAt++;
        }
        break;
      }
    }
    if (insertAt < 0) {
      let lead = 0;
      while (lead < next.length && isStart(next[lead]) && next[lead].trigger.type !== "onClick") {
        lead++;
      }
      insertAt = lead;
    }
    next.splice(insertAt, 0, created);
  }
  return next;
}

export const startOf = (b: Build): StartChoice => b.trigger.type;

export function withStart(b: Build, start: StartChoice): Build {
  if (start === b.trigger.type) return b;
  if (start === "afterPrevious") return { ...b, trigger: { type: "afterPrevious", delayMs: 0 } };
  return { ...b, trigger: { type: start } };
}

/** Название эффекта сборки или действия для списка «Порядок». */
export function effectName(b: Build): string {
  if (b.effect.type === "lineDraw") return LINE_DRAW_OPTION.label;
  return actionLabel(b.effect) ?? MEDIA_BUILD_LABELS[b.effect.type as BuildKind] ?? BUILDS.find((x) => x.value === b.effect.type)?.label ?? b.effect.type;
}

/** Пункты списков «Анимировать: [Первый] по [Последний]» у диаграммы: значение — номер шага сборки.
 *  Как у Keynote (s60): в левом списке словом подписан только первый шаг, в правом — только последний. */
export function chartRangeChoices(steps: number, end: "first" | "last"): { value: string; label: string }[] {
  const n = Math.max(1, steps);
  return Array.from({ length: n }, (_, i) => ({
    value: String(i + 1),
    label: end === "first" && i === 0 ? "Первый" : end === "last" && i === n - 1 ? "Последний" : String(i + 1),
  }));
}
