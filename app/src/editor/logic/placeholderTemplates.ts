// Образцы заполнителей, как `Theme::placeholder_templates` в mk-model: свой у макета, иначе его скрытый
// (подзаголовок «Градиента»), а заголовок и текст — иначе из «Заголовка и пунктов». Так у мастеров
// Keynote: заголовок и текст есть у каждого, только скрыты, и на «Пустом» галочки работают.
import type { Layout } from "../../bindings/Layout";
import type { PlaceholderKind } from "../../bindings/PlaceholderKind";
import type { SlideObject } from "../../bindings/SlideObject";
import type { Theme } from "../../bindings/Theme";

const TITLE_BODY_LAYOUT = "title-body";
const BORROWED: readonly PlaceholderKind[] = ["title", "body"];

export function placeholderTemplate(theme: Theme, layout: Layout | undefined, kind: PlaceholderKind): SlideObject | undefined {
  return placeholderTemplates(theme, layout, kind)[0];
}

/** Все образцы вида по порядку: n-й заполнитель этого вида на слайде повторяет n-й образец. */
export function placeholderTemplates(theme: Theme, layout: Layout | undefined, kind: PlaceholderKind): SlideObject[] {
  const of = (objects: readonly SlideObject[] | undefined) => (objects ?? []).filter((o) => o.placeholder === kind);
  const own = of(layout?.objects);
  if (own.length) return own;
  const hidden = of(layout?.hiddenPlaceholders ?? undefined).slice(0, 1);
  if (hidden.length || !BORROWED.includes(kind)) return hidden;
  return of(theme.layouts.find((l) => l.id === TITLE_BODY_LAYOUT)?.objects).slice(0, 1);
}

/** Макет, дополненный одолженными заголовком и текстом и скрытыми заполнителями: по нему ищутся подсказки пустых заполнителей. */
export function promptLayout(theme: Theme, layout: Layout | undefined): Layout | undefined {
  if (!layout) return layout;
  const hiddenKinds = (layout.hiddenPlaceholders ?? []).flatMap((o) => (o.placeholder ? [o.placeholder] : []));
  const kinds = [...new Set([...BORROWED, ...hiddenKinds])];
  const borrowed = kinds.filter((k) => !layout.objects.some((o) => o.placeholder === k)).flatMap((k) => placeholderTemplate(theme, layout, k) ?? []);
  return borrowed.length ? { ...layout, objects: [...layout.objects, ...borrowed] } : layout;
}
