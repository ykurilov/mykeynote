// Режим «Редактировать макеты слайдов», как в Keynote: лента и холст
// показывают макеты темы. Макет на холсте — «слайд-поверхность» с id
// `layout:<id макета>`; правки объектов на ней ядро применяет к макету
// (команда `editLayout`), и слайды этого макета следуют за ним.
import type { Command } from "../../bindings/Command";
import type { Layout } from "../../bindings/Layout";
import type { PlaceholderKind } from "../../bindings/PlaceholderKind";
import type { Presentation } from "../../bindings/Presentation";
import type { Slide } from "../../bindings/Slide";
import type { SlideGuide } from "../../bindings/SlideGuide";
import type { SlideObject } from "../../bindings/SlideObject";
import { newObjectId, plainText } from "./objects";
import { placeholderTemplate } from "./placeholderTemplates";

const PREFIX = "layout:";

export const layoutSurface = (layout: string) => `${PREFIX}${layout}`;

/** Id макета, если это поверхность макета; иначе null. */
export const surfaceLayout = (slide: string | null | undefined): string | null =>
  slide?.startsWith(PREFIX) ? slide.slice(PREFIX.length) : null;

/** Презентация, где вместо слайдов — поверхности макетов темы. */
export function layoutView(p: Presentation): Presentation {
  return { ...p, slides: p.theme.layouts.map(surfaceOf) };
}

function surfaceOf(l: Layout): Slide {
  const s: Slide = { id: layoutSurface(l.id), layout: l.id, objects: l.objects, notes: "", builds: [], skipped: false, indent: 0, collapsed: false };
  if (l.background) s.background = l.background;
  if (l.guides?.length) s.guides = l.guides;
  return s;
}

/**
 * Направляющие макета, на котором стоит слайд, как у Keynote 14.5 (k108, k109): к ним прилипают, а показывают по флажку вида.
 * На поверхности самого макета они уже свои (их тянут и правят), второй раз не считаются.
 */
export function slideLayoutGuides(p: Presentation, slide: Slide | null): SlideGuide[] {
  if (!slide || surfaceLayout(slide.id)) return [];
  return p.theme.layouts.find((l) => l.id === slide.layout)?.guides ?? [];
}

/** Команды объектов и фона, которые ядро умеет применять к макету. */
const LAYOUT_OBJECT_COMMANDS = new Set<Command["type"]>([
  "insertObjects",
  "updateObjects",
  "shiftTableReferences",
  "setObjectFrames",
  "deleteObjects",
  "moveObjects",
  "alignObjects",
  "distributeObjects",
  "groupObjects",
  "ungroupObjects",
  "setSlideBackground",
  "setGuides",
]);

const commandSlide = (c: Command): string | null => ("slide" in c && typeof c.slide === "string" ? c.slide : null);

/** Макеты, которых касается команда (через поверхности); null — команда не для поверхности. */
function surfaceLayouts(c: Command): Set<string> {
  if (c.type === "batch") return new Set(c.commands.flatMap((x) => [...surfaceLayouts(x)]));
  const l = surfaceLayout(commandSlide(c));
  return new Set(l ? [l] : []);
}

/**
 * Команда окна в режиме макетов: правки поверхности заворачиваются в
 * `editLayout` (один шаг отмены). Null — команду к макету применить нельзя
 * (заметки, переходы, смена макета слайда и т. п.), окно её не шлёт.
 */
export function toLayoutCommand(c: Command): Command | null {
  if (c.type === "batch") {
    const layouts = surfaceLayouts(c);
    if (layouts.size === 0) return c;
    if (layouts.size === 1 && c.commands.every((x) => surfaceAllowed(x))) return { type: "editLayout", layout: [...layouts][0], commands: [c] };
    const commands = c.commands.map(toLayoutCommand);
    return commands.every((x): x is Command => x !== null) ? { ...c, commands } : null;
  }
  const layout = surfaceLayout(commandSlide(c));
  if (!layout) return c;
  return LAYOUT_OBJECT_COMMANDS.has(c.type) ? { type: "editLayout", layout, commands: [c] } : null;
}

function surfaceAllowed(c: Command): boolean {
  if (c.type === "batch") return c.commands.every(surfaceAllowed);
  return LAYOUT_OBJECT_COMMANDS.has(c.type) && surfaceLayout(commandSlide(c)) !== null;
}

// ---------- Галочки «Заголовок», «Основной текст», «Номер слайда»

export const LAYOUT_PLACEHOLDERS: { kind: PlaceholderKind; label: string }[] = [
  { kind: "title", label: "Заголовок" },
  { kind: "body", label: "Основной текст" },
  { kind: "slideNumber", label: "Номер слайда" },
];

/**
 * Включить или убрать заполнитель на макете. Новый берётся из другого
 * макета темы (там уже настроены место и стиль), а если такого нет —
 * создаётся по умолчанию.
 */
export function placeholderCommand(p: Presentation, layout: string, kind: PlaceholderKind, visible: boolean): Command | null {
  const l = p.theme.layouts.find((x) => x.id === layout);
  if (!l) return null;
  const present = l.objects.filter((o) => o.placeholder === kind);
  const slide = layoutSurface(layout);
  if (!visible) return present.length ? { type: "deleteObjects", slide, objects: present.map((o) => o.id) } : null;
  if (present.length) return null;
  const template = placeholderTemplate(p.theme, l, kind) ?? p.theme.layouts.flatMap((x) => x.objects).find((o) => o.placeholder === kind);
  const object = template ? withNewIds(template) : defaultPlaceholder(kind, p.slideSize);
  return { type: "insertObjects", slide, objects: [object] };
}

function defaultPlaceholder(kind: PlaceholderKind, size: { width: number; height: number }): SlideObject {
  const { width: w, height: h } = size;
  const spec: Record<PlaceholderKind, { frame: [number, number, number, number]; role: "title" | "subtitle" | "body" | "caption"; text: string }> = {
    title: { frame: [160, 80, w - 320, 180], role: "title", text: "Заголовок слайда" },
    subtitle: { frame: [160, 640, w - 320, 140], role: "subtitle", text: "Подзаголовок слайда" },
    body: { frame: [160, 300, w - 320, h - 400], role: "body", text: "Текст пункта на слайде" },
    slideNumber: { frame: [w / 2 - 60, h - 90, 120, 50], role: "caption", text: "#" },
    media: { frame: [w / 4, h / 4, w / 2, h / 2], role: "body", text: "" },
    liveVideo: { frame: [w / 2, h / 4, w / 3, w / 3], role: "body", text: "" },
  };
  const s = spec[kind];
  const [x, y, width, height] = s.frame;
  const text = plainText(s.role, s.text);
  if (kind === "slideNumber") text.paragraphStyle = { align: "center" };
  return {
    id: newObjectId(),
    frame: { x, y, width, height, rotation: 0 },
    opacity: 1,
    locked: false,
    flipHorizontal: false,
    flipVertical: false,
    lockAspect: false,
    placeholder: kind,
    content: { type: "text", text, fill: { type: "none" } },
  } as SlideObject;
}

// ---------- Новый, копия, удаление

export const newLayoutId = () => newObjectId().replace(/^o_/, "l_");

/** Копия объекта со свежими id (и у вложенных в группу). */
export function withNewIds(o: SlideObject): SlideObject {
  const copy: SlideObject = structuredClone(o);
  const renew = (x: SlideObject) => {
    x.id = newObjectId();
    if (x.content.type === "group") x.content.objects.forEach(renew);
  };
  renew(copy);
  return copy;
}

/** Копия макета под новым id и именем (для «Дублировать» и «Новый макет слайда»). */
export function copyLayout(l: Layout, name: string): Layout {
  const copy: Layout = { id: newLayoutId(), name, objects: l.objects.map(withNewIds) };
  if (l.background) copy.background = structuredClone(l.background);
  return copy;
}

/** Имя копии, которого ещё нет среди макетов: «Имя копия», «Имя копия 2»… */
export function copyName(p: Presentation, name: string): string {
  const taken = new Set(p.theme.layouts.map((l) => l.name));
  const base = `${name} копия`;
  if (!taken.has(base)) return base;
  for (let i = 2; ; i++) if (!taken.has(`${base} ${i}`)) return `${base} ${i}`;
}

/** Сколько слайдов на макете. */
export const slidesOnLayout = (p: Presentation, layout: string) => p.slides.filter((s) => s.layout === layout).length;

/** Замена по умолчанию при удалении: соседний макет. */
export function defaultReplacement(p: Presentation, layout: string): string | null {
  const ls = p.theme.layouts;
  const i = ls.findIndex((l) => l.id === layout);
  const next = ls[i + 1] ?? ls[i - 1];
  return i < 0 || !next ? null : next.id;
}

/** Заголовок окна удаления макета, как в Keynote: «3 слайда используют этот макет слайда.» */
export function deleteLayoutTitle(slides: number): string {
  const n10 = slides % 10;
  const n100 = slides % 100;
  const few = n10 >= 2 && n10 <= 4 && (n100 < 12 || n100 > 14);
  const word = n10 === 1 && n100 !== 11 ? "слайд" : few ? "слайда" : "слайдов";
  return `${slides} ${word} ${n10 === 1 && n100 !== 11 ? "использует" : "используют"} этот макет слайда.`;
}
