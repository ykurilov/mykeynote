// Анимация: переходы слайда и сборки объектов.
import type { MouseEvent } from "react";
import type { Acceleration } from "../../../bindings/Acceleration";
import type { Build } from "../../../bindings/Build";
import { useAnimatePhase } from "./animatePhase";
import type { BuildEffect } from "../../../bindings/BuildEffect";
import type { Direction } from "../../../bindings/Direction";
import type { LineDrawDirection } from "../../../bindings/LineDrawDirection";
import type { TextOrder } from "../../../bindings/TextOrder";
import type { RevolveCorner } from "../../../bindings/RevolveCorner";
import type { SwooshFrom } from "../../../bindings/SwooshFrom";
import type { TextUnit } from "../../../bindings/TextUnit";
import type { ZoomMotion } from "../../../bindings/ZoomMotion";
import type { Transition } from "../../../bindings/Transition";
import type { TransitionEffect } from "../../../bindings/TransitionEffect";
import { execute, previewBuilds, previewTransition, seal } from "../../actions";
import { useEditor } from "../../editorState";
import { DURATION_SLIDER_STEPS, MAX_BUILD_MS, durationFromSlider, durationToSlider, hasTextBuildOptions, TEXT_ANIMATION_UNITS, textDeliveryOptions } from "../../logic/buildControls";
import { BUILDS, type BuildKind, buildsForObjects, chartRangeChoices, defaultBuildMs, hasDuration, isMediaPlaybackKind, isOpenLineObject, moveBuild } from "../../logic/buildOrder";
import { toggleMediaPlay } from "../../mediaActions";
import { newBuildId } from "../../logic/objects";
import { defaultTransitionMs } from "../../logic/transitionDurations";
import { type EffectList, recentEffects, rememberEffect } from "../../logic/recentEffects";
import { Checkbox, ColorWell, NumberField, Row, Section, Select, Slider } from "../controls";
import { chartDeliveries, chartSteps, NO_TEXT_CHOICE, paragraphSteps, tableSteps } from "../../../show/schedule";

import type { MenuEntry } from "../Popover";

import { ActionBody } from "./ActionPanel";
import { BuildOrderButton, BuildOrderWindow } from "./BuildOrderWindow";
import { Body, Heading, Tabs, useSelection } from "./common";
import { EffectPickerHost, pickEffect } from "./EffectPicker";
import { PictureSelect } from "./PictureSelect";
import { BUILD_ICONS, BuildEffectIcon, MultipleEffectsIcon, TRANSITION_ICONS, TransitionEffectIcon } from "./effectIcons";
import "./slide-animate-document.css";

// ---------- Анимация

export const DIRECTIONS: { value: Direction; label: string; icon: string }[] = [
  { value: "left", label: "Справа налево", icon: "←" },
  { value: "right", label: "Слева направо", icon: "→" },
  { value: "down", label: "Сверху вниз", icon: "↓" },
  { value: "up", label: "Снизу вверх", icon: "↑" },
];

/** Направления «Вращения» в Keynote 14: угол с петлёй, стрелка — куда входит слайд (K102). */
export const REVOLVE_CORNERS: { value: RevolveCorner; label: string; icon: string }[] = [
  { value: "topLeft", label: "Сверху слева", icon: "↘" },
  { value: "topRight", label: "Сверху справа", icon: "↙" },
  { value: "bottomLeft", label: "Снизу слева", icon: "↗" },
  { value: "bottomRight", label: "Снизу справа", icon: "↖" },
];

/** Направления «Стирания» в Keynote 14: откуда идёт край (замер 01.12). */
const WIPE_DIRECTIONS: { value: Direction; label: string; icon: string }[] = [
  { value: "right", label: "Слева", icon: "→" },
  { value: "left", label: "Справа", icon: "←" },
  { value: "down", label: "Сверху", icon: "↓" },
  { value: "up", label: "Снизу", icon: "↑" },
];

/** Направления «Бельевой верёвки» (K101) и «Кручения» (K105) в Keynote 14: только в стороны. */
const CLOTHESLINE_DIRECTIONS: { value: Direction; label: string; icon: string }[] = [
  { value: "right", label: "Слева направо", icon: "→" },
  { value: "left", label: "Справа налево", icon: "←" },
];

/** Направления «Жалюзи» и «Перелистывания» в порядке списка Keynote 14 (K105). */
const KEYNOTE_ORDER_DIRECTIONS: { value: Direction; label: string; icon: string }[] = [
  { value: "right", label: "Слева направо", icon: "→" },
  { value: "left", label: "Справа налево", icon: "←" },
  { value: "down", label: "Сверху вниз", icon: "↓" },
  { value: "up", label: "Снизу вверх", icon: "↑" },
];

/** «Отражение» в Keynote 14 (K108): откуда приходит новая стена. */
const REFLECTION_DIRECTIONS: { value: Direction; label: string; icon: string }[] = [
  { value: "left", label: "Слева", icon: "→" },
  { value: "right", label: "Справа", icon: "←" },
];

/** «Со свистом» в Keynote 14 (K108): откуда прилетает новый слайд. Стрелки свои, по смыслу как у Keynote:
 *  «По центру» — в обе стороны от точки, «Слева» — вправо, «Справа» — влево. Список, как у Keynote, раскрывается вниз от кнопки. */
export const SWOOSH_DIRECTIONS: { value: SwooshFrom; label: string; icon: string }[] = [
  { value: "center", label: "По центру", icon: "←•→" },
  { value: "left", label: "Слева", icon: "→" },
  { value: "right", label: "Справа", icon: "←" },
];

/** «Конфетти» в Keynote 14 (K101): «Невесомость» по умолчанию. */
const CONFETTI_MOTIONS = [
  { value: "gravity", label: "Гравитация" },
  { value: "float", label: "Невесомость" },
] as const;

export type TransitionKind = TransitionEffect["type"];
const TRANSITION_GROUP = "Появление и перемещение";
const TURN_GROUP = "Перевернуть, повернуть и изменить масштаб";
/** Группа Keynote с «Качелями», «Мерцанием» и «Сверканием»; название по кадру K102. */
const TEXT_GROUP = "Текст";
/** Переходы под названиями Keynote, по алфавиту внутри его групп. */
export const TRANSITIONS: { value: TransitionKind; label: string; group?: string }[] = [
  { value: "magicMove", label: "Волшебный сдвиг" },
  { value: "clothesline", label: "Бельевая веревка", group: TRANSITION_GROUP },
  { value: "push", label: "Выталкивание", group: TRANSITION_GROUP },
  { value: "fadeAndMove", label: "Выцветание и перемещение", group: TRANSITION_GROUP },
  { value: "iris", label: "Диафрагма", group: TRANSITION_GROUP },
  { value: "droplet", label: "Капля", group: TRANSITION_GROUP },
  { value: "confetti", label: "Конфетти", group: TRANSITION_GROUP },
  { value: "dissolve", label: "Наплыв", group: TRANSITION_GROUP },
  { value: "fadeThroughColor", label: "Наплыв цветом", group: TRANSITION_GROUP },
  { value: "switch", label: "Переключение", group: TRANSITION_GROUP },
  { value: "drop", label: "Сброс", group: TRANSITION_GROUP },
  { value: "reveal", label: "Сдвиг", group: TRANSITION_GROUP },
  { value: "grid", label: "Сетка", group: TRANSITION_GROUP },
  { value: "moveIn", label: "Смещение внутрь", group: TRANSITION_GROUP },
  { value: "wipe", label: "Стирание", group: TRANSITION_GROUP },
  { value: "revolve", label: "Вращение", group: TURN_GROUP },
  { value: "doors", label: "Двери", group: TURN_GROUP },
  { value: "revolvingDoor", label: "Дверь-вертушка", group: TURN_GROUP },
  { value: "blinds", label: "Жалюзи", group: TURN_GROUP },
  { value: "flip", label: "Зеркально", group: TURN_GROUP },
  { value: "flop", label: "Зеркальное отображение", group: TURN_GROUP },
  { value: "twirl", label: "Кружение", group: TURN_GROUP },
  { value: "twist", label: "Кручение", group: TURN_GROUP },
  { value: "cube", label: "Куб", group: TURN_GROUP },
  { value: "zoom", label: "Масштаб", group: TURN_GROUP },
  { value: "mosaic", label: "Мозаика", group: TURN_GROUP },
  { value: "reflection", label: "Отражение", group: TURN_GROUP },
  { value: "fall", label: "Падение", group: TURN_GROUP },
  { value: "pageFlip", label: "Перелистывание", group: TURN_GROUP },
  { value: "swap", label: "Смена", group: TURN_GROUP },
  { value: "swoosh", label: "Со свистом", group: TURN_GROUP },
  { value: "colorPlanes", label: "Цветовые плоскости", group: TURN_GROUP },
  { value: "swing", label: "Качели", group: TEXT_GROUP },
];

export { BUILDS, type BuildKind };

export function makeTransitionEffect(
  kind: TransitionKind,
  direction: Direction,
): TransitionEffect {
  switch (kind) {
    case "dissolve":
      return { type: "dissolve" };
    case "fadeThroughColor":
      return { type: "fadeThroughColor", color: "#000000" };
    case "cube":
    case "flip":
      // «Отскок» у Keynote 14 включён по умолчанию.
      return { type: kind, direction, bounce: true };
    case "iris":
      return { type: kind, inward: false };
    case "zoom":
      // Keynote 14: «Вверх», «Отскок» выключен (замер K96).
      return { type: kind, motion: "up", bounce: false };
    case "swing":
    case "fall":
    case "drop":
    case "twirl":
    case "switch":
    case "swap":
    case "droplet":
    case "doors":
      return { type: kind };
    case "blinds":
    case "pageFlip":
    case "mosaic":
      // Keynote 14.5: «Справа налево».
      return { type: kind, direction: "left" };
    case "colorPlanes":
      // Keynote 14.5: «Слева направо».
      return { type: kind, direction: "right" };
    case "revolvingDoor":
      // Keynote 14: «Справа налево» — новый слайд приходит слева, «Отскок» включён (K108).
      return { type: kind, direction: "left", bounce: true };
    case "reflection":
      // Keynote 14: «Слева» — новая стена приходит слева (K108).
      return { type: kind, direction: "left" };
    case "flop":
      // Keynote 14: «Сверху вниз» (K108).
      return { type: kind, direction: "down" };
    case "swoosh":
      // Keynote 14: «Слева» (K108).
      return { type: kind, direction: "left" };
    case "twist":
      // Keynote 14: «Слева направо», других сторон, кроме «Справа налево», нет (K105); «Наклон» 3,3 (K106).
      return { type: kind, direction: "right", tilt: TWIST_TILT_DEFAULT };
    case "confetti":
      return { type: kind, gravity: false };
    case "clothesline":
      // Keynote 14: «Справа налево» (K101); вверх и вниз верёвка не ездит.
      return { type: kind, direction: direction === "right" ? "right" : "left" };
    case "grid":
      // Keynote 14: «Слева» — новый слайд приходит слева, сетка едет вправо (K101).
      return { type: kind, direction: "right" };
    case "magicMove":
      return { type: kind, fadeUnmatched: true };
    case "revolve":
      // Keynote 14: «Сверху слева» (K102); у сторон нет пары среди углов.
      return { type: kind, direction: "topLeft" };
    default:
      return { type: kind, direction };
  }
}

/** Выбор перехода в списке: новый берёт длительность Keynote для своего эффекта, смена эффекта
 *  сохраняет прежнюю длительность и запуск, как «Изменить» у Keynote. */
export function pickTransition(current: Transition | undefined, kind: TransitionKind, direction: Direction): Transition {
  const effect = makeTransitionEffect(kind, direction);
  return current ? { ...current, effect } : { effect, durationMs: defaultTransitionMs(kind), trigger: { type: "onClick" } };
}

export function makeBuildEffect(
  kind: BuildKind,
  direction: Direction,
  openLine = true,
): BuildEffect {
  switch (kind) {
    case "moveIn":
      return { type: kind, direction, bounce: true };
    case "wipe":
    case "fadeAndMove":
    case "skid":
    case "driftAndScale":
      return { type: kind, direction };
    case "sparkle":
    case "flyIn":
    case "swoosh":
    case "drift":
    case "blinds":
      return { type: kind, direction };
    case "mirror":
    case "cube":
      return { type: kind, direction, bounce: true };
    case "spinAndScale":
      return { type: kind, clockwise: true };
    case "keyboard":
      return { type: kind, order: "forward", cursor: true };
    case "lineDraw":
      return {
        type: "lineDraw",
        direction: openLine ? "startToEnd" : "clockwise",
        includeEndpoints: true,
        acceleration: "easeInOut",
      };
    default:
      return { type: kind };
  }
}

/** Направление новой сборки как у Keynote (замер K80) — у этих эффектов оно своё, не из панели. */
const KEYNOTE_DIRECTION: Partial<Record<BuildKind, Direction>> = { blinds: "left", mirror: "right", cube: "right" };

/** Эффект новой сборки, выбранной в панели: как у агента и файла — с умолчаниями Keynote. */
export function newBuildEffect(kind: BuildKind, panelDirection: Direction, openLine = true): BuildEffect {
  return makeBuildEffect(kind, KEYNOTE_DIRECTION[kind] ?? panelDirection, openLine);
}

/** Блок эффекта: «Нет эффекта» и синяя кнопка, либо значок, название и «Изменить». */
export function EffectBlock<K extends string>({
  empty,
  current,
  mixed,
  options,
  onPick,
  onRemove,
  onPreview,
  recent,
  place,
}: {
  empty: string;
  /** Где стоит блок: отступ до линии под ним у Keynote свой на каждой вкладке. */
  place: "build" | "transition";
  /** Какой список «Недавних» вести: последние выбранные эффекты наверху меню. */
  recent?: EffectList;
  /** «Просмотреть»: проиграть эффект на холсте. */
  onPreview?: () => void;
  current: K | null;
  /** Выбрано несколько слайдов с разными эффектами, как в Keynote («Несколько эффектов»). */
  mixed?: boolean;
  /** Эффекты; `group` — заголовок группы в меню, как в Keynote. */
  options: { value: K; label: string; group?: string }[];
  onPick: (k: K) => void;
  onRemove: () => void;
}) {
  const pick = (k: K) => {
    if (recent) rememberEffect(recent, k);
    onPick(k);
  };
  const recentOptions = recent ? recentEffects(recent).flatMap((k) => options.filter((o) => o.value === k)) : [];
  const menu = (e: MouseEvent<HTMLElement>) =>
    pickEffect(e, [
      { label: "Нет", checked: !mixed && current === null, onSelect: !mixed && current === null ? () => undefined : onRemove },
      ...(recentOptions.length
        ? (["separator", { label: "Недавние эффекты", disabled: true, onSelect: () => undefined }, ...recentOptions.map((o) => ({ label: o.label, checked: false, onSelect: () => pick(o.value) }))] as MenuEntry[])
        : []),
      ...options.flatMap((o, i): MenuEntry[] => [
        ...(i === 0 || o.group !== options[i - 1].group
          ? (["separator", ...(o.group ? [{ label: o.group, disabled: true, onSelect: () => undefined }] : [])] as MenuEntry[])
          : []),
        { label: o.label, checked: !mixed && o.value === current, onSelect: () => pick(o.value) },
      ]),
    ]);
  if (mixed)
    return (
      <div className={`effect-block effect-block--set effect-block--${place}`}>
        <MultipleEffectsIcon />
        <div className="effect-block__column">
          <div className="effect-block__name">Несколько эффектов</div>
          <div className="effect-block__buttons">
            <button className="push-btn effect-block__change" onClick={menu}>
              Изменить
            </button>
            <button className="push-btn effect-block__change effect-block__preview" disabled>
              Просмотреть
            </button>
          </div>
        </div>
      </div>
    );
  if (!current)
    return (
      <div className="effect-block">
        <div className="effect-block__none">{empty}</div>
        <button className="primary-btn" onClick={menu}>
          Добавить эффект
        </button>
      </div>
    );
  return (
    <div className={`effect-block effect-block--set effect-block--${place}`}>
      {place === "build" && Object.hasOwn(BUILD_ICONS, current) ? (
        <BuildEffectIcon effect={current} />
      ) : place === "transition" && Object.hasOwn(TRANSITION_ICONS, current) ? (
        <TransitionEffectIcon effect={current as TransitionKind} />
      ) : (
        <span className="effect-block__icon" data-effect={current} aria-hidden />
      )}
      <div className="effect-block__column">
        <div className="effect-block__name">
          {options.find((o) => o.value === current)?.label ?? current}
        </div>
        <div className="effect-block__buttons">
          <button className="push-btn effect-block__change" onClick={menu}>
            Изменить
          </button>
          {onPreview ? (
            <button className="push-btn effect-block__change effect-block__preview" onClick={onPreview}>
              Просмотреть
            </button>
          ) : null}
        </div>
      </div>
    </div>
  );
}

/** «Наклон» нового «Кручения» и пределы ползунка у Keynote 14 (K106); те же числа в mk-model. */
const TWIST_TILT_DEFAULT = 3.3;
const TWIST_TILT_MIN = 1;
const TWIST_TILT_MAX = 10;

/** «Кручение»: «Наклон», как у Keynote 14 — отдельный блок под «Начать переход», ползунок и поле со стрелками. */
export function TwistTilt({
  effect,
  mixed,
  onChange,
}: {
  effect: Extract<TransitionEffect, { type: "twist" }>;
  mixed?: boolean;
  onChange: (effect: TransitionEffect, final: boolean) => void;
}) {
  const set = (v: number, final: boolean) => onChange({ ...effect, tilt: Math.round(Math.min(TWIST_TILT_MAX, Math.max(TWIST_TILT_MIN, v)) * 10) / 10 }, final);
  return (
    <Section title="Наклон">
      <div className="insp-line duration-line">
        <Slider label="Наклон" min={TWIST_TILT_MIN} max={TWIST_TILT_MAX} step={0.1} value={effect.tilt} onChange={set} />
        <NumberField
          label="Наклон"
          value={mixed ? "mixed" : effect.tilt}
          mixedHint={mixed ? effect.tilt : undefined}
          min={TWIST_TILT_MIN}
          max={TWIST_TILT_MAX}
          step={0.1}
          decimals={1}
          width={76}
          onCommit={(v) => set(v, true)}
        />
      </div>
    </Section>
  );
}

/** Длительность, как в Keynote: ползунок (0,1–5 с) и поле со стрелками. */
function DurationLine({
  label,
  ms,
  mixed,
  onChange,
}: {
  label: string;
  ms: number;
  mixed?: boolean;
  onChange: (ms: number, final: boolean) => void;
}) {
  return (
    <div className="insp-line duration-line">
      <Slider label={label} min={0} max={DURATION_SLIDER_STEPS} value={durationToSlider(ms)} onChange={(v, final) => onChange(durationFromSlider(v), final)} />
      <NumberField
        label={label}
        value={mixed ? "mixed" : ms / 1000}
        mixedHint={mixed ? ms / 1000 : undefined}
        min={0.1}
        max={MAX_BUILD_MS / 1000}
        step={0.1}
        suffix="с"
        decimals={Number.isInteger(ms / 1000) ? 0 : 1}
        width={76}
        onCommit={(s) => onChange(Math.round(s * 1000), true)}
      />
    </div>
  );
}

/** Одно общее значение у всех выделенных слайдов, либо «mixed», если значения различаются. */
function sameOrMixed<V>(values: readonly V[]): V | "mixed" {
  return values.every((v) => v === values[0]) ? values[0] : "mixed";
}

export function AnimatePanel() {
  const { presentation, slide, objects } = useSelection();
  const selectedSlides = useEditor((s) => s.selectedSlides);
  if (!slide)
    return (
      <>
        <Heading>Переходы</Heading>
        <Body footer={<BuildOrderButton />}>
          <p className="insp-empty">Нет слайда</p>
        </Body>
      </>
    );
  if (objects.length) return <BuildPanel />;
  // Как в Keynote: переход и его настройки применяются ко всем слайдам, выделенным в навигаторе.
  const chosen = presentation ? presentation.slides.filter((s) => selectedSlides.includes(s.id)) : [];
  const targets = chosen.length ? chosen : [slide];
  const lead = targets.find((s) => s.id === slide.id) ?? targets[0];
  const effectTypes = new Set(targets.map((s) => s.transition?.effect.type ?? null));
  const mixedEffects = effectTypes.size > 1;
  const hasAnyTransition = targets.some((s) => Boolean(s.transition));
  const t = mixedEffects ? undefined : lead.transition;
  const sameEffects = t ? targets.map((s) => s.transition!.effect) : [];
  const mixedDuration = t ? targets.some((s) => s.transition?.durationMs !== t.durationMs) : false;
  // Сторона для смены эффекта; угол «Вращения» сторонам не переносится.
  const direction: Direction =
    t && "direction" in t.effect && t.effect.type !== "revolve" && t.effect.type !== "swoosh" ? t.effect.direction : "left";
  const directionValue: Direction | "mixed" =
    t && "direction" in t.effect && t.effect.type !== "revolve" && t.effect.type !== "swoosh"
      ? sameOrMixed(sameEffects.map((e) => ("direction" in e && e.type !== "revolve" && e.type !== "swoosh" ? e.direction : "left")))
      : "left";
  const triggerType = sameOrMixed(targets.map((s) => s.transition?.trigger.type ?? "onClick"));
  const allAuto = triggerType === "automatic";
  const leadDelaySec = lead.transition?.trigger.type === "automatic" ? lead.transition.trigger.delayMs / 1000 : 0.5;
  const mixedDelay =
    allAuto &&
    targets.some(
      (s) => (s.transition?.trigger.type === "automatic" ? s.transition.trigger.delayMs : 500) !== Math.round(leadDelaySec * 1000),
    );
  const targetKey = targets.map((s) => s.id).join(",");
  const applyAll = (
    build: (s: (typeof targets)[number]) => Transition | undefined,
    label: string,
    coalesce?: string,
    final?: boolean,
  ) => {
    const cmd =
      targets.length === 1
        ? { type: "setTransition" as const, slide: targets[0].id, transition: build(targets[0]) }
        : {
            type: "batch" as const,
            label,
            commands: targets.map((s) => ({ type: "setTransition" as const, slide: s.id, transition: build(s) })),
          };
    void execute(cmd, coalesce).then(() => (final ? seal() : undefined));
  };
  const patchEffect = (
    patch: (effect: TransitionEffect) => TransitionEffect,
    label = "параметры перехода",
    coalesce?: string,
    final?: boolean,
  ) =>
    applyAll(
      (s) => (s.transition ? { ...s.transition, effect: patch(s.transition.effect) } : undefined),
      label,
      coalesce,
      final,
    );
  const setTrigger = (trigger: Transition["trigger"]) =>
    applyAll((s) => (s.transition ? { ...s.transition, trigger } : undefined), "запуск перехода");
  return (
    <>
      <Heading>Переходы</Heading>
      <Body footer={<BuildOrderButton />}>
        <EffectBlock
          place="transition"
          empty="Нет эффекта перехода"
          current={t?.effect.type ?? null}
          mixed={mixedEffects}
          options={TRANSITIONS}
          onPick={(k) => applyAll((s) => pickTransition(s.transition, k, direction), "переход выбранных слайдов")}
          onRemove={() => applyAll(() => undefined, "удаление перехода")}
          recent="transition"
          onPreview={t ? () => previewTransition(lead.id) : undefined}
        />
        {t ? (
          <Section title={transitionDurationTitle(t.effect)}>
            <DurationLine
              label="Длительность перехода"
              ms={t.durationMs}
              mixed={mixedDuration}
              onChange={(ms, final) =>
                applyAll(
                  (s) => (s.transition ? { ...s.transition, durationMs: ms } : undefined),
                  "длительность перехода",
                  `transitionDuration:${targetKey}`,
                  final,
                )
              }
            />
            {t.effect.type === "magicMove" ? (
              <MagicMoveOptions
                effect={t.effect}
                effects={sameEffects as MagicMove[]}
                onChange={(effect) => patchEffect(() => effect)}
                onPatch={(patch) => patchEffect((e) => (e.type === "magicMove" ? patch(e) : e))}
              />
            ) : null}
            {t.effect.type === "revolve" ? (
              <div className="insp-line">
                <Select
                  label="Направление перехода"
                  width="100%"
                  value={sameOrMixed(sameEffects.map((e) => (e as Extract<TransitionEffect, { type: "revolve" }>).direction))}
                  mixedLabel="Несколько направлений"
                  options={REVOLVE_CORNERS}
                  onChange={(d) => patchEffect((e) => (e.type === "revolve" ? { ...e, direction: d } : e))}
                />
              </div>
            ) : t.effect.type === "swoosh" ? (
              <div className="insp-line">
                <PictureSelect
                  label="Направление перехода"
                  width="100%"
                  from="first"
                  value={sameOrMixed(sameEffects.map((e) => (e as Extract<TransitionEffect, { type: "swoosh" }>).direction))}
                  mixedLabel="Несколько направлений"
                  options={SWOOSH_DIRECTIONS.map((d) => ({
                    value: d.value,
                    label: d.label,
                    picture: (
                      <span className="picture-select__text">
                        <span className="popup__icon">{d.icon}</span>
                        {d.label}
                      </span>
                    ),
                  }))}
                  onChange={(d) => patchEffect((e) => (e.type === "swoosh" ? { ...e, direction: d } : e))}
                />
              </div>
            ) : "direction" in t.effect ? (
              <div className="insp-line">
                <Select
                  label="Направление перехода"
                  width="100%"
                  value={directionValue}
                  mixedLabel="Несколько направлений"
                  options={t.effect.type === "wipe" || t.effect.type === "grid" ? WIPE_DIRECTIONS : t.effect.type === "clothesline" || t.effect.type === "twist" || t.effect.type === "revolvingDoor" ? CLOTHESLINE_DIRECTIONS : t.effect.type === "reflection" ? REFLECTION_DIRECTIONS : t.effect.type === "blinds" || t.effect.type === "pageFlip" || t.effect.type === "flop" || t.effect.type === "mosaic" || t.effect.type === "colorPlanes" ? KEYNOTE_ORDER_DIRECTIONS : DIRECTIONS}
                  onChange={(d) =>
                    patchEffect((e) =>
                      "direction" in e && e.type !== "revolve" && e.type !== "swoosh"
                        ? ({ ...e, direction: d } as TransitionEffect)
                        : e,
                    )
                  }
                />
              </div>
            ) : null}
            <TransitionOptions
              effect={t.effect}
              effects={sameEffects}
              onChange={(effect) => patchEffect(() => effect)}
              onPatch={(patch) => patchEffect(patch)}
            />
          </Section>
        ) : null}
        {t?.effect.type === "fadeThroughColor" ? (
          <Section>
            <Row label="Цвет">
              <ColorWell
                label="Цвет перехода"
                value={sameOrMixed(sameEffects.map((e) => (e as Extract<TransitionEffect, { type: "fadeThroughColor" }>).color))}
                onChange={(color) => patchEffect((e) => (e.type === "fadeThroughColor" ? { ...e, color } : e))}
              />
            </Row>
          </Section>
        ) : null}
        <Section className="trans-start-section">
          <div className="trans-start">
            <div className="trans-start__col trans-start__col--grow">
              <span className="trans-start__label">Начать переход</span>
              <Select
                label="Начало перехода"
                width={151.5}
                value={triggerType}
                mixedLabel="Несколько значений"
                options={[
                  { value: "onClick", label: "По нажатию" },
                  { value: "automatic", label: "Авто" },
                ]}
                onChange={(v) =>
                  hasAnyTransition &&
                  setTrigger(
                    v === "onClick"
                      ? { type: "onClick" }
                      : { type: "automatic", delayMs: 500 },
                  )
                }
              />
            </div>
            <div className="trans-start__col">
              <span className="trans-start__label">Задержка</span>
              <NumberField
                label="Задержка перехода"
                decimals={2}
                value={triggerType === "mixed" || mixedDelay ? "mixed" : allAuto ? leadDelaySec : 0.5}
                mixedHint={triggerType === "mixed" ? 0.5 : mixedDelay ? leadDelaySec : undefined}
                min={0}
                max={60}
                step={0.1}
                suffix="с"
                width={72.5}
                disabled={!allAuto}
                onCommit={(sec) =>
                  hasAnyTransition &&
                  setTrigger({ type: "automatic", delayMs: Math.round(sec * 1000) })
                }
              />
            </div>
          </div>
        </Section>
        {t?.effect.type === "twist" ? (
          <TwistTilt
            effect={t.effect}
            mixed={sameEffects.some((e) => (e as Extract<TransitionEffect, { type: "twist" }>).tilt !== (t.effect as Extract<TransitionEffect, { type: "twist" }>).tilt)}
            onChange={(next, final) =>
              patchEffect(
                (e) => (e.type === "twist" && next.type === "twist" ? { ...e, tilt: next.tilt } : e),
                "наклон перехода",
                `transitionTilt:${targetKey}`,
                final,
              )
            }
          />
        ) : null}
      </Body>
      <BuildOrderWindow />
      <EffectPickerHost />
    </>
  );
}

/** «Диафрагма» у Keynote 14: «Наружу» — круг раскрывается из середины, «Внутрь» — сжимается к ней.
 *  Порядок и значки — как в списке Keynote (замер K96): стрелка к черте слева и справа. */
const IRIS_MOTIONS = [
  { value: "in", label: "Внутрь", icon: "⇤" },
  { value: "out", label: "Наружу", icon: "→]" },
] as const;

/** Направления «Масштаба» у Keynote 14, порядок и значки — как в его списке (замер K96). */
const ZOOM_MOTIONS: { value: ZoomMotion; label: string; icon: string }[] = [
  { value: "up", label: "Вверх", icon: "↑" },
  { value: "down", label: "Вниз", icon: "↓" },
  { value: "in", label: "Внутрь", icon: "⇤" },
  { value: "out", label: "Наружу", icon: "→]" },
];

/** Свои настройки перехода под направлением, как у Keynote 14: «Отскок» у «Куба», «Зеркально» и «Двери-вертушки», «Внутрь/Наружу» у «Диафрагмы»,
 *  направление и «Отскок» у «Масштаба». */
/** Подпись раздела длительности: у переходов со списком направлений Keynote 14 пишет «Длительность и направление». */
export function transitionDurationTitle(effect: TransitionEffect): string {
  return "direction" in effect || effect.type === "iris" || effect.type === "zoom" || effect.type === "confetti" ? "Длительность и направление" : "Длительность";
}

export function TransitionOptions({
  effect,
  effects,
  onChange,
  onPatch,
}: {
  effect: TransitionEffect;
  effects?: TransitionEffect[];
  onChange: (e: TransitionEffect) => void;
  onPatch?: (patch: (e: TransitionEffect) => TransitionEffect) => void;
}) {
  const list = effects?.length ? effects : [effect];
  const apply = (patch: (e: TransitionEffect) => TransitionEffect) =>
    onPatch ? onPatch(patch) : onChange(patch(effect));
  if (effect.type === "cube" || effect.type === "flip" || effect.type === "revolvingDoor") {
    const bounce = sameOrMixed(
      list.map((e) => (e.type === "cube" || e.type === "flip" || e.type === "revolvingDoor" ? e.bounce : false)),
    );
    return (
      <div className="insp-line build-bounce">
        <Checkbox
          checked={bounce}
          onChange={(next) =>
            apply((e) =>
              e.type === "cube" || e.type === "flip" || e.type === "revolvingDoor" ? { ...e, bounce: next } : e,
            )
          }
        >
          Отскок
        </Checkbox>
      </div>
    );
  }
  if (effect.type === "zoom") {
    const motion = sameOrMixed(list.map((e) => (e.type === "zoom" ? e.motion : effect.motion)));
    const bounce = sameOrMixed(list.map((e) => (e.type === "zoom" ? e.bounce : false)));
    return (
      <>
        <div className="insp-line">
          <Select
            label="Направление перехода"
            width="100%"
            value={motion}
            mixedLabel="Несколько направлений"
            options={ZOOM_MOTIONS}
            onChange={(next) => apply((e) => (e.type === "zoom" ? { ...e, motion: next } : e))}
          />
        </div>
        <div className="insp-line build-bounce">
          <Checkbox
            checked={bounce}
            onChange={(next) => apply((e) => (e.type === "zoom" ? { ...e, bounce: next } : e))}
          >
            Отскок
          </Checkbox>
        </div>
      </>
    );
  }
  if (effect.type === "confetti") {
    const gravity = sameOrMixed(
      list.map((e) => (e.type === "confetti" ? (e.gravity ? "gravity" : "float") : "float")),
    );
    return (
      <div className="insp-line">
        <Select
          label="Направление перехода"
          width="100%"
          value={gravity}
          mixedLabel="Несколько направлений"
          options={[...CONFETTI_MOTIONS]}
          onChange={(v) => apply((e) => (e.type === "confetti" ? { ...e, gravity: v === "gravity" } : e))}
        />
      </div>
    );
  }
  if (effect.type === "iris") {
    const dir = sameOrMixed(list.map((e) => (e.type === "iris" ? (e.inward ? "in" : "out") : "out")));
    return (
      <div className="insp-line">
        <Select
          label="Направление перехода"
          width="100%"
          value={dir}
          mixedLabel="Несколько направлений"
          options={[...IRIS_MOTIONS]}
          onChange={(v) => apply((e) => (e.type === "iris" ? { ...e, inward: v === "in" } : e))}
        />
      </div>
    );
  }
  return null;
}

/** «Процесс» сборки диаграммы — названия Keynote (замер s58). */
const CHART_DELIVERY_LABELS: Partial<Record<Build["delivery"], string>> = {
  allAtOnce: "Все сразу",
  backgroundFirst: "Сначала фон",
  bySeries: "По сериям",
  byCategory: "По наборам",
  bySeriesElement: "По элементу в серии",
  byCategoryElement: "По элементу в наборе",
  bySegment: "По сегментам",
};

const PHASE_TABS = [
  ["in", "Сборка"],
  ["action", "Действие"],
  ["out", "Разборка"],
] as const;

/** Направление сборки, как в Keynote: откуда выезжает объект. */
/** Направление «Клавиатуры» у Keynote: «Вперед» и «Назад» (кадры s66). */
const KEYBOARD_ORDERS: { value: TextOrder; label: string }[] = [
  { value: "forward", label: "Вперед" },
  { value: "backward", label: "Назад" },
];

const BUILD_DIRECTIONS: { value: Direction; label: string; icon: string }[] = [
  { value: "right", label: "Слева направо", icon: "→" },
  { value: "left", label: "Справа налево", icon: "←" },
  { value: "down", label: "Сверху вниз", icon: "↓" },
  { value: "up", label: "Снизу вверх", icon: "↑" },
];

type KeyboardEffect = Extract<BuildEffect, { type: "keyboard" }>;
type LineDrawEffect = Extract<BuildEffect, { type: "lineDraw" }>;

/** Направления «Прорисовки линии» для разомкнутых линий и путей пера (Keynote 14.5). */
const LINE_DRAW_LINE_DIRECTIONS: { value: LineDrawDirection; label: string; icon: string }[] = [
  { value: "startToEnd", label: "От начала к концу", icon: "•⟶" },
  { value: "endToStart", label: "От конца к началу", icon: "⟵•" },
  { value: "fromCenter", label: "От середины к концам", icon: "←•→" },
];

/** Направления «Прорисовки линии» для замкнутых фигур (Keynote 14.5). */
const LINE_DRAW_SHAPE_DIRECTIONS: { value: LineDrawDirection; label: string; icon: string }[] = [
  { value: "clockwise", label: "По часовой стрелке", icon: "↻" },
  { value: "counterClockwise", label: "Против часовой стрелки", icon: "↺" },
];

/** Ускорение «Прорисовки линии» (как в Keynote 14.5). */
const LINE_DRAW_ACCELERATIONS: { value: Acceleration; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "easeIn", label: "Внутрь" },
  { value: "easeOut", label: "Наружу" },
  { value: "easeInOut", label: "Внутрь и наружу" },
];

/** Привести направление «Прорисовки линии» к списку текущего объекта (линия vs замкнутая фигура). */
function normalizeLineDrawDirection(dir: LineDrawDirection, openLine: boolean): LineDrawDirection {
  if (openLine) {
    if (dir === "clockwise") return "startToEnd";
    if (dir === "counterClockwise") return "endToStart";
    return dir;
  }
  if (dir === "endToStart") return "counterClockwise";
  if (dir === "startToEnd" || dir === "fromCenter") return "clockwise";
  return dir;
}

/** «Прорисовка линии»: направление и (для линий/путей пера) флажок «Включить концы». */
export function LineDrawOptions({
  effect,
  openLine,
  word,
  onChange,
}: {
  effect: LineDrawEffect;
  openLine: boolean;
  word: string;
  onChange: (e: LineDrawEffect) => void;
}) {
  const dirValue = normalizeLineDrawDirection(effect.direction, openLine);
  return (
    <>
      <div className="insp-line">
        <Select<LineDrawDirection>
          label={`Направление ${word}`}
          width="100%"
          value={dirValue}
          options={openLine ? LINE_DRAW_LINE_DIRECTIONS : LINE_DRAW_SHAPE_DIRECTIONS}
          onChange={(direction) => onChange({ ...effect, direction })}
        />
      </div>
      {openLine ? (
        <div className="insp-line">
          <Checkbox
            checked={effect.includeEndpoints}
            onChange={(includeEndpoints) => onChange({ ...effect, includeEndpoints })}
          >
            Включить концы
          </Checkbox>
        </div>
      ) : null}
    </>
  );
}

/** Лицо списка направления «Клавиатуры»: двойная стрелка по ходу набора перед подписью, как у Keynote. */
function KeyboardOrderFace({ order }: { order: TextOrder }) {
  return (
    <span className="keyboard-order">
      <svg className="keyboard-order__arrows" viewBox="0 0 12 10" width="12" height="10" aria-hidden>
        <path d={order === "backward" ? "M5.5 1 1.5 5l4 4M10.5 1l-4 4 4 4" : "M1.5 1l4 4-4 4M6.5 1l4 4-4 4"} fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
      {KEYBOARD_ORDERS.find((o) => o.value === order)?.label}
    </span>
  );
}

/** «Клавиатура»: направление («Вперед», «Назад») и флажок «Курсор», как у Keynote. */
export function KeyboardOptions({ effect, word, onChange }: { effect: KeyboardEffect; word: string; onChange: (e: KeyboardEffect) => void }) {
  return (
    <>
      <div className="insp-line">
        <Select<TextOrder>
          label={`Направление ${word}`}
          width="100%"
          value={effect.order}
          options={KEYBOARD_ORDERS}
          face={<KeyboardOrderFace order={effect.order} />}
          onChange={(order) => onChange({ ...effect, order })}
        />
      </div>
      <div className="insp-line">
        <Checkbox checked={effect.cursor} onChange={(cursor) => onChange({ ...effect, cursor })}>
          Курсор
        </Checkbox>
      </div>
    </>
  );
}

export function BuildPanel() {
  const { slide, objects } = useSelection();
  const { phase, setPhase } = useAnimatePhase();
  if (!slide) return null;
  const first = objects[0];
  const own = slide.builds.find((b) => b.object === first.id && b.phase === phase);
  const direction: Direction =
    own && "direction" in own.effect && own.effect.type !== "lineDraw" ? own.effect.direction : "right";
  const openLine = isOpenLineObject(first);
  const ids = new Set(objects.map((o) => o.id));
  const mine = (b: Build) => ids.has(b.object) && b.phase === phase;
  const setBuild = (
    patch: ((b: Build) => Build) | null,
    effect?: BuildEffect,
    coalesce?: { key: string; final: boolean },
  ) => {
    let builds = slide.builds.filter((b) => !(mine(b) && patch === null));
    if (patch) {
      builds = builds.map((b) => (mine(b) ? patch(b) : b));
      for (const o of objects) {
        if (!builds.some((b) => b.object === o.id && b.phase === phase) && effect)
          builds.push(
            patch({
              id: newBuildId(),
              object: o.id,
              phase,
              effect,
              trigger: { type: "onClick" },
              durationMs: defaultBuildMs(effect.type as BuildKind),
              delivery: "allAtOnce",
            }),
          );
      }
    }
    void execute({ type: "setBuilds", slide: slide.id, builds }, coalesce?.key).then(() =>
      coalesce?.final ? seal() : undefined,
    );
  };
  // У Keynote «Анимация текста» и «Процесс» по абзацам есть у надписи и у любой фигуры (K94).
  const hasParagraphs = hasTextBuildOptions(first);
  // «Клавиатура», «Мерцание», «Сверкание», «Прилет», «Жалюзи» и др.: у Keynote нет выбора «Анимация текста».
  const byLetters = own !== undefined && NO_TEXT_CHOICE.includes(own.effect.type);
  const isTable = first.content.type === "table";
  const chartKind = first.content.type === "chart" ? first.content.kind : undefined;
  const byPoint = (hasParagraphs || isTable || chartKind !== undefined) && own !== undefined && own.delivery !== "allAtOnce";
  // Число шагов «по пункту» (строк, столбцов, ячеек) без диапазона: верхняя граница полей «с N по M».
  const stepsOf = (b: Build) => (chartKind ? chartSteps(b, first).length : isTable ? tableSteps(b, first).length : paragraphSteps(b, first).length);
  const pointCount = byPoint ? Math.max(1, stepsOf({ ...own!, range: undefined })) : 1;
  // Весь текст — без диапазона, как у Keynote по умолчанию.
  const pointRange = (from: number, to: number) => (from <= 1 && to >= pointCount ? undefined : { first: from, last: to });
  const word = phase === "in" ? "сборки" : "разборки";
  const ownIndex = own ? slide.builds.indexOf(own) : -1;
  return (
    <>
      <Tabs tabs={PHASE_TABS} value={phase} onChange={setPhase} />
      {phase === "action" ? (
        <Body footer={<BuildOrderButton />}>
          {objects.length === 1 ? <ActionBody slide={slide} object={first} /> : <p className="insp-empty">Действие задаётся для одного объекта</p>}
        </Body>
      ) : (
      <Body footer={<BuildOrderButton />}>
        <EffectBlock
          place="build"
          empty={phase === "in" ? "Нет эффектов сборки" : "Нет эффектов разборки"}
          current={(own?.effect.type ?? null) as BuildKind | null}
          options={buildsForObjects(objects, phase)}
          onPick={(k) => {
            const effect = newBuildEffect(k, direction, openLine);
            setBuild((b) => ({ ...b, effect, durationMs: defaultBuildMs(k) }), effect);
          }}
          onRemove={() => setBuild(null)}
          recent={phase === "in" ? "buildIn" : "buildOut"}
          onPreview={() => {
            if (own && isMediaPlaybackKind(own.effect.type as BuildKind)) {
              toggleMediaPlay(first.id);
              return;
            }
            previewBuilds(slide.id, slide.builds.filter(mine).map((b) => b.id));
          }}
        />
        {own ? (
          <>
            {hasDuration(own.effect.type as BuildKind) ? (
            <Section title={"direction" in own.effect || own.effect.type === "keyboard" || own.effect.type === "spinAndScale" ? "Длительность и направление" : "Длительность"}>
              <DurationLine
                label={`Длительность ${word}`}
                ms={own.durationMs}
                onChange={(ms, final) =>
                  setBuild((b) => ({ ...b, durationMs: ms }), undefined, { key: `buildDuration:${own.id}`, final })
                }
              />
              {own.effect.type === "keyboard" ? (
                <KeyboardOptions effect={own.effect} word={word} onChange={(effect) => setBuild((b) => ({ ...b, effect }))} />
              ) : null}
              {own.effect.type === "lineDraw" ? (
                <LineDrawOptions
                  effect={own.effect}
                  openLine={openLine}
                  word={word}
                  onChange={(effect) => setBuild((b) => ({ ...b, effect }))}
                />
              ) : null}
              {"direction" in own.effect && own.effect.type !== "lineDraw" ? (
                <div className="insp-line">
                  <Select
                    label={`Направление ${word}`}
                    width="100%"
                    value={direction}
                    options={own.effect.type === "wipe" ? WIPE_DIRECTIONS : BUILD_DIRECTIONS}
                    onChange={(d) =>
                      setBuild((b) => ({ ...b, effect: { ...makeBuildEffect(own.effect.type as BuildKind, d), ...("bounce" in b.effect ? { bounce: b.effect.bounce } : {}) } as BuildEffect }))
                    }
                  />
                </div>
              ) : null}
              {own.effect.type === "spinAndScale" ? (
                <div className="insp-line">
                  <Select
                    label={`Направление вращения ${word}`}
                    width="100%"
                    value={own.effect.clockwise ? "cw" : "ccw"}
                    options={[
                      { value: "cw", label: "↻ По часовой стрелке" },
                      { value: "ccw", label: "↺ Против часовой стрелки" },
                    ]}
                    onChange={(v) => setBuild((b) => ({ ...b, effect: { type: "spinAndScale", clockwise: v === "cw" } }))}
                  />
                </div>
              ) : null}
              {/* «Отскок» у «Смещения внутрь» Keynote 14 показывает на вкладке «Сборка» (замер K93); у разборки его нет в показе. */}
              {own.effect.type === "mirror" || own.effect.type === "cube" || (own.effect.type === "moveIn" && phase === "in") ? (
                <div className="insp-line build-bounce">
                  <Checkbox
                    checked={own.effect.bounce}
                    onChange={(bounce) => setBuild((b) => (b.effect.type === "mirror" || b.effect.type === "cube" || b.effect.type === "moveIn" ? { ...b, effect: { ...b.effect, bounce } } : b))}
                  >
                    Отскок
                  </Checkbox>
                </div>
              ) : null}
            </Section>
            ) : null}
            {own.effect.type === "lineDraw" ? (
              <Section title="Ускорение">
                <div className="insp-line">
                  <Select<Acceleration>
                    label={`Ускорение ${word}`}
                    width="100%"
                    value={own.effect.acceleration}
                    options={LINE_DRAW_ACCELERATIONS}
                    onChange={(acceleration) =>
                      setBuild((b) => (b.effect.type === "lineDraw" ? { ...b, effect: { ...b.effect, acceleration } } : b))
                    }
                  />
                </div>
              </Section>
            ) : null}
            {/* У Keynote «Анимация текста» — свой раздел над «Порядком» (панель «Зеркально», K80). */}
            {hasParagraphs && !byLetters ? (
              <Section title="Анимация текста">
                <div className="insp-line">
                  <Select
                    label={`Анимация текста ${word}`}
                    width="100%"
                    value={own.textAnimation?.unit ?? "object"}
                    options={[...TEXT_ANIMATION_UNITS]}
                    onChange={(v) => setBuild((b) => ({ ...b, textAnimation: v === "object" ? undefined : { ...b.textAnimation, unit: v } }))}
                  />
                </div>
                {own.textAnimation ? (
                  <div className="insp-line build-range">
                    <span>Задержка</span>
                    <NumberField
                      label={`Задержка между ${own.textAnimation.unit === "word" ? "словами" : "буквами"} (0 — равномерно за длительность)`}
                      value={(own.textAnimation.delayMs ?? 0) / 1000}
                      min={0}
                      max={2}
                      step={0.01}
                      decimals={2}
                      suffix="с"
                      width={76}
                      onCommit={(sec) =>
                        setBuild((b) => (b.textAnimation ? { ...b, textAnimation: { unit: b.textAnimation.unit, delayMs: sec > 0 ? Math.round(sec * 1000) : undefined } } : b))
                      }
                    />
                  </div>
                ) : null}
              </Section>
            ) : null}
            {objects.length === 1 ? (
              <Section>
                {/* У Keynote «Порядок» сборки — однострочный раздел: подпись жирная, как заголовок. */}
                <div className="build-order-row">
                <Row label="Порядок">
                  <Select<string>
                    label={`Порядок ${word}`}
                    width={73}
                    // Подача по пунктам занимает несколько шагов — у Keynote поле тогда пустое и неактивно.
                    disabled={byPoint}
                    value={byPoint ? "" : String(ownIndex + 1)}
                    options={slide.builds.map((_, i) => ({ value: String(i + 1), label: String(i + 1) }))}
                    onChange={(v) =>
                      void execute({
                        type: "setBuilds",
                        slide: slide.id,
                        builds: moveBuild(slide.builds, ownIndex, Number(v) - 1),
                      })
                    }
                  />
                </Row>
                </div>
              </Section>
            ) : null}
            {hasParagraphs || isTable || chartKind || own.effect.type === "lineDraw" ? (
              <Section title="Процесс">
                <div className="insp-line">
                  <Select
                    label={`Процесс ${word}`}
                    width="100%"
                    value={own.delivery}
                    options={
                      chartKind
                        ? chartDeliveries(chartKind).map((value) => ({ value, label: CHART_DELIVERY_LABELS[value] ?? value }))
                        : isTable
                        ? [
                            { value: "allAtOnce", label: "Все сразу" },
                            { value: "byRow", label: "По строкам" },
                            { value: "byColumn", label: "По столбцам" },
                            { value: "byCell", label: "По ячейкам" },
                          ]
                        : hasParagraphs
                        ? textDeliveryOptions(first.content.type === "text" ? first.content.text : first.content.type === "shape" ? (first.content.text ?? undefined) : undefined)
                        : [{ value: "allAtOnce", label: "Все сразу" }]
                    }
                    onChange={(v) => setBuild((b) => ({ ...b, delivery: v, range: v === "allAtOnce" ? undefined : b.range }))}
                  />
                </div>
                {byPoint && chartKind ? (
                  <>
                    {/* У диаграммы Keynote: подпись отдельной строкой и два списка шагов «Первый … Последний» (s60). */}
                    <div className="insp-line build-range-label">Анимировать:</div>
                    <div className="insp-line build-range build-range--chart">
                      <Select<string>
                        label={`Первый шаг ${word}`}
                        width={98}
                        value={String(own.range?.first ?? 1)}
                        options={chartRangeChoices(pointCount, "first")}
                        onChange={(v) => setBuild((b) => ({ ...b, range: pointRange(Number(v), Math.max(Number(v), b.range?.last ?? pointCount)) }))}
                      />
                      <span>по</span>
                      <Select<string>
                        label={`Последний шаг ${word}`}
                        width={98}
                        value={String(own.range?.last ?? pointCount)}
                        options={chartRangeChoices(pointCount, "last")}
                        onChange={(v) => setBuild((b) => ({ ...b, range: pointRange(Math.min(Number(v), b.range?.first ?? 1), Number(v)) }))}
                      />
                    </div>
                  </>
                ) : byPoint ? (
                  <div className="insp-line build-range">
                    <span>с</span>
                    <NumberField
                      label={`Первый пункт ${word}`}
                      value={own.range?.first ?? 1}
                      min={1}
                      max={pointCount}
                      step={1}
                      width={56}
                      onCommit={(n) => setBuild((b) => ({ ...b, range: pointRange(Math.round(n), Math.max(Math.round(n), b.range?.last ?? pointCount)) }))}
                    />
                    <span>по</span>
                    <NumberField
                      label={`Последний пункт ${word}`}
                      value={own.range?.last ?? pointCount}
                      min={1}
                      max={pointCount}
                      step={1}
                      width={56}
                      onCommit={(n) => setBuild((b) => ({ ...b, range: pointRange(Math.min(Math.round(n), b.range?.first ?? 1), Math.round(n)) }))}
                    />
                  </div>
                ) : null}
              </Section>
            ) : null}
          </>
        ) : null}
      </Body>
      )}
      <BuildOrderWindow />
      <EffectPickerHost />
    </>
  );
}

type MagicMove = Extract<TransitionEffect, { type: "magicMove" }>;

/** «Волшебный сдвиг»: что сопоставлять (объекты, слова, символы) и гаснут ли остальные. */
export function MagicMoveOptions({
  effect,
  effects,
  onChange,
  onPatch,
}: {
  effect: MagicMove;
  effects?: MagicMove[];
  onChange: (effect: MagicMove) => void;
  onPatch?: (patch: (effect: MagicMove) => MagicMove) => void;
}) {
  const list = effects?.length ? effects : [effect];
  const apply = (patch: (e: MagicMove) => MagicMove) =>
    onPatch ? onPatch(patch) : onChange(patch(effect));
  const matching = sameOrMixed(list.map((e) => e.matching ?? "object"));
  const fadeUnmatched = sameOrMixed(list.map((e) => e.fadeUnmatched));
  return (
    <>
      <div className="insp-line">
        <Select<TextUnit>
          label="Сопоставление"
          width="100%"
          value={matching}
          mixedLabel="Несколько значений"
          options={[
            { value: "object", label: "Объекты" },
            { value: "word", label: "Слова" },
            { value: "character", label: "Символы" },
          ]}
          onChange={(next) => apply((e) => ({ ...e, matching: next }))}
        />
      </div>
      <Checkbox checked={fadeUnmatched} onChange={(next) => apply((e) => ({ ...e, fadeUnmatched: next }))}>
        Несопоставленные объекты гаснут
      </Checkbox>
    </>
  );
}
