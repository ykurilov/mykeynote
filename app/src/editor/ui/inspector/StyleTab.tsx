// Формат → Стиль: заливка, обводка, тень, прозрачность, фигура, таблица.
import { type CSSProperties } from "react";
import type { LineEnd } from "../../../bindings/LineEnd";
import type { SlideObject } from "../../../bindings/SlideObject";
import type { TextContent } from "../../../bindings/TextContent";
import { execute, objectText, seal, updateObjects } from "../../actions";
import { labelsApply } from "../../logic/objectLabels";
import { lineEnds, withLineEnds } from "../../logic/lineEnds";
import { isLineLike, lookTargets, styleKind } from "../../logic/styles";
import {
  deleteColumn,
  deleteRow,
  insertColumn,
  insertRow,
  tableSize,
} from "../../logic/table";
import {
  Checkbox,
  ColorWell,
  NumberField,
  Row,
  Section,
  Select,
  Slider,
} from "../controls";

import { LabelsSection } from "./LabelsSection";
import { ShadowSection } from "./ShadowSection";
import { StyleGrid } from "./StyleGrid";
import { PictureSelect } from "./PictureSelect";
import { dashOptions, lineEndOptions } from "./linePictures";
import {
  type Edit,
  FillControl,
  fillCss,
  keyFor,
  PreviewWell,
  objectFill,
  objectStroke,
  useSelection,
  withStroke,
} from "./common";
import { useActiveCell } from "./activeCell";

/** `apply` — куда идёт правка вида вместо слайда (вид будущей линии пера). */
export function StyleTab({ objects, apply }: { objects: SlideObject[]; apply?: (f: (o: SlideObject) => SlideObject) => void }) {
  const first = objects[0];
  // Вид (стиль, заливка, обводка, концы, фигура) — у объектов внутри групп.
  const looks = lookTargets(objects);
  const look = looks[0] ?? first;
  const fill = objectFill(look);
  const stroke = objectStroke(look);
  const editOf =
    (targets: SlideObject[]): Edit =>
    (field, f, final, label) =>
      apply ? apply(f) : void updateObjects(f, { ids: targets.map((o) => o.id), coalesceKey: keyFor(targets, field), label }).then(
        () => (final ? seal() : undefined),
      );
  const edit = editOf(objects);
  const editLook = editOf(looks);
  const c = look.content;
  // Выделены одни линии — панель линии, как у Keynote: без заливки, «Обводка» с концами.
  const lines = looks.every(isLineLike);
  const ends = c.type === "shape" ? lineEnds(c.geometry) : null;
  const setEnd = (side: 0 | 1, end: LineEnd) =>
    editLook(
      "lineEnds",
      (o) => {
        if (o.content.type !== "shape") return o;
        const g = o.content.geometry;
        const ends = lineEnds(g);
        if (!ends || (g.type !== "line" && g.type !== "path")) return o;
        const geometry = withLineEnds(g, side === 0 ? end : ends[0], side === 1 ? end : ends[1]);
        return { ...o, content: { ...o.content, geometry } };
      },
      true,
      "Концы линии",
    );

  return (
    <>
      {styleKind(looks) ? (
        <Section className="insp-section--styles">
          <StyleGrid objects={looks} apply={apply} />
        </Section>
      ) : null}
      {fill && !lines ? (
        <Section
          className="insp-section--look insp-section--fill"
          title="Заливка"
          collapsible
          aside={
            looks.some((o) => JSON.stringify(objectFill(o)) !== JSON.stringify(fill)) ? (
              <PreviewWell kind="mixed" />
            ) : fill.type === "none" ? (
              <PreviewWell kind="none" />
            ) : (
              <PreviewWell kind="value" background={fillCss(fill)} />
            )
          }
        >
          <FillControl
            label="Заливка"
            fill={fill}
            onChange={(f, final) =>
              editLook(
                "fill",
                (o) =>
                  o.content.type === "text" || o.content.type === "shape"
                    ? { ...o, content: { ...o.content, fill: f } }
                    : o,
                final,
                "Заливка",
              )
            }
          />
        </Section>
      ) : null}
      {stroke !== null ? (
        <Section
          className="insp-section--look"
          title={lines ? "Обводка" : "Обрамление"}
          collapsible
          aside={
            stroke ? (
              <PreviewWell kind="value">
                <span className="preview-well__line" style={{ borderTopColor: stroke.color, borderTopStyle: stroke.dash === "solid" ? "solid" : stroke.dash === "dot" ? "dotted" : "dashed", borderTopWidth: Math.min(4, Math.max(1, stroke.width / 2)) }} />
              </PreviewWell>
            ) : (
              <PreviewWell kind="none" />
            )
          }
        >
          <div className="insp-line">
            <Select
              label="Обрамление"
              width="100%"
              value={stroke ? "line" : "none"}
              options={[
                { value: "none", label: "Нет" },
                { value: "line", label: "Линия" },
                ...(lines ? [] : [{ value: "frame" as const, label: "Рамка с изображением", disabled: true }]),
              ]}
              onChange={(v) =>
                editLook(
                  "stroke",
                  (o) =>
                    withStroke(
                      o,
                      v === "none"
                        ? undefined
                        : {
                            color: stroke?.color ?? "#000000",
                            width: stroke?.width ?? 3,
                            dash: "solid",
                          },
                    ),
                  true,
                  "Обводка",
                )
              }
            />
          </div>
          {stroke ? (
            <div className="insp-line insp-line--spread">
              <PictureSelect
                label="Вид линии"
                width={100}
                value={stroke.dash}
                options={dashOptions}
                onChange={(v) =>
                  editLook(
                    "stroke",
                    (o) =>
                      withStroke(o, {
                        ...(objectStroke(o) ?? stroke),
                        dash: v,
                      }),
                    true,
                    "Обводка",
                  )
                }
              />
              <ColorWell
                label="Цвет обводки"
                value={stroke.color}
                onChange={(col) =>
                  editLook(
                    "strokeColor",
                    (o) =>
                      withStroke(o, {
                        ...(objectStroke(o) ?? stroke),
                        color: col,
                      }),
                    false,
                    "Обводка",
                  )
                }
              />
              <NumberField
                label="Толщина обводки"
                value={stroke.width}
                min={0.5}
                max={100}
                suffix="пт"
                width={52}
                onCommit={(w) =>
                  editLook(
                    "strokeWidth",
                    (o) =>
                      withStroke(o, {
                        ...(objectStroke(o) ?? stroke),
                        width: w,
                      }),
                    true,
                    "Обводка",
                  )
                }
              />
            </div>
          ) : null}
          {stroke && lines && ends ? (
            <Row label="Концы:">
              <PictureSelect label="Начало линии" width={72} value={ends[0]} options={lineEndOptions("start")} onChange={(v) => setEnd(0, v)} />
              <PictureSelect label="Конец линии" width={72} value={ends[1]} options={lineEndOptions("end")} onChange={(v) => setEnd(1, v)} />
            </Row>
          ) : null}
        </Section>
      ) : null}
      {c.type === "shape" &&
      (c.geometry.type === "roundedRectangle" ||
        c.geometry.type === "polygon" ||
        c.geometry.type === "star") ? (
        <ShapeSection object={look} edit={editLook} />
      ) : null}
      {c.type === "table" ? <TableSection object={first} /> : null}
      <ShadowSection object={first} edit={edit} />
      <Section className="insp-section--reflection">
        <div className="insp-line insp-line--spread">
          <Checkbox
            checked={objects.every((o) => o.reflection) ? true : objects.some((o) => o.reflection) ? "mixed" : false}
            onChange={(v) =>
              edit(
                "reflection",
                (o) => ({ ...o, reflection: v ? { opacity: 0.5 } : undefined }),
                true,
                "Отражение",
              )
            }
          >
            Отражение
          </Checkbox>
        </div>
        {first.reflection ? (
          <div className="insp-line insp-line--spread">
            <Slider
              label="Непрозрачность отражения"
              value={Math.round(first.reflection.opacity * 100)}
              onChange={(v, final) =>
                edit(
                  "reflection",
                  (o) => ({ ...o, reflection: { opacity: v / 100 } }),
                  final,
                  "Отражение",
                )
              }
            />
          </div>
        ) : null}
      </Section>
      <Section title="Непрозрачность" className="insp-section--opacity">
        <div className="insp-line insp-line--spread">
          <Slider
            label="Непрозрачность"
            value={Math.round(first.opacity * 100)}
            onChange={(v, final) =>
              edit(
                "opacity",
                (o) => ({ ...o, opacity: v / 100 }),
                final,
                "Прозрачность",
              )
            }
          />
          <NumberField
            label="Непрозрачность, %"
            value={Math.round(first.opacity * 100)}
            min={0}
            max={100}
            suffix="%"
            width={64}
            onCommit={(v) =>
              edit(
                "opacity",
                (o) => ({ ...o, opacity: v / 100 }),
                true,
                "Прозрачность",
              )
            }
          />
        </div>
      </Section>
      {labelsApply(objects) ? <LabelsSection objects={objects} /> : null}
    </>
  );
}

export function ShapeSection({
  object,
  edit,
}: {
  object: SlideObject;
  edit: Edit;
}) {
  if (object.content.type !== "shape") return null;
  const g = object.content.geometry;
  // Радиус угла — во вкладке «Расстановка», как у Keynote; здесь остаётся только число сторон.
  if (g.type !== "polygon") return null;
  const set = (patch: object) =>
    edit(
      "geometry",
      (o) =>
        o.content.type === "shape"
          ? {
              ...o,
              content: {
                ...o.content,
                geometry: { ...o.content.geometry, ...patch } as typeof g,
              },
            }
          : o,
      true,
      "Форма",
    );
  return (
    <Section>
      <Row label="Стороны">
        <NumberField
          label="Число сторон"
          value={g.sides}
          min={3}
          max={16}
          width={62}
          onCommit={(v) => set({ sides: Math.round(v) })}
        />
      </Row>
      {/* Лучи звезды у Keynote меняются только зелёной ручкой на холсте. */}
    </Section>
  );
}

export function TableSection({ object }: { object: SlideObject }) {
  const { slide } = useSelection();
  const activeCell = useActiveCell(object);
  if (object.content.type !== "table" || !slide) return null;
  const { type: _t, ...table } = object.content;
  const apply = (next: typeof table, label: string) => {
    const size = tableSize(next);
    void execute({
      type: "batch",
      label,
      commands: [
        {
          type: "updateObjects",
          slide: slide.id,
          objects: [
            {
              ...object,
              frame: {
                ...object.frame,
                width: size.width,
                height: size.height,
              },
              content: { type: "table", ...next },
            },
          ],
        },
      ],
    });
  };
  const row = activeCell?.row ?? table.rows.length - 1;
  const col = activeCell?.col ?? table.columns.length - 1;
  return (
    <Section title="Таблица">
      <Row label={`Строки: ${table.rows.length}`}>
        <button
          className="push-btn"
          onClick={() => apply(insertRow(table, row + 1), "добавление строки")}
        >
          Добавить
        </button>
        <button
          className="push-btn"
          disabled={table.rows.length <= 1}
          onClick={() => apply(deleteRow(table, row), "удаление строки")}
        >
          Удалить
        </button>
      </Row>
      <Row label={`Столбцы: ${table.columns.length}`}>
        <button
          className="push-btn"
          onClick={() =>
            apply(insertColumn(table, col + 1), "добавление колонки")
          }
        >
          Добавить
        </button>
        <button
          className="push-btn"
          disabled={table.columns.length <= 1}
          onClick={() => apply(deleteColumn(table, col), "удаление колонки")}
        >
          Удалить
        </button>
      </Row>
      <Checkbox
        checked={table.headerRows > 0}
        onChange={(v) =>
          apply({ ...table, headerRows: v ? 1 : 0 }, "Строка заголовка")
        }
      >
        Строка заголовка
      </Checkbox>
    </Section>
  );
}

export function firstText(objects: SlideObject[]): TextContent | null {
  for (const o of objects) {
    const t = objectText(o);
    if (t) return t;
    if (o.content.type === "table")
      return o.content.rows[0]?.cells[0]?.text ?? null;
  }
  return null;
}

export const glyph = (style: CSSProperties, ch: string) => (
  <span className="glyph" style={style}>
    {ch}
  </span>
);
