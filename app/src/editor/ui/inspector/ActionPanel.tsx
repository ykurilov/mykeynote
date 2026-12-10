// Вкладка «Действие»: эффект действия объекта, его параметры и цепочка действий.
import { useEffect, useState, type MouseEvent } from "react";
import type { Acceleration } from "../../../bindings/Acceleration";
import type { Build } from "../../../bindings/Build";
import type { BuildEffect } from "../../../bindings/BuildEffect";
import type { GalleryDirection } from "../../../bindings/GalleryDirection";
import type { GalleryTransition } from "../../../bindings/GalleryTransition";
import type { Slide, SlideObject } from "../../../core/types";
import { galleryPreviewId } from "../../../show/schedule";
import { useActionEditing } from "../../actionEditing";
import { execute, previewBuilds, seal } from "../../actions";
import { DURATION_SLIDER_STEPS, MAX_BUILD_MS, durationFromSlider, durationToSlider } from "../../logic/buildControls";
import {
  ACTION_GROUPS,
  actionChoiceOf,
  actionLabel,
  addAction,
  ghostOffset,
  makeActionEffect,
  rotationDegrees,
  rotationParts,
  type ActionChoice,
} from "../../logic/buildActions";
import { moveBuild } from "../../logic/buildOrder";
import {
  galleryActionBuildsOf,
  galleryRowOfShownFrame,
  galleryOf,
  galleryTransitionOf,
  makeGalleryTransition,
  reorderGalleryBuild,
  setGalleryTransition,
  syncGalleryBuilds,
  type GalleryTransitionKind,
} from "../../logic/gallery";
import type { MenuEntry } from "../Popover";
import { Captioned, Checkbox, NumberField, Row, Section, Select, Slider } from "../controls";
import { BUILD_ICONS, BuildEffectIcon } from "./effectIcons";
import { pickEffect } from "./EffectPicker";

const ACCELERATIONS: { value: Acceleration; label: string }[] = [
  { value: "none", label: "Нет" },
  { value: "easeIn", label: "Внутрь" },
  { value: "easeOut", label: "Наружу" },
  { value: "easeInOut", label: "Внутрь и наружу" },
];

function actionMenu(e: MouseEvent<HTMLElement>, current: ActionChoice | null, onPick: (c: ActionChoice) => void, onRemove?: () => void) {
  const items: MenuEntry[] = onRemove ? [{ label: "Нет", onSelect: onRemove }, "separator"] : [];
  ACTION_GROUPS.forEach((g, i) => {
    if (i > 0) items.push("separator");
    items.push({ label: g.title, disabled: true, onSelect: () => undefined });
    for (const a of g.items) items.push({ label: a.label, checked: current ? a.value === current : undefined, onSelect: () => onPick(a.value) });
  });
  pickEffect(e, items);
}

const GALLERY_EFFECTS: { value: Exclude<GalleryTransitionKind, "none">; label: string }[] = [
  { value: "fadeAndMove", label: "Выцветание и перемещение" },
  { value: "dissolve", label: "Наплыв" },
  { value: "appear", label: "Появление" },
  { value: "moveIn", label: "Смещение внутрь" },
];

const GALLERY_DIRECTIONS: { value: GalleryDirection; label: string; icon: string }[] = [
  { value: "right", label: "Слева направо", icon: "→" },
  { value: "left", label: "Справа налево", icon: "←" },
];

function galleryActionMenu(
  e: MouseEvent<HTMLElement>,
  current: GalleryTransitionKind,
  onPick: (kind: GalleryTransitionKind) => void,
) {
  const items: MenuEntry[] = [
    { label: "Нет", checked: current === "none" ? true : undefined, onSelect: () => onPick("none") },
    "separator",
    { label: "Галерея изображений", disabled: true, onSelect: () => undefined },
    ...GALLERY_EFFECTS.map((ef) => ({
      label: ef.label,
      checked: current === ef.value ? true : undefined,
      onSelect: () => onPick(ef.value),
    })),
  ];
  pickEffect(e, items);
}

function galleryEffectLabel(kind: Exclude<GalleryTransitionKind, "none">): string {
  return GALLERY_EFFECTS.find((ef) => ef.value === kind)?.label ?? kind;
}

function GalleryActionBody({ slide, object }: { slide: Slide; object: SlideObject }) {
  const gallery = galleryOf(object)!;
  const tr = galleryTransitionOf(gallery);
  const ownBuilds = galleryActionBuildsOf(slide.builds, object.id);
  // Строка смены видимого кадра: её номер показывает «Порядок», её же проигрывает «Просмотреть» (Keynote 14.5).
  const shownRow = galleryRowOfShownFrame(slide.builds, object);
  const save = (next: GalleryTransition, coalesce?: { key: string; final: boolean }) => {
    const nextObj = setGalleryTransition(object, next);
    const nextBuilds = syncGalleryBuilds(slide.builds, nextObj, next);
    const cmd = nextBuilds
      ? {
          type: "batch" as const,
          label: "изменение эффекта галереи",
          commands: [
            { type: "updateObjects" as const, slide: slide.id, objects: [nextObj] },
            { type: "setBuilds" as const, slide: slide.id, builds: nextBuilds },
          ],
        }
      : { type: "updateObjects" as const, slide: slide.id, objects: [nextObj] };
    return void execute(cmd, coalesce?.key).then(() => (coalesce?.final ? seal() : undefined));
  };

  const pick = (kind: GalleryTransitionKind) => {
    if (kind === tr.type) return;
    const prevDir: GalleryDirection = "direction" in tr ? tr.direction : "left";
    save(makeGalleryTransition(kind, prevDir));
  };

  if (tr.type === "none") {
    return (
      <div className="effect-block">
        <div className="effect-block__none">Нет эффектов с анимацией</div>
        <button className="primary-btn" onClick={(ev) => galleryActionMenu(ev, "none", pick)}>
          Добавить эффект
        </button>
      </div>
    );
  }

  const durationKey = `galleryDuration:${object.id}`;
  const distanceKey = `galleryDistance:${object.id}`;
  const setDurationMs = (ms: number, final: boolean) => {
    if (tr.type === "appear") return;
    const clamped = Math.max(100, Math.min(MAX_BUILD_MS, Math.round(ms)));
    save({ ...tr, durationMs: clamped }, { key: durationKey, final });
  };

  return (
    <>
      <div className="effect-block effect-block--set effect-block--gallery">
        {Object.hasOwn(BUILD_ICONS, tr.type) ? (
          <BuildEffectIcon effect={tr.type} />
        ) : (
          <div className="effect-block__icon" data-effect={tr.type} aria-hidden />
        )}
        <div className="effect-block__column">
          <div className="effect-block__name">{galleryEffectLabel(tr.type)}</div>
          <div className="effect-block__buttons">
            <button className="push-btn effect-block__change" onClick={(ev) => galleryActionMenu(ev, tr.type, pick)}>
              Изменить
            </button>
            <button
              className="push-btn effect-block__change effect-block__preview"
              disabled={gallery.images.length < 2}
              onClick={() => previewBuilds(slide.id, [shownRow ? shownRow.id : galleryPreviewId(object.id)])}
            >
              Просмотреть
            </button>
          </div>
        </div>
      </div>

      {tr.type === "dissolve" ? (
        <Section title="Длительность">
          <div className="insp-line duration-line">
            <Slider
              label="Длительность смены"
              min={0}
              max={DURATION_SLIDER_STEPS}
              value={durationToSlider(tr.durationMs)}
              onChange={(v, final) => setDurationMs(durationFromSlider(v), final)}
            />
            <NumberField
              label="Длительность смены"
              value={tr.durationMs / 1000}
              min={0.1}
              max={MAX_BUILD_MS / 1000}
              step={0.1}
              suffix="с"
              width={64}
              onCommit={(s) => setDurationMs(s * 1000, true)}
            />
          </div>
        </Section>
      ) : null}

      {tr.type === "fadeAndMove" || tr.type === "moveIn" ? (
        <Section title="Длительность и направление">
          <div className="insp-line duration-line">
            <Slider
              label="Длительность смены"
              min={0}
              max={DURATION_SLIDER_STEPS}
              value={durationToSlider(tr.durationMs)}
              onChange={(v, final) => setDurationMs(durationFromSlider(v), final)}
            />
            <NumberField
              label="Длительность смены"
              value={tr.durationMs / 1000}
              min={0.1}
              max={MAX_BUILD_MS / 1000}
              step={0.1}
              suffix="с"
              width={64}
              onCommit={(s) => setDurationMs(s * 1000, true)}
            />
          </div>
          <div className="insp-line">
            <Select
              label="Направление смены"
              width="100%"
              value={tr.direction}
              options={GALLERY_DIRECTIONS}
              onChange={(direction) => save({ ...tr, direction })}
            />
          </div>
        </Section>
      ) : null}

      {tr.type === "fadeAndMove" ? (
        <Section title="Дистанция перемещения">
          <div className="insp-line insp-line--spread insp-line--center">
            <Slider
              label="Дистанция перемещения"
              min={0}
              max={100}
              value={Math.round(tr.travelDistance)}
              onChange={(v, final) => save({ ...tr, travelDistance: v }, { key: distanceKey, final })}
            />
            <NumberField
              label="Дистанция перемещения"
              value={Math.round(tr.travelDistance)}
              min={0}
              max={100}
              step={1}
              suffix="%"
              width={64}
              onCommit={(v) => save({ ...tr, travelDistance: Math.max(0, Math.min(100, v)) })}
            />
          </div>
        </Section>
      ) : null}

      {tr.type !== "appear" && !(ownBuilds.length > 0 && !shownRow) ? (() => {
        // У Keynote 14.5 «Порядок» показывает номер строки видимого кадра (её же выделяет окно «Порядок»);
        // на последнем кадре строки нет — и раздела «Порядок» тоже.
        const focused = shownRow ?? undefined;
        const ownIndex = focused ? slide.builds.indexOf(focused) : slide.builds.length;
        const total = ownBuilds.length > 0 ? slide.builds.length : slide.builds.length + Math.max(1, gallery.images.length - 1);
        return (
          <Section>
            {/* «Порядок» — однострочный раздел, как у Keynote 14.5 для «Наплыва», «Выцветания и перемещения» и «Смещения внутрь» (у «Появления» его нет). */}
            <div className="build-order-row">
              <Row label="Порядок">
                <Select<string>
                  label="Порядок действия"
                  width={73}
                  disabled={gallery.images.length < 2}
                  value={String(ownIndex + 1)}
                  options={Array.from({ length: total }, (_, i) => ({
                    value: String(i + 1),
                    label: String(i + 1),
                  }))}
                  onChange={(v) =>
                    void execute({
                      type: "setBuilds",
                      slide: slide.id,
                      builds: reorderGalleryBuild(slide.builds, object, Number(v) - 1, focused?.id),
                    })
                  }
                />
              </Row>
            </div>
          </Section>
        );
      })() : null}
    </>
  );
}

export function ActionBody({ slide, object }: { slide: Slide; object: SlideObject }) {
  const actions = slide.builds.filter((b) => b.object === object.id && b.phase === "action");
  const [pickedId, setPickedId] = useState<string | null>(null);
  const own = actions.find((b) => b.id === pickedId) ?? actions[actions.length - 1] ?? null;
  const setBuildId = useActionEditing((s) => s.setBuildId);
  const isGallery = object.content.type === "gallery";
  useEffect(() => {
    setBuildId(isGallery ? null : (own?.id ?? null));
  }, [isGallery, own?.id, setBuildId]);
  useEffect(() => () => setBuildId(null), [setBuildId]);

  if (isGallery) return <GalleryActionBody slide={slide} object={object} />;

  const save = (builds: Build[], coalesce?: { key: string; final: boolean }) =>
    void execute({ type: "setBuilds", slide: slide.id, builds }, coalesce?.key).then(() => (coalesce?.final ? seal() : undefined));
  const patch = (fn: (b: Build) => Build, coalesce?: { key: string; final: boolean }) =>
    own && save(slide.builds.map((b) => (b.id === own.id ? fn(b) : b)), coalesce);
  const setEffect = (effect: BuildEffect, coalesce?: { key: string; final: boolean }) => patch((b) => ({ ...b, effect }), coalesce);
  const append = (choice: ActionChoice) => {
    const { builds, added } = addAction(slide.builds, object.id, own?.id ?? null, makeActionEffect(choice));
    setPickedId(added.id);
    save(builds);
  };
  const remove = () => {
    if (!own) return;
    setPickedId(null);
    save(slide.builds.filter((b) => b.id !== own.id));
  };

  if (!own)
    return (
      <div className="effect-block">
        <div className="effect-block__none">Нет эффектов с анимацией</div>
        <button
          className="primary-btn"
          onClick={(e) =>
            object.content.type === "audio"
              ? pickEffect(e, [{ label: "Нет", checked: true, onSelect: () => undefined }])
              : actionMenu(e, null, append)
          }
        >
          Добавить эффект
        </button>
      </div>
    );

  const e = own.effect;
  const choice = actionChoiceOf(e);
  const ownIndex = slide.builds.indexOf(own);
  const durationKey = `actionDuration:${own.id}`;
  return (
    <>
      <div className="effect-block effect-block--set effect-block--action">
        <span className="effect-block__icon" data-effect={e.type} aria-hidden />
        <div className="effect-block__column">
          <div className="effect-block__name">{actionLabel(e)}</div>
          <div className="effect-block__buttons">
            <button className="push-btn effect-block__change" onClick={(ev) => actionMenu(ev, choice, (c) => setEffect(makeActionEffect(c)), remove)}>
              Изменить
            </button>
            <button className="push-btn effect-block__change effect-block__preview" onClick={() => previewBuilds(slide.id, [own.id])}>
              Просмотреть
            </button>
          </div>
        </div>
      </div>
      {actions.length > 1 ? (
        <Section>
          <Row label="Действие">
            <Select<string>
              label="Действие объекта"
              width={150}
              value={own.id}
              options={actions.map((a, i) => ({ value: a.id, label: `${i + 1}. ${actionLabel(a.effect)}` }))}
              onChange={setPickedId}
            />
          </Row>
        </Section>
      ) : null}
      <Section title="Длительность">
        <div className="insp-line insp-line--spread insp-line--center">
          <Slider
            label="Длительность действия"
            min={1}
            max={50}
            value={Math.round(own.durationMs / 100)}
            onChange={(v, final) => patch((b) => ({ ...b, durationMs: v * 100 }), { key: durationKey, final })}
          />
          <NumberField
            label="Длительность действия"
            value={own.durationMs / 1000}
            min={0.1}
            max={60}
            step={0.1}
            suffix="с"
            width={64}
            onCommit={(s) => patch((b) => ({ ...b, durationMs: Math.round(s * 1000) }))}
          />
        </div>
      </Section>
      <EffectParams build={own} builds={slide.builds} object={object} setEffect={setEffect} />
      {"acceleration" in e ? (
        <Section title="Ускорение" className="action-accel">
          <div className="insp-line">
            <Select
              label="Ускорение действия"
              value={e.acceleration}
              options={ACCELERATIONS}
              onChange={(acceleration) => setEffect({ ...e, acceleration })}
            />
          </div>
        </Section>
      ) : null}
      <Section>
        {/* «Порядок» — однострочный раздел, как на вкладке «Сборка». */}
        <div className="build-order-row">
          <Row label="Порядок">
            <Select<string>
              label="Порядок действия"
              width={73}
              value={String(ownIndex + 1)}
              options={slide.builds.map((_, i) => ({ value: String(i + 1), label: String(i + 1) }))}
              onChange={(v) => save(moveBuild(slide.builds, ownIndex, Number(v) - 1))}
            />
          </Row>
        </div>
      </Section>
      <div className="action-add-row">
        <button className="push-btn action-add" onClick={(ev) => actionMenu(ev, null, append)}>
          Добавить действие
        </button>
      </div>
    </>
  );
}

function EffectParams({
  build,
  builds,
  object,
  setEffect,
}: {
  build: Build;
  builds: Build[];
  object: SlideObject;
  setEffect: (e: BuildEffect, coalesce?: { key: string; final: boolean }) => void;
}) {
  const e = build.effect;
  switch (e.type) {
    case "move": {
      // Позиция — левый верхний угол призрака на слайде, как в Keynote.
      const off = ghostOffset(builds, build.id);
      const end = e.points[e.points.length - 1];
      const setEnd = (x: number, y: number) => setEffect({ ...e, points: [...e.points.slice(0, -1), { x, y }] });
      return (
        <Section title="Позиция">
          <div className="insp-grid insp-grid--two">
            <Captioned caption="X">
              <NumberField
                label="Позиция X конца пути"
                value={Math.round(object.frame.x + off.x + end.x)}
                suffix="pt"
                onCommit={(x) => setEnd(x - object.frame.x - off.x, end.y)}
              />
            </Captioned>
            <Captioned caption="Y">
              <NumberField
                label="Позиция Y конца пути"
                value={Math.round(object.frame.y + off.y + end.y)}
                suffix="pt"
                onCommit={(y) => setEnd(end.x, y - object.frame.y - off.y)}
              />
            </Captioned>
          </div>
          <div className="insp-line">
            <Checkbox checked={e.alignToPath} onChange={(alignToPath) => setEffect({ ...e, alignToPath })}>
              Выровнять по траектории
            </Checkbox>
          </div>
        </Section>
      );
    }
    case "rotate": {
      const parts = rotationParts(e.degrees);
      const set = (p: Partial<typeof parts>) => setEffect({ ...e, degrees: rotationDegrees({ ...parts, ...p }) });
      return (
        <Section title="Ракурс и поворот">
          <div className="insp-line">
            <Select
              label="Направление поворота"
              width="100%"
              value={parts.clockwise ? "cw" : "ccw"}
              options={[
                { value: "ccw", label: "↺ Против часовой стрелки" },
                { value: "cw", label: "↻ По часовой стрелке" },
              ]}
              onChange={(v) => set({ clockwise: v === "cw" })}
            />
          </div>
          <div className="insp-grid insp-grid--two">
            <Captioned caption="Угол">
              <NumberField label="Угол поворота" value={parts.angle} min={0} max={359} step={1} suffix="°" onCommit={(angle) => set({ angle })} />
            </Captioned>
            <Captioned caption="Повороты">
              <NumberField label="Полных оборотов" value={parts.turns} min={0} max={100} step={1} onCommit={(turns) => set({ turns: Math.round(turns) })} />
            </Captioned>
          </div>
        </Section>
      );
    }
    case "resize": {
      const k = e.percent / 100;
      return (
        <Section title="Масштаб">
          <div className="insp-line insp-line--spread insp-line--center">
            <Slider
              label="Масштаб"
              min={1}
              max={400}
              value={Math.round(e.percent)}
              onChange={(v, final) => setEffect({ ...e, percent: v }, { key: `actionScale:${build.id}`, final })}
            />
            <NumberField label="Масштаб" value={Math.round(e.percent)} min={1} max={1000} step={1} suffix="%" width={64} onCommit={(percent) => setEffect({ ...e, percent })} />
          </div>
          <p className="insp-note">
            Итоговый размер: {Math.round(object.frame.width * k)} × {Math.round(object.frame.height * k)} pt
          </p>
        </Section>
      );
    }
    case "opacity":
      return (
        <Section title="Непрозрачность">
          <div className="insp-line insp-line--spread insp-line--center">
            <Slider
              label="Непрозрачность"
              min={0}
              max={100}
              value={Math.round(e.opacity * 100)}
              onChange={(v, final) => setEffect({ ...e, opacity: v / 100 }, { key: `actionOpacity:${build.id}`, final })}
            />
            <NumberField
              label="Непрозрачность"
              value={Math.round(e.opacity * 100)}
              min={0}
              max={100}
              step={1}
              suffix="%"
              width={64}
              onCommit={(v) => setEffect({ ...e, opacity: v / 100 })}
            />
          </div>
        </Section>
      );
    default:
      return null;
  }
}
