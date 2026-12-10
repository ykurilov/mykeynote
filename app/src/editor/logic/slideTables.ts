// Таблицы слайда с именами, как в Keynote и в ядре (crates/model/src/table.rs,
// `slide_tables`): имя — заголовок таблицы, без него «Таблица N» по месту на слайде.
// Имена всегда разные: имя, уже взятое таблицей выше, получает номер « 2», « 3»… мимо чужих имён.
// По этим именам формулы ссылаются на другие таблицы («Цены::B1»).
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";

export type NamedTable = { id: string; name: string; object: SlideObject };

const textOf = (t: TextContent) => t.body.paragraphs.map((p) => p.runs.map((r) => r.text).join("")).join("\n").trim();

/** Таблицы слайда (и в группах) по порядку, с именами. */
export function namedSlideTables(objects: SlideObject[]): NamedTable[] {
  const out: NamedTable[] = [];
  const walk = (list: SlideObject[]) => {
    for (const o of list) {
      if (o.content.type === "table") {
        const title = o.title ? textOf(o.title.text) : "";
        out.push({ id: o.id, name: title || `Таблица ${out.length + 1}`, object: o });
      } else if (o.content.type === "group") walk(o.content.objects);
    }
  };
  walk(objects);
  const own = new Set(out.map((t) => t.name.toLowerCase()));
  const used = new Set<string>();
  for (const t of out) {
    if (used.has(t.name.toLowerCase())) {
      // Всегда находит: номеров сколько угодно, а занятых имён — не больше числа таблиц.
      let n = 2;
      while (used.has(`${t.name} ${n}`.toLowerCase()) || own.has(`${t.name} ${n}`.toLowerCase())) n += 1;
      t.name = `${t.name} ${n}`;
    }
    used.add(t.name.toLowerCase());
  }
  return out;
}
