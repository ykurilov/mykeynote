// Ссылки на объектах («Формат › Добавить ссылку»): куда ведёт щелчок по объекту в показе.
import type { ObjectLink } from "../../bindings/ObjectLink";
import type { SlideObject } from "../../bindings/SlideObject";

/** Новая ссылка, как у Keynote: «Следующий слайд». */
export const NEW_LINK: ObjectLink = { type: "nextSlide" };

/** Пункты всплывающего меню «Ссылка на:» в окне ссылки, по порядку Keynote. */
export type LinkKind = "slide" | "webPage" | "email" | "phone" | "endShow";
export const LINK_KINDS: { kind: LinkKind; label: string }[] = [
  { kind: "slide", label: "Слайд" },
  { kind: "webPage", label: "Веб‑страницу" },
  { kind: "email", label: "E‑mail" },
  { kind: "phone", label: "Телефон" },
  { kind: "endShow", label: "Завершение слайд‑шоу" },
];

/** Переключатели окна ссылки на слайд, по порядку Keynote. */
export type SlideChoice = Exclude<ObjectLink["type"], "endShow" | "webPage" | "email" | "phone">;
export const SLIDE_CHOICES: { choice: SlideChoice; label: string }[] = [
  { choice: "nextSlide", label: "Следующий слайд" },
  { choice: "previousSlide", label: "Предыдущий слайд" },
  { choice: "firstSlide", label: "Первый слайд" },
  { choice: "lastSlide", label: "Последний слайд" },
  { choice: "lastViewedSlide", label: "Последний просмотренный слайд" },
  { choice: "slide", label: "Слайд" },
];

export const linkKind = (link: ObjectLink): LinkKind =>
  link.type === "endShow" || link.type === "webPage" || link.type === "email" || link.type === "phone" ? link.type : "slide";

/** Новая ссылка вида `kind`: у веба, e‑mail и телефона поля пустые, как в окне Keynote. */
export function newLink(kind: LinkKind): ObjectLink {
  switch (kind) {
    case "slide":
      return NEW_LINK;
    case "webPage":
      return { type: "webPage", url: "" };
    case "email":
      return { type: "email", to: "", subject: "" };
    case "phone":
      return { type: "phone", number: "" };
    case "endShow":
      return { type: "endShow" };
  }
}

/** Объекты, которым можно поставить ссылку: незакреплённые. */
export const linkable = (objects: SlideObject[]) => objects.filter((o) => !o.locked);

/** Ссылка, которую показывает окно: у первого объекта со ссылкой. */
export const shownLink = (objects: SlideObject[]): ObjectLink | undefined => objects.find((o) => o.link)?.link;

/** Номер слайда (с 1) у ссылки на конкретный слайд; удалённый слайд — `null`. */
export function linkedNumber(link: ObjectLink, slideIds: string[]): number | null {
  if (link.type !== "slide") return null;
  const i = slideIds.indexOf(link.slide);
  return i < 0 ? null : i + 1;
}

/** Ссылка по выбору переключателя; «Слайд» — номер `n` (с 1), зажатый в пределах документа. */
export function choiceLink(choice: SlideChoice, slideIds: string[], n: number): ObjectLink {
  if (choice !== "slide") return { type: choice };
  const i = Math.min(Math.max(Math.round(n) - 1, 0), slideIds.length - 1);
  return { type: "slide", slide: slideIds[i] };
}

/** Ссылка по пункту «Ссылка на:»: тот же вид оставляет ссылку как есть. */
export function kindLink(kind: LinkKind, current: ObjectLink): ObjectLink {
  return linkKind(current) === kind ? current : newLink(kind);
}

/** Слайд, куда ведёт «Перейти к слайду» в окне ссылки (индекс), или `null`. */
export function goToTarget(link: ObjectLink, slideIds: string[], current: number): number | null {
  const last = slideIds.length - 1;
  switch (link.type) {
    case "nextSlide":
      return current < last ? current + 1 : null;
    case "previousSlide":
      return current > 0 ? current - 1 : null;
    case "firstSlide":
      return last >= 0 ? 0 : null;
    case "lastSlide":
      return last >= 0 ? last : null;
    case "slide": {
      const i = slideIds.indexOf(link.slide);
      return i < 0 ? null : i;
    }
    default:
      return null;
  }
}
