import { describe, expect, test } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { choiceLink, goToTarget, kindLink, LINK_KINDS, linkable, linkedNumber, linkKind, NEW_LINK, shownLink, SLIDE_CHOICES } from "./objectLinks";

const ids = ["a", "b", "c"];
const obj = (id: string, extra: Partial<SlideObject> = {}) => ({ id, locked: false, ...extra }) as SlideObject;

describe("ссылки на объектах, как в Keynote", () => {
  test("новая ссылка — «Следующий слайд»; переключатели по порядку окна Keynote", () => {
    expect(NEW_LINK).toEqual({ type: "nextSlide" });
    expect(SLIDE_CHOICES.map((c) => c.label)).toEqual(["Следующий слайд", "Предыдущий слайд", "Первый слайд", "Последний слайд", "Последний просмотренный слайд", "Слайд"]);
  });

  test("«Слайд» с номером: номер зажат в пределах документа, удалённый слайд без номера", () => {
    expect(choiceLink("slide", ids, 2)).toEqual({ type: "slide", slide: "b" });
    expect(choiceLink("slide", ids, 9)).toEqual({ type: "slide", slide: "c" });
    expect(choiceLink("slide", ids, 0)).toEqual({ type: "slide", slide: "a" });
    expect(choiceLink("firstSlide", ids, 2)).toEqual({ type: "firstSlide" });
    expect(linkedNumber({ type: "slide", slide: "c" }, ids)).toBe(3);
    expect(linkedNumber({ type: "slide", slide: "zz" }, ids)).toBeNull();
    expect(linkedNumber({ type: "nextSlide" }, ids)).toBeNull();
  });

  test("«Ссылка на:» переключает вид, тот же вид ссылку не трогает", () => {
    const toB = { type: "slide", slide: "b" } as const;
    expect(kindLink("slide", toB)).toBe(toB);
    expect(kindLink("endShow", toB)).toEqual({ type: "endShow" });
    expect(kindLink("slide", { type: "endShow" })).toEqual(NEW_LINK);
    expect(linkKind({ type: "endShow" })).toBe("endShow");
    expect(linkKind({ type: "lastViewedSlide" })).toBe("slide");
  });

  test("срез 2: «Ссылка на:» — Слайд, Веб‑страницу, E‑mail, Телефон, Завершение слайд‑шоу; новая — с пустыми полями", () => {
    expect(LINK_KINDS.map((k) => k.label)).toEqual(["Слайд", "Веб‑страницу", "E‑mail", "Телефон", "Завершение слайд‑шоу"]);
    const toB = { type: "slide", slide: "b" } as const;
    expect(kindLink("webPage", toB)).toEqual({ type: "webPage", url: "" });
    expect(kindLink("email", toB)).toEqual({ type: "email", to: "", subject: "" });
    expect(kindLink("phone", toB)).toEqual({ type: "phone", number: "" });
    const web = { type: "webPage", url: "a.ru" } as const;
    expect(kindLink("webPage", web)).toBe(web);
    expect(linkKind(web)).toBe("webPage");
    expect(linkKind({ type: "email", to: "", subject: "" })).toBe("email");
    expect(linkKind({ type: "phone", number: "" })).toBe("phone");
    expect(goToTarget(web, ids, 0)).toBeNull();
  });

  test("ссылку ставят незакреплённым; окно показывает ссылку первого объекта со ссылкой", () => {
    expect(linkable([obj("x"), obj("y", { locked: true })]).map((o) => o.id)).toEqual(["x"]);
    expect(shownLink([obj("x"), obj("y", { link: { type: "lastSlide" } })])).toEqual({ type: "lastSlide" });
    expect(shownLink([obj("x")])).toBeUndefined();
  });

  test("«Перейти к слайду» из окна ссылки", () => {
    expect(goToTarget({ type: "nextSlide" }, ids, 1)).toBe(2);
    expect(goToTarget({ type: "nextSlide" }, ids, 2)).toBeNull();
    expect(goToTarget({ type: "previousSlide" }, ids, 0)).toBeNull();
    expect(goToTarget({ type: "lastSlide" }, ids, 0)).toBe(2);
    expect(goToTarget({ type: "slide", slide: "b" }, ids, 0)).toBe(1);
    expect(goToTarget({ type: "lastViewedSlide" }, ids, 0)).toBeNull();
  });
});
