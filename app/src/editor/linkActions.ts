// «Формат › Добавить ссылку / Редактировать ссылку / Удалить ссылку» и окно ссылки, как в Keynote.
import type { ObjectLink } from "../bindings/ObjectLink";
import { selectedObjects, updateObjects } from "./actions";
import { useEditor } from "./editorState";
import { linkable, NEW_LINK } from "./logic/objectLinks";

const freeIds = () => linkable(selectedObjects()).map((o) => o.id);

/** «Добавить ссылку ›» (⌘K — «Слайд»): всем выбранным без ссылки — новая ссылка, затем окно ссылки у первого. */
export async function addLink(link: ObjectLink = NEW_LINK): Promise<void> {
  const free = linkable(selectedObjects());
  if (!free.length) return;
  const bare = free.filter((o) => !o.link).map((o) => o.id);
  if (bare.length) await updateObjects((o) => ({ ...o, link }), { ids: bare, label: "Добавление ссылки" });
  useEditor.setState({ linkPopover: free[0].id });
}

/** «Редактировать ссылку» и щелчок по значку: окно у первого объекта со ссылкой. */
export function editLink(id?: string): void {
  const target = id ?? linkable(selectedObjects()).find((o) => o.link)?.id;
  if (target) useEditor.setState({ linkPopover: target });
}

/**
 * Новая ссылка у всех выбранных (из окна ссылки). `anchor` — объект окна: если выделение
 * успело уйти с него (поле окна отдаёт правку при уходе фокуса), ссылка меняется только у него.
 */
export function setLinks(link: ObjectLink, anchor?: string): Promise<void> {
  const ids = freeIds();
  return updateObjects((o) => ({ ...o, link }), { ids: !anchor || ids.includes(anchor) ? ids : [anchor], label: "Изменение ссылки" });
}

/** «Удалить ссылку» и кнопка «Удалить» в окне. */
export async function removeLinks(): Promise<void> {
  const ids = linkable(selectedObjects()).filter((o) => o.link).map((o) => o.id);
  useEditor.setState({ linkPopover: null });
  if (ids.length) await updateObjects(({ link: _, ...o }) => o, { ids, label: "Удаление ссылки" });
}
