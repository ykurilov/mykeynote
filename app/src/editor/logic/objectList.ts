// «Список объектов» Keynote: объекты слайда сверху вниз по слоям (верхний —
// первым), группы раскрываются, поле «Фильтр» ищет по имени.
import type { Layout } from "../../bindings/Layout";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";
import { libraryShapeName } from "./shapeLibrary";

export type ObjectListRow = {
  id: string;
  depth: number;
  name: string;
  kind: SlideObject["content"]["type"] | "line";
  locked: boolean;
  group: boolean;
  expanded: boolean;
  /** Нетронутый заполнитель: имя — подсказка макета, Keynote пишет его серым курсивом. */
  prompt: boolean;
};

const allText = (t: TextContent | undefined): string => (t?.body.paragraphs ?? []).map((p) => p.runs.map((r) => r.text).join("")).join("\n");
const textContent = (o: SlideObject): TextContent | undefined => (o.content.type === "text" || o.content.type === "shape" ? o.content.text : undefined);

/** Подсказка макета, если заполнитель пуст или в нём ещё она. */
export function placeholderPrompt(o: SlideObject, layout: Layout | undefined): string | null {
  if (!o.placeholder || o.name) return null;
  const source = layout?.objects.find((l) => l.placeholder === o.placeholder);
  const prompt = source ? allText(textContent(source)) : "";
  const own = allText(textContent(o));
  if (!prompt.trim() || (own.trim() && own !== prompt)) return null;
  return firstLine(textContent(source!));
}

const firstLine = (t: TextContent | undefined): string =>
  (t?.body.paragraphs ?? []).map((p) => p.runs.map((r) => r.text).join("").trim()).find((s) => s.length > 0) ?? "";

const KIND_LABEL: Record<ObjectListRow["kind"], string> = {
  text: "Текст",
  shape: "Фигура",
  line: "Линия",
  image: "Изображение",
  video: "Фильм",
  webVideo: "Видео из интернета",
  liveVideo: "Видеотрансляция",
  gallery: "Галерея изображений",
  audio: "Аудио",
  table: "Таблица",
  chart: "Диаграмма",
  group: "Группа",
};

export function objectKind(o: SlideObject): ObjectListRow["kind"] {
  return o.content.type === "shape" && o.content.geometry.type === "line" ? "line" : o.content.type;
}

/** Имя в списке: своё имя объекта, иначе первая строка текста или имя файла, иначе вид объекта. */
export function objectListName(o: SlideObject): string {
  if (o.name) return o.name;
  const c = o.content;
  const own =
    c.type === "text"
      ? firstLine(c.text)
      : c.type === "shape"
        ? firstLine(c.text)
        : c.type === "image" || c.type === "video" || c.type === "audio"
          ? (c.fileName ?? "")
          : c.type === "webVideo"
            ? (c.title ?? c.url)
            : c.type === "liveVideo"
              ? (c.sourceName ?? "")
              : "";
  return own || KIND_LABEL[objectKind(o)];
}

/** Подходит ли объект под фильтр: по имени без учёта регистра; группа — если подходит хоть один её объект. */
export function matchesObjectFilter(o: SlideObject, query: string, layout?: Layout): boolean {
  const q = query.trim().toLocaleLowerCase("ru");
  if (!q) return true;
  const name = placeholderPrompt(o, layout) ?? objectListName(o);
  if (name.toLocaleLowerCase("ru").includes(q)) return true;
  return o.content.type === "group" && o.content.objects.some((c) => matchesObjectFilter(c, q, layout));
}

/** Строки списка. С фильтром группы с подходящими объектами раскрыты сами. */
export function objectListRows(objects: readonly SlideObject[], expanded: ReadonlySet<string>, query = "", layout?: Layout): ObjectListRow[] {
  const filtering = query.trim().length > 0;
  const rows: ObjectListRow[] = [];
  const walk = (list: readonly SlideObject[], depth: number) => {
    for (let i = list.length - 1; i >= 0; i--) {
      const o = list[i];
      if (!matchesObjectFilter(o, query, layout)) continue;
      const group = o.content.type === "group";
      const open = group && (expanded.has(o.id) || filtering);
      const prompt = placeholderPrompt(o, layout);
      rows.push({ id: o.id, depth, name: prompt ?? objectListName(o), kind: objectKind(o), locked: o.locked, group, expanded: open, prompt: prompt !== null });
      if (open && o.content.type === "group") walk(o.content.objects, depth + 1);
    }
  };
  walk(objects, 0);
  return rows;
}

/**
 * Куда в слоях документа (снизу вверх, без перетаскиваемых) встанут объекты,
 * брошенные в щель `gap` списка верхнего уровня (сверху вниз; 0 — над первым).
 * Ответ — `toIndex` команды moveObjects.
 */
export function listDropIndex(topRows: readonly string[], moving: ReadonlySet<string>, gap: number): number {
  const rest = topRows.filter((id) => !moving.has(id));
  const above = topRows.slice(0, gap).filter((id) => !moving.has(id)).length;
  return rest.length - above;
}

/** Имя объекта в окне «Порядок», как у Keynote 14 (замер K96): своё имя, текст или имя файла;
 *  у безымянной фигуры без текста — её название из библиотеки фигур («Кружок», «Квадрат»), без номера. */
export function buildOrderName(o: SlideObject): string {
  const c = o.content;
  if (!o.name && c.type === "shape" && c.geometry.type !== "line" && !firstLine(c.text)) return libraryShapeName(c.geometry) ?? KIND_LABEL.shape;
  return objectListName(o);
}
