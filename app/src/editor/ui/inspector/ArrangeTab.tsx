// Формат → Расстановка.
import { useState, type ReactNode } from "react";
import type { AlignEdge } from "../../../bindings/AlignEdge";
import type { SlideObject } from "../../../bindings/SlideObject";
import {
  alignSelection,
  distributeSelection,
  execute,
  framesCommand,
  groupSelection,
  layer,
  seal,
  slideSize,
  ungroupSelection,
  updateObjects,
} from "../../actions";
import { canDistribute, canKeepAspect, canGroup, canLayer, canTurn, canUngroup, frameWithSize, keynoteAngle, originalSizeFrame } from "../../logic/arrange";
import { elbowEndpoints, elbowFromEndpoints, lineEndpoints, lineFrameFromEndpoints, type Point } from "../../logic/geometry";
import { formatLength, lengthStep, parseLength } from "../../logic/rulerUnits";
import { useAppSettings } from "../../../prefs/appSettings";
import { connectionKindOf, lineOffsets, withConnectionKind, withLineOffset, type ConnectionKind } from "../../logic/objects";
import { Captioned, Checkbox, NumberField, Row, Section, Segmented, pulldownArrow } from "../controls";
import { InspIcon } from "../Icons";

import { menuBelow, useSelection } from "./common";
import { useMediaInfo } from "./ImageTab";
import { LabelsSection } from "./LabelsSection";
import { RotationKnob } from "./RotationKnob";

const ALIGN_ITEMS: [AlignEdge, string][] = [
  ["left", "По левому краю"],
  ["center", "По центру"],
  ["right", "По правому краю"],
  ["top", "По верхнему краю"],
  ["middle", "По середине"],
  ["bottom", "По нижнему краю"],
];

/** Где точка недоступной ручки поворота у таблицы: сверху, как у Keynote. */
const TABLE_KNOB_ANGLE = 92;

/** Значки «Зеркально», как у Keynote: два залитых треугольника-половинки и двойная стрелка. */
// Значки «Зеркально» по снимку Keynote: крупные залитые треугольники со скруглёнными углами и стрелка.
const flipIcon = (vertical: boolean) =>
  vertical ? (
    <svg width="18" height="17" viewBox="0 0 18 17" aria-hidden>
      <path d="M1.5 1.3 10.6 7.7H1.5zM1.5 9.3h9.1L1.5 15.7z" fill="currentColor" stroke="currentColor" strokeWidth="1" strokeLinejoin="round" />
      <path d="M15 1.8v13.4M13.2 3.6 15 1.8l1.8 1.8M13.2 13.4l1.8 1.8 1.8-1.8" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  ) : (
    <svg width="18" height="17" viewBox="0 0 18 17" aria-hidden>
      <path d="M8.2 5.6V15.6H1.4zM9.8 5.6 16.6 15.6H9.8z" fill="currentColor" stroke="currentColor" strokeWidth="1" strokeLinejoin="round" />
      <path d="M2.2 2h13.6M4 0.4 2.2 2 4 3.6M14 0.4 15.8 2 14 3.6" fill="none" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />
    </svg>
  );

export function ArrangeTab({ objects }: { objects: SlideObject[] }) {
  const { slide } = useSelection();
  const units = useAppSettings((s) => s.rulerUnits);
  /** Ввод в «Радиус угла» контура из скруглённого прямоугольника откатывается к 0 пт, как у Keynote (k25). */
  const [ignoredRadiusInputs, setIgnoredRadiusInputs] = useState(0);
  // «Исходный размер» — у одной картинки или фильма: размер файла знает ядро.
  const resizableMedia =
    objects.length === 1 && (objects[0].content.type === "image" || objects[0].content.type === "video")
      ? objects[0]
      : null;
  const info = useMediaInfo(
    resizableMedia?.content.type === "image" || resizableMedia?.content.type === "video"
      ? resizableMedia.content.media
      : undefined,
  );
  // У аудио Keynote показывает только слои, выравнивание, позицию и закрепление — без размера и поворота.
  const allAudio = objects.length > 0 && objects.every((o) => o.content.type === "audio");
  if (!slide) return null;
  // Как в Keynote: размер и позицию можно менять сразу у нескольких объектов.
  const setFrame = (patch: Partial<SlideObject["frame"]>) =>
    void execute(
      framesCommand(slide, objects.map((o) => ({ id: o.id, frame: { ...o.frame, ...patch } }))),
    );
  const setSize = (patch: { width?: number; height?: number }) =>
    void execute(
      framesCommand(slide, objects.map((o) => ({ id: o.id, frame: frameWithSize(o.frame, patch, o.lockAspect) }))),
    );
  const first = objects[0];
  // У одной линии Keynote вместо размера и позиции показывает её «Начало» и «Конец».
  const line = objects.length === 1 && first.content.type === "shape" && first.content.geometry.type === "line" ? first : null;
  const connected = line?.content.type === "shape" ? line.content.connection ?? null : null;
  /** Соединительная линия, даже свободная: у Keynote (k23) поле угла у неё пустое и серое, а блок «Соединение» есть;
   *  у свободной «Зеркально» доступно. */
  const connector = !!connected || (line?.content.type === "shape" && line.content.geometry?.type === "line" && !!line.content.geometry.connector);
  const rounded =
    objects.length === 1 && first.content.type === "shape" && first.content.geometry.type === "roundedRectangle" ? first.content.geometry : null;
  const common = (k: "x" | "y" | "width" | "height") =>
    objects.every((o) => o.frame[k] === first.frame[k]) ? first.frame[k] : "mixed";
  // Угол приходит в счёте Keynote (против часовой), на холсте поворот по часовой.
  const setRotation = (angle: number, final: boolean) => {
    const turn = objects.filter((o) => !o.locked);
    if (!turn.length) return;
    const rotation = keynoteAngle(angle);
    void execute(
      framesCommand(slide, turn.map((o) => ({ id: o.id, frame: { ...o.frame, rotation } }))),
      `rotate:${turn.map((o) => o.id).join(",")}`,
    ).then(() => (final ? seal() : undefined));
  };
  const shownAngle = first ? keynoteAngle(first.frame.rotation) : 0;
  const sameAngle = objects.every((o) => o.frame.rotation === first?.frame.rotation);
  const flip = (axis: "flipHorizontal" | "flipVertical") =>
    void updateObjects((o) => ({ ...o, [axis]: !o[axis] }), {
      label: axis === "flipHorizontal" ? "переворот горизонтально" : "переворот вертикально",
    });
  const editable = objects.filter((o) => !o.locked);
  // Таблицу и аудио Keynote не поворачивает и не отражает: «Угол» и «Зеркально» серые, у таблицы «Угол» ещё и пустой.
  const turns = canTurn(objects);
  const hasTable = objects.some((o) => o.content.type === "table");
  // У диаграммы Keynote раздела «Поворот» не показывает вовсе (s37).
  const allCharts = objects.length > 0 && objects.every((o) => o.content.type === "chart");
  // Как в Keynote: у блока, растущего по тексту, высота задаётся текстом — поле и пропорции серые.
  const heightByText = objects.length > 0 && objects.every((o) => o.content.type === "text" && o.content.text.autofit === "growHeight" && !o.placeholder);
  const order = slide.objects.map((o) => o.id);
  const selectedIds = objects.map((o) => o.id);
  const original =
    resizableMedia && info
      ? originalSizeFrame(
          resizableMedia.frame,
          resizableMedia.content.type === "image" ? resizableMedia.content.crop : undefined,
          info.pixelSize,
        )
      : null;
  const locked = objects.every((o) => o.locked);
  const setLocked = (v: boolean) =>
    void updateObjects((o) => ({ ...o, locked: v }), {
      label: v ? "закрепление" : "открепление",
    });
  const layerButton = (
    action: "back" | "front" | "backward" | "forward",
    icon: ReactNode,
    label: string,
    title?: string,
  ) => (
    <button
      className="layer-pair__btn"
      disabled={!canLayer(order, selectedIds, action)}
      onClick={() => void layer(action)}
      title={title ?? label.replace("­", "")}
      aria-label={label.replace("­", "")}
    >
      {icon}
    </button>
  );
  return (
    <>
      <Section className="insp-section--layers">
        <div className="layer-pairs">
          <div className="layer-pair">
            <div className="layer-pair__buttons">
              {layerButton(
                "back",
                InspIcon.layerBack(),
                "На задний план",
                "На задний план (⇧⌘B)",
              )}
              {layerButton(
                "front",
                InspIcon.layerFront(),
                "На передний план",
                "На передний план (⇧⌘F)",
              )}
            </div>
            <div className="layer-pair__captions">
              <span>
                На зад-
                <br />
                ний план
              </span>
              <span>
                На перед-
                <br />
                ний план
              </span>
            </div>
          </div>
          <div className="layer-pair">
            <div className="layer-pair__buttons">
              {layerButton("backward", InspIcon.layerBackward(), "Назад")}
              {layerButton("forward", InspIcon.layerForward(), "Вперед")}
            </div>
            <div className="layer-pair__captions">
              <span>Назад</span>
              <span>Вперед</span>
            </div>
          </div>
        </div>
        <div className="insp-buttons insp-buttons--align">
          <button
            // Как у Keynote (замер k74): доступная — синий квадратик с белой стрелкой, недоступная — серая.
            className={`popup popup--pulldown push-menu ${!editable.length || connected ? "popup--plain popup--off" : ""}`}
            // Как у Keynote: соединённую линию ставят объекты, выравнивать её нечего.
            disabled={!editable.length || !!connected}
            onClick={(e) =>
              menuBelow(
                e,
                ALIGN_ITEMS.map(([edge, label]) => ({
                  label,
                  onSelect: () => void alignSelection(edge),
                })),
              )
            }
          >
            <span className="push-menu__label">Выровнять</span>
            <span className="popup__arrows" aria-hidden>{pulldownArrow}</span>
          </button>
          <button
            className={`popup popup--pulldown push-menu ${!canDistribute(editable) ? "popup--plain popup--off" : ""}`}
            disabled={!canDistribute(editable)}
            onClick={(e) =>
              menuBelow(e, [
                { label: "Равномерно", onSelect: () => void distributeSelection("even") },
                { label: "По горизонтали", onSelect: () => void distributeSelection("horizontal") },
                { label: "По вертикали", onSelect: () => void distributeSelection("vertical") },
              ])
            }
          >
            <span className="push-menu__label">Распределить</span>
            <span className="popup__arrows" aria-hidden>{pulldownArrow}</span>
          </button>
        </div>
      </Section>
      {line ? <LineEndsSection line={line} disabled={!!connected || line.locked} /> : null}
      {first && !line ? (
        <>
          {allAudio ? null : (
          // Размер и позиция — в единицах линейки из настроек, как у Keynote («95 пт», «7,06 см», «2,78″»; замер k87).
          <Section className="insp-section--size">
            <div className="insp-grid">
              <span className="insp-grid__title">Размер</span>
              <Captioned caption="Ширина">
                <NumberField
                  label="Ширина"
                  value={common("width")}
                  mixedHint={first.frame.width}
                  min={1}
                  shownAs={(v) => formatLength(v, units)}
                  readAs={(raw) => parseLength(raw, units)}
                  step={lengthStep(units)}
                  onCommit={(width) => setSize({ width })}
                />
              </Captioned>
              <Captioned caption="Высота">
                <NumberField
                  label="Высота"
                  value={common("height")}
                  mixedHint={first.frame.height}
                  disabled={heightByText}
                  min={1}
                  shownAs={(v) => formatLength(v, units)}
                  readAs={(raw) => parseLength(raw, units)}
                  step={lengthStep(units)}
                  onCommit={(height) => setSize({ height })}
                />
              </Captioned>
            </div>
            <div className="insp-lock-aspect">
              <Checkbox
                disabled={heightByText || !canKeepAspect(objects)}
                checked={objects.every((o) => o.lockAspect) ? true : objects.some((o) => o.lockAspect) ? "mixed" : false}
                onChange={(v) =>
                  void updateObjects((o) => ({ ...o, lockAspect: v }), {
                    label: "Сохранять пропорции",
                  })
                }
              >
                Сохранять пропорции
              </Checkbox>
            </div>
            {resizableMedia ? (
              <div className="insp-original-size">
                <button
                  className="push-btn"
                  disabled={!original || resizableMedia.locked}
                  onClick={() =>
                    original &&
                    void execute(framesCommand(slide, [{ id: resizableMedia.id, frame: original }]))
                  }
                >
                  Исходный размер
                </button>
              </div>
            ) : null}
          </Section>
          )}
          <Section className="insp-section--position">
            <div className="insp-grid">
              <span className="insp-grid__title">Позиция</span>
              <Captioned caption="X">
                <NumberField
                  label="X"
                  value={common("x")}
                  mixedHint={first.frame.x}
                  shownAs={(v) => formatLength(v, units)}
                  readAs={(raw) => parseLength(raw, units)}
                  step={lengthStep(units)}
                  onCommit={(x) => setFrame({ x })}
                />
              </Captioned>
              <Captioned caption="Y">
                <NumberField
                  label="Y"
                  value={common("y")}
                  mixedHint={first.frame.y}
                  shownAs={(v) => formatLength(v, units)}
                  readAs={(raw) => parseLength(raw, units)}
                  step={lengthStep(units)}
                  onCommit={(y) => setFrame({ y })}
                />
              </Captioned>
            </div>
          </Section>
        </>
      ) : null}
      {allCharts || allAudio ? null : (
        <Section title="Поворот" className="insp-section--rotate">
          <div className="insp-rotate">
            <RotationKnob
              // У таблицы Keynote держит точку недоступной ручки сверху (замер k75).
              angle={hasTable ? TABLE_KNOB_ANGLE : sameAngle ? shownAngle : 0}
              disabled={!turns || connector}
              onChange={setRotation}
            />
            <Captioned caption="Угол">
              <NumberField
                label="Поворот"
                value={sameAngle && !connector && !hasTable ? shownAngle : "mixed"}
                mixedHint={connector || hasTable ? undefined : shownAngle}
                min={-360}
                max={360}
                suffix="°"
                width={69.5}
                disabled={!first || hasTable || connector}
                onCommit={(r) => setRotation(((r % 360) + 360) % 360, true)}
              />
            </Captioned>
            <Captioned caption="Зеркально">
              <div className="insp-flip">
                <button
                  className={`flip-btn ${objects.length && objects.every((o) => o.flipHorizontal) ? "flip-btn--on" : ""}`}
                  disabled={!turns || !!connected}
                  onClick={() => flip("flipHorizontal")}
                  title="Зеркально по горизонтали"
                  aria-label="Зеркально по горизонтали"
                >
                  {flipIcon(false)}
                </button>
                <button
                  className={`flip-btn ${objects.length && objects.every((o) => o.flipVertical) ? "flip-btn--on" : ""}`}
                  disabled={!turns || !!connected}
                  onClick={() => flip("flipVertical")}
                  title="Зеркально по вертикали"
                  aria-label="Зеркально по вертикали"
                >
                  {flipIcon(true)}
                </button>
              </div>
            </Captioned>
          </div>
        </Section>
      )}
      {rounded ? (
        // Как у Keynote 14: «Радиус угла» — под «Поворотом» во вкладке «Расстановка» (k16).
        <Section>
          <Row label="Радиус угла">
            <NumberField
              label="Радиус угла"
              value={rounded.cornerRadius}
              min={0}
              max={500}
              suffix="пт"
              width={62}
              disabled={first.locked}
              onCommit={(v) =>
                void updateObjects(
                  (o) =>
                    o.content.type === "shape" && o.content.geometry.type === "roundedRectangle"
                      ? { ...o, content: { ...o.content, geometry: { ...o.content.geometry, cornerRadius: v } } }
                      : o,
                  { label: "Радиус угла" },
                )
              }
            />
          </Row>
        </Section>
      ) : objects.length === 1 && first.content.type === "shape" && first.content.geometry.type === "path" && first.content.geometry.fromRoundedRectangle ? (
        // Keynote (k24, k25): после сброса манипуляторов у бывшего скруглённого прямоугольника
        // строка остаётся с 0 пт и включена, а ввод ничего не меняет.
        <Section>
          <Row label="Радиус угла">
            <NumberField
              key={ignoredRadiusInputs}
              label="Радиус угла"
              value={0}
              min={0}
              max={500}
              suffix="пт"
              width={62}
              disabled={first.locked}
              onCommit={() => setIgnoredRadiusInputs((n) => n + 1)}
            />
          </Row>
        </Section>
      ) : null}
      {line && connector ? <ConnectionSection line={line} /> : null}
      <Section className="insp-section--locks">
        <div className="insp-buttons insp-buttons--locks">
          <button
            className="push-btn"
            disabled={locked}
            onClick={() => setLocked(true)}
          >
            Закрепить
          </button>
          <button
            className="push-btn"
            disabled={!objects.some((o) => o.locked)}
            onClick={() => setLocked(false)}
          >
            Открепить
          </button>
        </div>
        <div className="insp-buttons insp-buttons--second">
          <button
            className="push-btn"
            disabled={!canGroup(objects)}
            onClick={() => void groupSelection()}
            title="Сгруппировать (⌥⌘G)"
          >
            Сгруппировать
          </button>
          <button
            className="push-btn"
            disabled={!canUngroup(objects)}
            onClick={() => void ungroupSelection()}
            title="Разгруппировать (⇧⌥⌘G)"
          >
            Разгруппировать
          </button>
        </div>
      </Section>
      {objects.length > 0 && objects.every((o) => o.content.type === "group") ? <LabelsSection objects={objects} /> : null}
    </>
  );
}

/** Концы линии в точках слайда: у угловой — первая и последняя вершины пути. */
function lineEnds(o: SlideObject): { start: Point; end: Point } {
  const g = o.content.type === "shape" ? o.content.geometry : null;
  return g?.type === "line" && g.elbow ? elbowEndpoints(o.frame, g.elbow) : lineEndpoints(o.frame);
}

/** «Начало» и «Конец» линии, как у Keynote; у соединительной концы ставят объекты — поля серые. */
function LineEndsSection({ line, disabled }: { line: SlideObject; disabled: boolean }) {
  const ends = lineEnds(line);
  const move = (which: "start" | "end", axis: "x" | "y", v: number) =>
    void updateObjects(
      (o) => {
        const now = lineEnds(o);
        const p = { ...now[which], [axis]: v };
        const [start, end] = which === "start" ? [p, now.end] : [now.start, p];
        if (o.content.type !== "shape" || o.content.geometry.type !== "line") return o;
        const g = o.content.geometry;
        if (g.elbow) {
          const moved = elbowFromEndpoints(start, end, g.elbow);
          return { ...o, frame: moved.frame, content: { ...o.content, geometry: { ...g, elbow: moved.elbow } } };
        }
        return { ...o, frame: lineFrameFromEndpoints(start, end, o.frame.height) };
      },
      { ids: [line.id], label: which === "start" ? "Начало линии" : "Конец линии" },
    );
  const row = (which: "start" | "end", title: string) => (
    <div className="insp-grid">
      <span className="insp-grid__title">{title}</span>
      {(["x", "y"] as const).map((axis) => (
        <Captioned key={axis} caption={axis.toUpperCase()}>
          <NumberField
            label={`${title} ${axis.toUpperCase()}`}
            value={Math.round(ends[which][axis])}
            suffix="пт"
            disabled={disabled}
            onCommit={(v) => move(which, axis, v)}
          />
        </Captioned>
      ))}
    </div>
  );
  return (
    <Section className="insp-section--line-ends">
      {row("start", "Начало")}
      {row("end", "Конец")}
    </Section>
  );
}

const CONNECTION_KINDS: { value: ConnectionKind; label: string }[] = [
  { value: "straight", label: "Прямая" },
  { value: "curve", label: "Кривая" },
  { value: "elbow", label: "Углом" },
];

/** «Соединение» и «Сдвиг» соединительной линии, как у Keynote. */
function ConnectionSection({ line }: { line: SlideObject }) {
  if (line.content.type !== "shape") return null;
  const { geometry } = line.content;
  const edit = (label: string, change: (c: Extract<SlideObject["content"], { type: "shape" }>) => Extract<SlideObject["content"], { type: "shape" }>) =>
    void updateObjects((o) => (o.content.type === "shape" ? { ...o, content: change(o.content) } : o), { ids: [line.id], label });
  const setKind = (kind: ConnectionKind) => edit("Соединение", (c) => ({ ...c, geometry: withConnectionKind(c.geometry, kind, slideSize()) }));
  const setOffset = (end: 0 | 1, v: number) => edit("Сдвиг", (c) => withLineOffset(c, end, v));
  // Как у Keynote (k25): у свободной соединительной «Сдвиг» тоже вводится и хранится в линии.
  const [startOffset, endOffset] = lineOffsets(line.content);
  return (
    <Section title="Соединение" className="insp-section--connection">
      <Segmented label="Соединение" value={connectionKindOf(geometry)} options={CONNECTION_KINDS} onChange={setKind} wide plain />
      <div className="insp-grid">
        <span className="insp-grid__title">Сдвиг</span>
        <Captioned caption="Начало">
          <NumberField label="Сдвиг начала" value={startOffset} min={0} suffix="пт" onCommit={(v) => setOffset(0, v)} />
        </Captioned>
        <Captioned caption="Конец">
          <NumberField label="Сдвиг конца" value={endOffset} min={0} suffix="пт" onCommit={(v) => setOffset(1, v)} />
        </Captioned>
      </div>
    </Section>
  );
}
