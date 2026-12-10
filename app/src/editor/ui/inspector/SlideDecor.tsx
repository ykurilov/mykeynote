// Раздел «Оформление» панели «Слайд»: заголовок, основной текст и номер слайда.
import type { PlaceholderKind } from "../../../bindings/PlaceholderKind";
import type { Presentation } from "../../../bindings/Presentation";
import type { Slide } from "../../../bindings/Slide";
import { execute } from "../../actions";
import { placeholderTemplate } from "../../logic/placeholderTemplates";
import { Checkbox, Section } from "../controls";

/** «Основной текст» в макете может называться подзаголовком (титульный слайд). */
function bodyKind(layoutKinds: Set<PlaceholderKind>): PlaceholderKind {
  if (layoutKinds.has("body")) return "body";
  return layoutKinds.has("subtitle") ? "subtitle" : "body";
}

export function SlideDecor({ presentation, slide }: { presentation: Presentation; slide: Slide }) {
  const layout = presentation.theme.layouts.find((l) => l.id === slide.layout);
  const inLayout = new Set<PlaceholderKind>(layout?.objects.flatMap((o) => (o.placeholder ? [o.placeholder] : [])));
  const items: { label: string; kind: PlaceholderKind }[] = [
    { label: "Заголовок", kind: "title" },
    { label: "Основной текст", kind: bodyKind(inLayout) },
    { label: "Номер слайда", kind: "slideNumber" },
  ];
  return (
    <Section title="Оформление" className="slide-decor">
      <div className="insp-checks">
        {items.map(({ label, kind }) => {
          const shown = slide.objects.some((o) => o.placeholder === kind);
          return (
            <Checkbox
              key={kind}
              checked={shown}
              disabled={!shown && !placeholderTemplate(presentation.theme, layout, kind)}
              onChange={(visible) => void execute({ type: "setSlidePlaceholder", slide: slide.id, kind, visible })}
            >
              {label}
            </Checkbox>
          );
        })}
      </div>
    </Section>
  );
}
