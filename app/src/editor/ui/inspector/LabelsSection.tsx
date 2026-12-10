import type { SlideObject } from "../../../bindings/SlideObject";
import { seal, updateObjects } from "../../actions";
import { labelState, withCaption, withTitle, withTitlePosition } from "../../logic/objectLabels";
import { Checkbox, Section, Select } from "../controls";

/** «Заголовок» и «Подпись» объекта: внизу «Стиля» у фигур и картинок, внизу «Расстановки» у групп, как в Keynote. */
export function LabelsSection({ objects }: { objects: SlideObject[] }) {
  const title = labelState(objects, "title");
  const position = objects.find((o) => o.title)?.title?.position ?? "top";
  const change = (f: (o: SlideObject) => SlideObject, label: string) =>
    void updateObjects(f, { label }).then(() => seal());
  return (
    <Section className="insp-section--labels">
      <div className="insp-line insp-line--ends">
        <Checkbox checked={title} onChange={(v) => change((o) => withTitle(o, v), v ? "Показать заголовок" : "Скрыть заголовок")}>
          Заголовок
        </Checkbox>
        <Select
          label="Положение заголовка"
          width={120}
          value={position}
          disabled={title === false}
          options={[
            { value: "top", label: "Вверху" },
            { value: "bottom", label: "Внизу" },
          ]}
          onChange={(v) => change((o) => withTitlePosition(o, v), "Положение заголовка")}
        />
      </div>
      <Checkbox checked={labelState(objects, "caption")} onChange={(v) => change((o) => withCaption(o, v), v ? "показ подписи" : "скрытие подписи")}>
        Подпись
      </Checkbox>
    </Section>
  );
}
