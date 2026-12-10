// Сцена показа: слои со слайдами, обёртки для анимаций объектов,
// проигрывание шагов и переходов через Web Animations (на видеокарте).
import type { Size } from "../bindings/Size";
import type { Transition } from "../bindings/Transition";
import type { Slide } from "../core/types";
import type { Pose } from "./actionMotion";
import { poseTransform } from "./actionMotion";
import { actionPosesAfter, actionPosesInStep } from "./actionTrack";
import { playLineDraw } from "./lineDraw";
import { galleryKeyframes, galleryTravelSpans } from "./galleryTransition";
import { buildEasing, buildFrames, DEPTH_EFFECTS, DEPTH_PERSPECTIVE, letterFrames, orbitalLetterFrames, PACED_EFFECTS, pieceZIndex, textLeadMs, transitionFrames } from "./effects";
import { liftToDepth } from "./depthLift";
import { rasterizeLayer, warmSlideImages } from "./slideRaster";
import { glScene, type GlTransition } from "./glScenes";
import { releaseWarmSceneUsing, sceneView, sceneWarmFor, warmSceneView, type SceneView } from "./sceneGl";
import { releaseTwistGl, twistGlAvailable } from "./twistGl";
import { letterPlan, playSparks, unitBoxes } from "./textSparks";
import { pinUnitCentres, pinUnitPivot, releaseUnitPivot, chunkCentres } from "./unitPivot";
import { frameCenter, MAGIC_MOVE_EASE, matchObjects, matchUnits, morph, unitMorph, unitRecolor, unmatchedAppear, unmatchedVanish, type Affine, type Box, type MagicPair } from "./magicMove";
import type { TextUnit } from "../bindings/TextUnit";
import { DIMMED_OPACITY, dimmedAfter, hiddenAfter, isMediaPlaybackEffect, leavesHidden, targetKey, TEXT_EFFECTS, type ClickStep, type SlideSchedule } from "./schedule";

/** Эффекты, у которых буква крутится вокруг явной точки: своего центра или начала строки. */
const CENTRED_LETTERS: string[] = ["spinAndScale", "spin"];

const EASE = "cubic-bezier(0.25, 0.1, 0.25, 1)";

/**
 * Слой со слайдом. SVG вставляется готовым; цели анимаций оборачиваются в `<g>`.
 * `stepsDone` — сколько шагов сыграно: объекты с действиями стоят в их итоге.
 */
export function createLayer(svg: string, schedule: SlideSchedule, hidden: Set<string>, stepsDone = 0): HTMLDivElement {
  const layer = document.createElement("div");
  layerSources.set(layer, { svg, schedule, step: stepsDone });
  layer.className = "show-layer";
  layer.innerHTML = svg;
  const dimmed = dimmedAfter(schedule, stepsDone);
  const keys = new Set<string>([
    ...schedule.initiallyHidden.map(targetKey),
    ...schedule.steps.flatMap((s) => s.animations.filter((a) => !isMediaPlaybackEffect(a.effect)).map((a) => targetKey(a.target))),
  ]);
  for (const key of keys) {
    // Ячейка таблицы — две части (заливка под рамкой и текст над ней): каждая в своей обёртке.
    for (const el of findTargets(layer, key)) {
      const wrap = document.createElementNS("http://www.w3.org/2000/svg", "g");
      wrap.setAttribute("class", "show-build");
      wrap.dataset.buildKey = key;
      el.replaceWith(wrap);
      wrap.appendChild(el);
      if (hidden.has(key)) wrap.dataset.hidden = "";
      if (dimmed.has(key)) wrap.style.opacity = String(DIMMED_OPACITY);
    }
  }
  wrapActors(layer, schedule);
  applyPoses(layer, schedule, actionPosesAfter(schedule, stepsDone));
  return layer;
}

/** Сплошной фон слайда: нижний слой SVG — прямоугольник во весь слайд с заливкой (render/build.rs). */
export function slideBackground(layer: HTMLElement): string | undefined {
  const base = [...layer.querySelectorAll("svg path[fill], svg rect[fill]")].find((el) => !el.closest("defs, mask, clipPath, pattern"));
  const fill = base?.getAttribute("fill");
  return fill && fill !== "none" && !fill.startsWith("url(") ? fill : undefined;
}

/** Объекты с действиями — во внешнюю обёртку `g.show-action` (снаружи обёртки появления). */
function wrapActors(layer: HTMLElement, schedule: SlideSchedule): void {
  for (const object of schedule.actors.keys()) {
    let el: Element | null = findTarget(layer, object);
    if (!el) continue;
    const parent = el.parentElement;
    if (parent?.classList.contains("show-build") && parent.getAttribute("data-build-key") === object) el = parent;
    const wrap = document.createElementNS("http://www.w3.org/2000/svg", "g");
    wrap.setAttribute("class", "show-action");
    wrap.dataset.actionObject = object;
    el.replaceWith(wrap);
    wrap.appendChild(el);
  }
}

function applyPoses(layer: HTMLElement, schedule: SlideSchedule, poses: Map<string, Pose>): void {
  for (const [object, pose] of poses) {
    const actor = schedule.actors.get(object);
    const wrap = layer.querySelector(`g.show-action[data-action-object="${CSS.escape(object)}"]`);
    if (!actor || !wrap) continue;
    const transform = poseTransform(pose, actor.center);
    if (transform) wrap.setAttribute("transform", transform);
    else wrap.removeAttribute("transform");
    // Своя непрозрачность объекта уже внутри: обёртка даёт только множитель к ней.
    const factor = actor.baseOpacity > 0 ? pose.opacity / actor.baseOpacity : 1;
    if (Math.abs(factor - 1) < 1e-4) wrap.removeAttribute("opacity");
    else wrap.setAttribute("opacity", String(Math.round(Math.max(0, factor) * 1000) / 1000));
  }
}

function findTarget(layer: HTMLElement, key: string): Element | null {
  return findTargets(layer, key)[0] ?? null;
}

/** Элементы цели: объект, его абзац (`#`), ячейка таблицы (`@строка,столбец`) или часть диаграммы (`$часть`). */
function findTargets(layer: HTMLElement, key: string): Element[] {
  const partAt = key.indexOf("$");
  if (partAt >= 0) {
    const chart = layer.querySelector(`[data-object-id="${CSS.escape(key.slice(0, partAt))}"]`);
    return chart ? [...chart.querySelectorAll(`[data-chart-part="${CSS.escape(key.slice(partAt + 1))}"]`)] : [];
  }
  const cellAt = key.indexOf("@");
  const [object, paragraph] = (cellAt >= 0 ? key.slice(0, cellAt) : key).split("#");
  const group = layer.querySelector(`[data-object-id="${CSS.escape(object)}"]`);
  if (!group) return [];
  if (cellAt >= 0) return [...group.querySelectorAll(`[data-cell="${CSS.escape(key.slice(cellAt + 1))}"]`)];
  if (paragraph === undefined) return [group];
  const p = group.querySelector(`[data-paragraph="${CSS.escape(paragraph)}"]`);
  return p ? [p] : [];
}

function wrappers(layer: HTMLElement, key: string): SVGGElement[] {
  return [...layer.querySelectorAll<SVGGElement>(`g.show-build[data-build-key="${CSS.escape(key)}"]`)];
}

/** Перевод из координат обёртки сборки в координаты глифа (его родителя: у `<use>` нет своего преобразования). */
function wrapToUnit(wrap: SVGGElement, unit: SVGElement | undefined): DOMMatrix | undefined {
  const outer = wrap.getCTM?.();
  const inner = (unit?.parentElement as SVGGraphicsElement | null)?.getCTM?.();
  return outer && inner ? inner.inverse().multiply(outer) : undefined;
}

/** Глифы цели по словам или буквам, по порядку: метки `data-w` и `data-c` ставит отрисовка. */
function textUnits(el: Element, unit: "word" | "character"): SVGElement[][] {
  const attr = unit === "word" ? "data-w" : "data-c";
  const groups = new Map<number, SVGElement[]>();
  for (const u of el.querySelectorAll<SVGElement>(`use[${attr}]`)) {
    u.classList.add("show-unit");
    const k = Number(u.getAttribute(attr));
    groups.set(k, [...(groups.get(k) ?? []), u]);
  }
  return [...groups.entries()].sort((x, y) => x[0] - y[0]).map(([, g]) => g);
}

/**
 * Из какого слайда, расписания и шага собран слой: по ним узнаётся заранее снятая картинка.
 * Расписание сравнивается как объект: после правки колоды у слайда новое расписание — заготовка не подходит.
 */
const layerSources = new WeakMap<HTMLElement, { svg: string; schedule: SlideSchedule; step: number }>();

/** Пикселей холста «Кручения» на пиксель сцены. */
function twistScale(): number {
  return Math.min(2, window.devicePixelRatio || 1);
}

/** Если со слайда `svg` (или на него) уйдёт «Кручение» — заранее подготовить его картинки для сцены `stage`. */
export function prepareTwistSlide(svg: string, stage: HTMLElement, slideWidth: number): void {
  if (!svg || !twistGlAvailable()) return;
  const pixels = Math.round((stage.clientWidth || 1920) * twistScale());
  void warmSlideImages(svg, pixels / slideWidth);
}

type SlideImage = ImageBitmap | HTMLImageElement;

/**
 * Заранее снятый слайд «Кручения»: по одной картинке на входящий и уходящий, каждая — на один переход.
 * `image` — `undefined`, пока снимок не готов.
 */
interface PreparedImage {
  svg: string;
  schedule: SlideSchedule;
  step: number;
  /** Уходящий: тот самый живой слой, который уже в конечном состоянии. */
  layer?: HTMLElement;
  /** Сцена показа и её размер в точках: под них готовится видеокарта. */
  stage: HTMLElement;
  size: Size;
  scale: number;
  width: number;
  height: number;
  image?: SlideImage | null;
  settled: Promise<void>;
  dropped: boolean;
}
const prepared: { incoming: PreparedImage | null; outgoing: PreparedImage | null } = { incoming: null, outgoing: null };

/** Заготовка больше не нужна: если ещё не начата — не начинать, готовую картинку закрыть. */
function dropPrepared(p: PreparedImage | null): void {
  if (!p) return;
  p.dropped = true;
  void p.settled.then(() => {
    if (p.image) releaseWarmSceneUsing(p.image);
    if (p.image && "close" in p.image) p.image.close();
    p.image = null;
  });
}

function whenIdle(): Promise<void> {
  return new Promise((resolve) => {
    if ("requestIdleCallback" in window) window.requestIdleCallback(() => resolve(), { timeout: 1500 });
    else setTimeout(resolve, 200);
  });
}

function prepareImage(role: "incoming" | "outgoing", svg: string, schedule: SlideSchedule, step: number, stage: HTMLElement, layer?: HTMLElement): Promise<void> {
  if (!svg || !twistGlAvailable()) return Promise.resolve();
  const size = { width: stage.clientWidth || 1920, height: stage.clientHeight || 1080 };
  const scale = twistScale();
  const width = Math.round(size.width * scale);
  const height = Math.round(size.height * scale);
  const old = prepared[role];
  if (old && old.svg === svg && old.schedule === schedule && old.step === step && old.layer === layer && old.width === width && old.height === height) return old.settled;
  dropPrepared(old);
  const p: PreparedImage = { svg, schedule, step, layer, stage, size, scale, width, height, settled: Promise.resolve(), dropped: false };
  p.settled = whenIdle().then(async () => {
    if (p.dropped) return;
    p.image = await rasterizeLayer(createLayer(svg, schedule, hiddenAfter(schedule, step), step), size, scale).catch(() => null);
    if (!p.dropped) warmIfReady();
  });
  prepared[role] = p;
  return p.settled;
}

/**
 * Обе картинки следующего перехода сняты — сразу в видеокарту, холст нужного размера наготове: щелчок рисует первый
 * кадр без закачки (≈0,13 с). Свои растры после этого не нужны — закрыть, видеокарта держит копии.
 */
function warmIfReady(): void {
  const from = prepared.outgoing, to = prepared.incoming;
  if (!from?.image || !to?.image || from.stage !== to.stage || from.width !== to.width || from.height !== to.height) return;
  if (!warmSceneView(from.stage, from.image, to.image, from.size, from.scale)) return;
  for (const image of [from.image, to.image]) {
    closedForWarm.add(image);
    if ("close" in image) image.close();
  }
}

/** Растры, закрытые после закачки в видеокарту: рисовать их можно только из заготовки. */
const closedForWarm = new WeakSet<SlideImage>();

/** Обе заготовки перехода годятся: либо картинки живые, либо видеокарта держит именно эту пару. Иначе — снимать заново. */
function usablePrepared(from: SlideImage | null, to: SlideImage | null): [SlideImage | null, SlideImage | null] {
  const warmed = !!from && !!to && sceneWarmFor(from, to);
  const usable = (image: SlideImage | null) => (image && closedForWarm.has(image) && !warmed ? null : image);
  return [usable(from), usable(to)];
}

/** Готовая заготовка — один раз. Не готова — `null` сразу: щелчок снимет слайд заново, а не будет её ждать. */
function takePrepared(role: "incoming" | "outgoing", matches: (p: PreparedImage) => boolean, size: Size, scale: number): SlideImage | null {
  const p = prepared[role];
  if (!p || !matches(p) || p.width !== Math.round(size.width * scale) || p.height !== Math.round(size.height * scale)) return null;
  prepared[role] = null;
  if (p.image === undefined) {
    dropPrepared(p);
    return null;
  }
  return p.image;
}

/**
 * Снять в картинку слайд `svg` в начальном состоянии, пока показ стоит:
 * при щелчке «Кручению» не придётся снимать входящий слайд.
 */
export function prepareTwistIncoming(svg: string, schedule: SlideSchedule, stage: HTMLElement): Promise<void> {
  return prepareImage("incoming", svg, schedule, 0, stage);
}

/** Слой `layer` сыграл все шаги и без медиа: снять его конечное состояние заранее — уходящий слайд «Кручения». */
export function prepareTwistOutgoing(layer: HTMLElement, svg: string, schedule: SlideSchedule, stage: HTMLElement): Promise<void> {
  return prepareImage("outgoing", svg, schedule, schedule.steps.length, stage, layer);
}

/** Заранее снятая картинка слоя `layer` (тот же слайд, начальное состояние, тот же размер) — один раз; иначе `null`. */
export function takePreparedIncoming(layer: HTMLElement, size: Size, scale: number): SlideImage | null {
  const source = layerSources.get(layer);
  return takePrepared("incoming", (p) => source?.step === 0 && source.svg === p.svg && source.schedule === p.schedule, size, scale);
}

/** Заранее снятая картинка уходящего слоя `layer` — один раз; иначе `null`. */
export function takePreparedOutgoing(layer: HTMLElement, size: Size, scale: number): SlideImage | null {
  return takePrepared("outgoing", (p) => p.layer === layer, size, scale);
}

/** Выход из показа: отпустить видеопамять «Кручения» и заранее снятую картинку. */
export function releaseTwist(): void {
  dropPrepared(prepared.incoming);
  dropPrepared(prepared.outgoing);
  prepared.incoming = prepared.outgoing = null;
  releaseTwistGl();
}

/** Идущие сейчас анимации: новый щелчок досрочно их заканчивает. */
export class Animator {
  private running = new Set<Animation>();
  /** Идущие по кадрам действия: досрочно закончить. */
  private actionRuns = new Set<() => void>();
  /** Строка в журнал кадров (MYKEYNOTE_FRAME_LOG): сколько готовились картинки «Кручения». */
  note?: (line: string) => void;

  /** Доиграть всё мгновенно (щелчок во время анимации). */
  finishAll(): void {
    for (const finish of [...this.actionRuns]) finish();
    this.actionRuns.clear();
    for (const a of [...this.running]) {
      try {
        a.finish();
      } catch {
        a.cancel();
      }
    }
    this.running.clear();
  }

  private track(a: Animation): Promise<void> {
    this.running.add(a);
    return a.finished.then(
      () => void this.running.delete(a),
      () => void this.running.delete(a),
    );
  }

  /** Сыграть шаг появлений на слое. */
  playStep(layer: HTMLElement, step: ClickStep, slide: Size): Promise<void> {
    const done: Promise<void>[] = [];
    for (const a of step.animations) {
      if (a.phase === "action" || isMediaPlaybackEffect(a.effect)) continue;
      for (const el of wrappers(layer, targetKey(a.target))) {
        if (a.effect.type === "lineDraw") {
          if (a.phase === "in") delete el.dataset.hidden;
          done.push(
            playLineDraw(
              el,
              a.effect,
              a.phase,
              a.durationMs,
              a.startMs,
              (f) => this.actionRuns.add(f),
              (f) => this.actionRuns.delete(f),
            ).then(() => {
              if (leavesHidden(a.effect, a.phase)) el.dataset.hidden = "";
            }),
          );
          continue;
        }
        if (a.gallery) {
          const isImage = el.querySelector("[clip-path]") !== null || el.querySelector("image, rect") !== null;
          const isCaption = !isImage;
          const tr = a.gallery.transition;
          const span =
            tr.type === "moveIn" || tr.type === "fadeAndMove"
              ? galleryTravelSpans(tr.direction, a.gallery.x, a.gallery.width, slide.width)[a.phase === "in" ? 1 : 0]
              : a.gallery.width;
          const gk = galleryKeyframes(tr, a.phase, span, isCaption);
          if (a.phase === "in") delete el.dataset.hidden;
          if (gk && a.durationMs > 0) {
            const anim = el.animate(gk.keyframes, { duration: a.durationMs, delay: a.startMs, easing: gk.easing, fill: "both" });
            done.push(
              this.track(anim).then(() => {
                if (leavesHidden(a.effect, a.phase)) el.dataset.hidden = "";
                // После окончания анимации очищаем fill, чтобы ушедший кадр не держал сдвиг при откате назад.
                anim.cancel();
              }),
            );
          } else if (leavesHidden(a.effect, a.phase)) {
            el.dataset.hidden = "";
          }
          continue;
        }
        const frames = buildFrames(a.effect, a.phase, slide, objectBox(el));
        const units = a.text ? textUnits(el, a.text.unit) : [];
        let anims: Animation[];
        let release: (() => void) | undefined;
        if (a.text && units.length > 0) {
          const text = a.text;
          const boxes = a.effect.type === "sparkle" || a.effect.type === "orbital" || CENTRED_LETTERS.includes(a.effect.type) ? unitBoxes(el, units) ?? undefined : undefined;
          // «По кругу»: у каждой буквы свой путь вокруг центра текста.
          const own = a.effect.type === "orbital" && boxes ? orbitalLetterFrames(boxes, units.map((g) => wrapToUnit(el, g[0])), a.phase) : undefined;
          if (own) pinUnitPivot(units.flat());
          const { starts, unitMs, units: unitSpans, chunks, amps } = letterPlan(a.effect, units.length, { ...text, totalMs: a.durationMs }, boxes);
          // «Кручение» — вокруг центра буквы, «Кручение и масштабирование» — вокруг точки между серединой строки и своего куска (K80, сверка R);
          // точку ставим явно: рамку `<use>` WebKit считает без его x/y.
          const centred = CENTRED_LETTERS.includes(a.effect.type) && boxes !== undefined && boxes.length > 0;
          if (centred) pinUnitCentres(el, units, a.effect.type === "spinAndScale" && chunks ? chunkCentres(boxes, chunks) : boxes);
          // Буквы «Клавиатуры» и «Сверкания» встают сразу: плавность растянула бы их бледное начало.
          const letter = letterFrames(a.effect, a.phase);
          const easing = letter || TEXT_EFFECTS.includes(a.effect.type) || PACED_EFFECTS.includes(a.effect.type) ? "linear" : (buildEasing(a.effect) ?? EASE);
          // У букв одного куска рост одинаков — кадры считаются один раз на кусок.
          const byGrow = new Map<number, Keyframe[] | undefined>();
          const grown = (g: number) => byGrow.get(g) ?? byGrow.set(g, letterFrames(a.effect, a.phase, g)).get(g);
          const unitFrames = (i: number) => own?.[i] ?? (letter && amps ? grown(amps[i]) : letter) ?? frames;
          anims = units.flatMap((group, i) => { const f = unitFrames(i); return group.map((u) => u.animate(f, { duration: unitSpans?.[i] ?? unitMs, delay: a.startMs + starts[i], easing, fill: "both" })); });
          anims.push(...playSparks(el, units, a.effect, { startMs: a.startMs, starts, unitMs, totalMs: a.durationMs, phase: a.phase }));
          // Своя точка поворота «По кругу» — только на время эффекта: другим эффектам нужен центр рамки.
          if (own || centred) void Promise.all(anims.map((anim) => anim.finished.catch(() => undefined))).then(() => releaseUnitPivot(units.flat()));
        } else {
          // Текст (буквы — всегда `<use>`) у некоторых эффектов Keynote идёт чуть раньше фигуры.
          const lead = el.querySelector("use") ? textLeadMs(a.effect, a.durationMs) : 0;
          const timing: KeyframeAnimationOptions = { duration: a.durationMs, delay: a.startMs - lead, easing: PACED_EFFECTS.includes(a.effect.type) ? "linear" : (buildEasing(a.effect) ?? EASE), fill: "both" };
          // «Куб» и «Зеркально» — в объёмном слое: там перспектива даёт трапецию, как у Keynote, а не косой сдвиг.
          const lift = DEPTH_EFFECTS.includes(a.effect.type) ? liftToDepth(layer, el) : undefined;
          if (lift) {
            release = lift.release;
            const depthView = { scale: lift.width / slide.width, perspective: lift.width * DEPTH_PERSPECTIVE };
            anims = [lift.stage.animate(buildFrames(a.effect, a.phase, slide, objectBox(el), depthView), timing)];
          } else {
            anims = [el.animate(frames, timing)];
          }
        }
        if (a.phase === "in") delete el.dataset.hidden;
        done.push(
          Promise.all(anims.map((anim) => this.track(anim))).then(() => {
            if (leavesHidden(a.effect, a.phase)) el.dataset.hidden = "";
            release?.();
          }),
        );
      }
    }
    for (const d of step.dims ?? []) {
      for (const el of wrappers(layer, targetKey(d.target))) {
        const fade = el.animate([{ opacity: 1 }, { opacity: DIMMED_OPACITY }], { duration: d.durationMs, delay: d.startMs, easing: EASE, fill: "both" });
        done.push(this.track(fade));
      }
    }
    return Promise.all(done).then(() => undefined);
  }

  /**
   * Действия шага `stepIndex`: по кадрам экрана (requestAnimationFrame), путь и
   * повороты считаются на каждом кадре. В конце объект остаётся в итоге.
   */
  playActions(layer: HTMLElement, schedule: SlideSchedule, stepIndex: number): Promise<void> {
    const step = schedule.steps[stepIndex];
    const ends = step?.animations.filter((a) => a.phase === "action").map((a) => a.startMs + a.durationMs) ?? [];
    if (ends.length === 0) return Promise.resolve();
    const total = Math.max(...ends);
    return new Promise((resolve) => {
      const began = performance.now();
      let frame = 0;
      const finish = () => {
        cancelAnimationFrame(frame);
        this.actionRuns.delete(finish);
        applyPoses(layer, schedule, actionPosesInStep(schedule, stepIndex, total));
        resolve();
      };
      const tick = (now: number) => {
        const elapsed = now - began;
        if (elapsed >= total) return finish();
        applyPoses(layer, schedule, actionPosesInStep(schedule, stepIndex, elapsed));
        frame = requestAnimationFrame(tick);
      };
      this.actionRuns.add(finish);
      applyPoses(layer, schedule, actionPosesInStep(schedule, stepIndex, 0));
      frame = requestAnimationFrame(tick);
    });
  }

  /**
   * Переход: `incoming` уже лежит на сцене рядом с `outgoing`.
   * `slides` — модели обоих слайдов: по ним «Волшебный сдвиг» находит общие объекты.
   */
  playTransition(
    stage: HTMLElement,
    outgoing: HTMLElement | null,
    incoming: HTMLElement,
    transition: Transition | undefined,
    slides?: { from: Slide; to: Slide },
  ): Promise<void> {
    if (!transition || !outgoing || transition.durationMs <= 0) return Promise.resolve();
    if (transition.effect.type === "magicMove" && slides) {
      const matching = transition.effect.matching ?? "object";
      const text = matching === "object" ? undefined : { unit: matching, from: textIds(slides.from), to: textIds(slides.to) };
      return this.playMagicMove(outgoing, incoming, matchObjects(slides.from, slides.to, matching), transition.durationMs, transition.effect.fadeUnmatched, text);
    }
    const scene = twistGlAvailable() ? glScene(transition.effect, { width: stage.clientWidth || 1920, height: stage.clientHeight || 1080 }) : null;
    if (scene) return this.playSceneGl(stage, outgoing, incoming, transition.durationMs, scene, () => this.playFrames(stage, outgoing, incoming, transition));
    return this.playFrames(stage, outgoing, incoming, transition);
  }

  /**
   * Переход сценой WebGL («Кручение», «Отражение»): оба слайда — картинками на сетках трёхмерной сцены.
   * Пока картинки готовятся, на экране старый слайд — у Keynote лента «Кручения» и так стоит первые `lead` пути.
   * Нет WebGL или картинки — `fallback` (куски страницы).
   */
  private playSceneGl(stage: HTMLElement, outgoing: HTMLElement, incoming: HTMLElement, durationMs: number, gl: GlTransition, fallback: () => Promise<void>): Promise<void> {
    const size = { width: stage.clientWidth || 1920, height: stage.clientHeight || 1080 };
    const scale = twistScale();
    const lead = gl.lead * durationMs;
    incoming.style.zIndex = "1";
    outgoing.style.zIndex = "2";
    let began = performance.now();
    return new Promise<void>((resolve) => {
      let done = false;
      let frame = 0;
      let view: SceneView | null = null;
      const finish = () => {
        if (done) return;
        done = true;
        cancelAnimationFrame(frame);
        clearTimeout(late);
        this.actionRuns.delete(finish);
        view?.dispose();
        outgoing.style.visibility = "";
        incoming.style.visibility = "";
        incoming.style.zIndex = "";
        resolve();
      };
      const giveUp = () => {
        if (done) return;
        done = true;
        clearTimeout(late);
        this.actionRuns.delete(finish);
        incoming.style.zIndex = "";
        void fallback().then(resolve);
      };
      // Картинки не успели к половине пути — кусками, иначе показ стоит.
      const late = setTimeout(giveUp, Math.max(lead, durationMs / 2));
      this.actionRuns.add(finish);
      let last = 0, worst = 0, frames = 0;
      const tick = (now: number) => {
        const t = (now - began) / durationMs;
        if (last) worst = Math.max(worst, now - last);
        last = now;
        frames++;
        if (t >= 1) {
          // Худший кадр самой ленты: долгий кадр до неё — пока слайд ещё стоит — зрителю не виден.
          this.note?.(`${gl.name}: движение ${frames} кадров, худший ${Math.round(worst)} мс`);
          return finish();
        }
        view!.draw(t);
        frame = requestAnimationFrame(tick);
      };
      const [readyFrom, readyTo] = usablePrepared(takePreparedOutgoing(outgoing, size, scale), takePreparedIncoming(incoming, size, scale));
      Promise.all([readyFrom ?? rasterizeLayer(outgoing, size, scale), readyTo ?? rasterizeLayer(incoming, size, scale)]).then(([from, to]) => {
        // Видеокарта копирует картинки к себе сразу — свои растры больше не нужны.
        const release = () => [from, to].forEach((b) => "close" in b && b.close());
        this.note?.(`${gl.name}: картинки слайдов ${Math.round(performance.now() - began)} мс${readyFrom || readyTo ? ` (заранее: ${[readyFrom && "уходящий", readyTo && "входящий"].filter(Boolean).join(", ")})` : ""}${done ? ", не успели — кусками" : ""}`);
        if (done) return release();
        // Система отняла видеокарту посреди ленты — сразу конечный слайд, без застывшей картинки.
        const warmed = sceneWarmFor(from, to);
        const viewAt = performance.now();
        view = sceneView(stage, from, to, gl.scene, size, scale, finish);
        release();
        if (!view) return giveUp();
        clearTimeout(late);
        // Лента до `start` стоит: опоздание картинок съедает только эту стоянку, сам поворот идёт полностью.
        const now = performance.now();
        if (now - began > lead) began = now - lead;
        view.draw((now - began) / durationMs);
        this.note?.(`${gl.name}: видеокарта ${Math.round(now - viewAt)} мс${warmed ? " (заранее)" : ""}, первый кадр ${Math.round(performance.now() - now)} мс`);
        outgoing.style.visibility = "hidden";
        incoming.style.visibility = "hidden";
        frame = requestAnimationFrame(tick);
      }, giveUp);
    });
  }

  /** Переход кадрами CSS: слои, накладка, куски-копии слайда. */
  private playFrames(stage: HTMLElement, outgoing: HTMLElement, incoming: HTMLElement, transition: Transition): Promise<void> {
    const slideNodes = outgoing.getElementsByTagName("*").length + incoming.getElementsByTagName("*").length;
    const f = transitionFrames(transition, { width: stage.clientWidth || 1920, height: stage.clientHeight || 1080 }, { slideNodes, background: slideBackground(outgoing) });
    incoming.style.zIndex = f.incomingOnTop ? "2" : "1";
    outgoing.style.zIndex = f.incomingOnTop ? "1" : "2";
    const prevBackdrop = stage.style.background;
    if (f.backdrop) stage.style.background = f.backdrop;
    if (f.outgoingMask) {
      outgoing.style.setProperty("mask-image", f.outgoingMask.image);
      outgoing.style.setProperty("mask-repeat", f.outgoingMask.repeat);
    }
    const opts: KeyframeAnimationOptions = { duration: transition.durationMs, easing: f.easing ?? EASE, fill: "both" };
    const runs: Promise<void>[] = [];
    const anims: Animation[] = [];
    const run = (a: Animation) => {
      anims.push(a);
      runs.push(this.track(a));
    };
    // Заливка прошлого перехода держит на слайде его точку вращения («Бельевая верёвка» — над слайдом): без своей точки
    // кадры крутились бы вокруг чужой.
    const centred = (frames: Keyframe[]) => frames.map((k) => (k.transformOrigin === undefined ? { transformOrigin: "50% 50%", ...k } : k));
    if (f.backdropFrames) run(stage.animate(f.backdropFrames, opts));
    if (f.outgoing.length) run(outgoing.animate(centred(f.outgoing), opts));
    if (f.incoming.length) run(incoming.animate(centred(f.incoming), opts));
    let overlay: HTMLDivElement | null = null;
    if (f.overlay) {
      overlay = document.createElement("div");
      const { size, width, background, shadow } = f.overlay;
      const shape = document.createElement("div");
      Object.assign(shape.style, { position: "absolute", left: "50%", top: "50%", width: `${width ?? size}px`, height: `${size}px`, borderRadius: width ? "0" : "50%", background });
      // Тень — фильтр обёртки: фильтр самой фигуры срезала бы её обрезка (clip-path).
      Object.assign(overlay.style, { position: "absolute", inset: "0", pointerEvents: "none", zIndex: "3", overflow: "hidden", filter: shadow ?? "" });
      overlay.appendChild(shape);
      stage.appendChild(overlay);
      run(shape.animate(f.overlay.keyframes, opts));
    }
    // Куски: копии слайда со своей обрезкой и кадрами; сам слайд на время перехода скрыт.
    const pieces = (f.pieces ?? []).map((p) => {
      const source = p.of === "outgoing" ? outgoing : incoming;
      const copy = source.cloneNode(true) as HTMLElement;
      copy.removeAttribute("id");
      for (const el of copy.querySelectorAll("[id]")) el.removeAttribute("id");
      if (p.box) {
        // Обёртка размером с кусок; копия слайда внутри сдвинута так, что в рамку попадает ровно её часть.
        const { x, y, width, height } = p.box;
        const frame = document.createElement("div");
        Object.assign(frame.style, { position: "absolute", left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`, overflow: "hidden", clipPath: p.clip ?? "", transformOrigin: p.origin, backfaceVisibility: "hidden", pointerEvents: "none", zIndex: pieceZIndex(p, source.style.zIndex) });
        // Слой — только у рамки: копия внутри рисуется в него. Свой слой у каждой копии (will-change из .show-layer) —
        // это полноэкранный буфер на кусок: сотни мегабайт и долгий первый кадр.
        Object.assign(copy.style, { inset: "auto", left: `${-x}px`, top: `${-y}px`, width: `${stage.clientWidth || 1920}px`, height: `${stage.clientHeight || 1080}px`, zIndex: "", willChange: "auto", backfaceVisibility: "visible" });
        frame.appendChild(copy);
        if (p.shade) {
          const shade = document.createElement("div");
          Object.assign(shade.style, { position: "absolute", inset: "0", pointerEvents: "none" });
          frame.appendChild(shade);
          run(shade.animate(p.shade, opts));
        }
        stage.appendChild(frame);
        run(frame.animate(p.keyframes, opts));
        return frame;
      }
      Object.assign(copy.style, { clipPath: p.clip ?? "", transformOrigin: p.origin, backfaceVisibility: "hidden", pointerEvents: "none" });
      copy.style.zIndex = pieceZIndex(p, source.style.zIndex);
      stage.appendChild(copy);
      run(copy.animate(p.keyframes, opts));
      return copy;
    });
    const hidden = [outgoing, incoming].filter((el) => f.pieces?.some((p) => (p.of === "outgoing" ? outgoing : incoming) === el));
    for (const el of hidden) el.style.visibility = "hidden";
    if (pieces.length) {
      // Копий много: стоят на первом кадре, пока браузер их не нарисует, иначе первый видимый кадр — уже середина перехода.
      for (const a of anims) a.pause();
      const start = () => {
        for (const a of anims) if (a.playState === "paused") a.play();
      };
      requestAnimationFrame(() => requestAnimationFrame(start));
      // В скрытой вкладке кадры не рисуются — запасной таймер, чтобы переход не повис.
      setTimeout(start, 100);
    }
    return Promise.all(runs).then(() => {
      // Анимация с заливкой держит свою копию слайда, пока её не отменят, — даже удалённую со страницы (WebKit).
      for (const a of anims) {
        const target = (a.effect as KeyframeEffect | null)?.target;
        if (target !== outgoing && target !== incoming) a.cancel();
      }
      for (const copy of pieces) copy.remove();
      for (const el of hidden) el.style.visibility = "";
      overlay?.remove();
      if (f.outgoingMask) {
        outgoing.style.removeProperty("mask-image");
        outgoing.style.removeProperty("mask-repeat");
      }
      stage.style.background = prevBackdrop;
      incoming.style.zIndex = "";
    });
  }

  /**
   * Общие объекты едут из старой рамки в новую (с другим видом — ещё и тают друг в друга),
   * остальное на новом слайде проявляется поверх старого.
   */
  private playMagicMove(
    outgoing: HTMLElement,
    incoming: HTMLElement,
    pairs: MagicPair[],
    durationMs: number,
    fadeUnmatched: boolean,
    text?: { unit: Exclude<TextUnit, "object">; from: string[]; to: string[] },
  ): Promise<void> {
    const opts: KeyframeAnimationOptions = { duration: durationMs, easing: MAGIC_MOVE_EASE, fill: "both" };
    incoming.style.zIndex = "2";
    outgoing.style.zIndex = "1";
    const runs: Promise<void>[] = [];
    const moved = new Set<Element>();
    const movedOut = new Set<Element>();
    // Слова и буквы с парами и их цвета — одним проходом до того, как что-то скрыто:
    // иначе каждое чтение цвета после скрытия заставляет браузер заново считать стили.
    const textMoves = text ? textUnitMoves(outgoing, incoming, text) : undefined;
    for (const p of pairs) {
      const a = topLevel(outgoing, p.from);
      const b = topLevel(incoming, p.to);
      if (!a || !b) continue;
      const wa = magicWrap(a, p.fromFrame);
      const wb = magicWrap(b, p.toFrame);
      moved.add(wb);
      movedOut.add(wa);
      const fade = p.same ? [{}, {}] : [{ opacity: 0 }, { opacity: 1 }];
      runs.push(this.track(wb.animate([{ transform: morph(p.toFrame, p.fromFrame), ...fade[0] }, { transform: morph(p.toFrame, p.toFrame), ...fade[1] }], opts)));
      if (p.same) wa.style.visibility = "hidden";
      else runs.push(this.track(wa.animate([{ transform: morph(p.fromFrame, p.fromFrame), opacity: 1 }, { transform: morph(p.fromFrame, p.toFrame), opacity: 0 }], opts)));
    }
    // Фон нового слайда всегда наплывает; объекты без пары — по флажку «Несопоставленные объекты гаснут».
    const objectsAppear = unmatchedAppear(fadeUnmatched);
    if (text && textMoves) {
      // Слова или буквы: одинаковые едут из старых мест в новые, остальные — как объекты без пары.
      for (const { from, to, fromFill, toFills } of textMoves.moves) {
        for (const u of from.uses) u.style.visibility = "hidden";
        pinUnitPivot(to.uses);
        to.uses.forEach((u, k) => {
          const m = unitMorph(from.box!, to.box!, toSlide(incoming, u.parentElement));
          runs.push(this.track(u.animate([{ transform: `matrix(${m.a}, ${m.b}, ${m.c}, ${m.d}, ${m.e}, ${m.f})` }, { transform: "matrix(1, 0, 0, 1, 0, 0)" }], opts)));
          // Другой цвет на новом месте — перетекает за путь, как у Keynote.
          const recolor = unitRecolor(fromFill, toFills[k]);
          if (recolor) runs.push(this.track(u.animate(recolor, opts)));
        });
      }
      for (const u of textMoves.unpaired) {
        for (const el of u.uses) runs.push(this.track(el.animate(objectsAppear.keyframes, { ...opts, easing: objectsAppear.easing })));
      }
      for (const id of text.to) {
        const top = topLevel(incoming, id);
        if (top) moved.add(top);
      }
    }
    const svg = incoming.querySelector("svg");
    for (const child of svg ? [...svg.children] : []) {
      if (child.tagName.toLowerCase() === "defs" || moved.has(child)) continue;
      const isObject = child.matches("[data-object-id]") || child.querySelector("[data-object-id]") !== null;
      // Фон нового слайда наплывает за весь путь; объекты — в сроки Keynote.
      if (isObject) runs.push(this.track(magicWrap(child).animate(objectsAppear.keyframes, { ...opts, easing: objectsAppear.easing })));
      else runs.push(this.track(magicWrap(child).animate([{ opacity: 0 }, { opacity: 1 }], opts)));
    }
    // Старые объекты без пары гаснут в начале пути (или пропадают сразу), а не тают под наплывом нового фона.
    const vanish = unmatchedVanish(fadeUnmatched);
    const svgOut = outgoing.querySelector("svg");
    for (const child of svgOut ? [...svgOut.children] : []) {
      if (movedOut.has(child)) continue;
      const isObject = child.matches("[data-object-id]") || child.querySelector("[data-object-id]") !== null;
      if (!isObject) continue;
      if (vanish) runs.push(this.track(magicWrap(child).animate(vanish.keyframes, { ...opts, easing: vanish.easing })));
      else (child as SVGElement).style.visibility = "hidden";
    }
    return Promise.all(runs).then(() => {
      incoming.style.zIndex = "";
      // Матрицы пути посчитаны от начала координат группы; дальше буквы снова крутятся от центра рамки.
      if (textMoves) releaseUnitPivot(textMoves.moves.flatMap((m) => m.to.uses));
    });
  }
}

type SlideUnit = ReturnType<typeof slideUnits>[number];

/** Пары слов или букв «Волшебного сдвига» с цветами старого и новых глифов и новые без пары. */
function textUnitMoves(
  outgoing: HTMLElement,
  incoming: HTMLElement,
  text: { unit: Exclude<TextUnit, "object">; from: string[]; to: string[] },
): { moves: { from: SlideUnit; to: SlideUnit; fromFill: string; toFills: string[] }[]; unpaired: SlideUnit[] } {
  const olds = slideUnits(outgoing, text.from, text.unit);
  const news = slideUnits(incoming, text.to, text.unit);
  const paired = new Set<number>();
  const moves: { from: SlideUnit; to: SlideUnit; fromFill: string; toFills: string[] }[] = [];
  for (const [i, j] of matchUnits(olds, news)) {
    const from = olds[i];
    const to = news[j];
    if (!from.box || !to.box) continue;
    paired.add(j);
    moves.push({ from, to, fromFill: from.uses[0] ? getComputedStyle(from.uses[0]).fill : "", toFills: to.uses.map((u) => getComputedStyle(u).fill) });
  }
  return { moves, unpaired: news.filter((_, j) => !paired.has(j)) };
}

/** Текстовые объекты слайда (их ведут слова и буквы). */
function textIds(slide: Slide): string[] {
  return slide.objects.filter((o) => o.content.type === "text").map((o) => o.id);
}

/** Слова или буквы текстовых объектов слоя по порядку: текст (`data-t`), глифы и рамка на слайде. */
function slideUnits(layer: HTMLElement, ids: string[], unit: Exclude<TextUnit, "object">): { key: string; group: string; uses: SVGElement[]; box: Box | null }[] {
  const svg = layer.querySelector("svg");
  const toRoot = svg?.getCTM?.()?.inverse();
  const out: { key: string; group: string; uses: SVGElement[]; box: Box | null }[] = [];
  for (const id of ids) {
    const top = topLevel(layer, id);
    if (!top) continue;
    for (const uses of textUnits(top, unit)) {
      const key = uses.map((u) => u.getAttribute("data-t") ?? "").join("");
      const b = toRoot ? unitBoxes(svg as unknown as SVGGElement, [uses])?.[0] : undefined;
      // Куски букв подряд — только внутри слова: Keynote не собирает «лама» из «мыла мама».
      const group = unit === "character" ? `${id} ${uses[0]?.getAttribute("data-w") ?? ""}` : id;
      out.push({ key, group, uses, box: b ? { x: b.x, y: b.y, width: b.w, height: b.h } : null });
    }
  }
  return out;
}

/** Преобразование группы `el` в координаты слайда (корня SVG слоя). */
function toSlide(layer: HTMLElement, el: Element | null): Affine {
  const svg = layer.querySelector("svg");
  const root = svg?.getCTM?.();
  const own = (el as SVGGraphicsElement | null)?.getCTM?.();
  if (!root || !own) return { a: 1, b: 0, c: 0, d: 1, e: 0, f: 0 };
  const m = root.inverse().multiply(own);
  return { a: m.a, b: m.b, c: m.c, d: m.d, e: m.e, f: m.f };
}

/** Элемент верхнего уровня SVG, внутри которого объект (с обёртками сборок); скрытый сборкой — null. */
function topLevel(layer: HTMLElement, object: string): Element | null {
  const el = layer.querySelector(`[data-object-id="${CSS.escape(object)}"]`);
  if (!el || el.closest("[data-hidden]")) return null;
  let top: Element = el;
  while (top.parentElement && top.parentElement.tagName.toLowerCase() !== "svg") top = top.parentElement;
  return top.parentElement ? top : null;
}

/** Своя обёртка: CSS-анимация не затирает transform и opacity самого объекта. */
function magicWrap(el: Element, frame?: MagicPair["fromFrame"]): SVGGElement {
  const wrap = document.createElementNS("http://www.w3.org/2000/svg", "g");
  wrap.setAttribute("class", "show-magic");
  if (frame) wrap.style.transformOrigin = frameCenter(frame);
  el.replaceWith(wrap);
  wrap.appendChild(el);
  return wrap;
}

/** Размер объекта в единицах слайда; если его не узнать — undefined. */
function objectBox(el: SVGGraphicsElement): Size | undefined {
  try {
    const b = el.getBBox();
    return b.width > 0 && b.height > 0 ? { width: b.width, height: b.height } : undefined;
  } catch {
    return undefined;
  }
}
