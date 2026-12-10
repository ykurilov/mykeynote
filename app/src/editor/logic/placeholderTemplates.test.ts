import { describe, expect, it } from "vitest";

import type { Layout } from "../../bindings/Layout";
import type { SlideObject } from "../../bindings/SlideObject";
import type { Theme } from "../../bindings/Theme";
import { plainText } from "./objects";
import { placeholderTemplate, promptLayout } from "./placeholderTemplates";
import { testTheme } from "./testTheme";

const obj = (id: string, placeholder: SlideObject["placeholder"], text: string): SlideObject => ({
  id,
  frame: { x: 0, y: 0, width: 100, height: 50, rotation: 0 },
  opacity: 1,
  locked: false,
  flipHorizontal: false,
  flipVertical: false,
  lockAspect: false,
  placeholder,
  content: { type: "text", text: plainText("title", text), fill: { type: "none" } },
});

const blank: Layout = { id: "blank", name: "Пустой", objects: [] };
const blankHidden: Layout = { id: "blank", name: "Пустой", objects: [], hiddenPlaceholders: [obj("ht", "title", "Заголовок слайда")] };
const titleBody: Layout = { id: "title-body", name: "Заголовок и пункты", objects: [obj("t", "title", "Заголовок слайда"), obj("b", "body", "Пункты")] };
const photo: Layout = { id: "photo", name: "Фото", objects: [obj("m", "media", "")] };
const theme = { ...testTheme, layouts: [photo, titleBody, blank] } as Theme;

describe("образцы заголовка и текста для макетов без них, как скрытые заполнители Keynote", () => {
  it("на «Пустом» заголовок и текст берутся из «Заголовка и пунктов»", () => {
    expect(placeholderTemplate(theme, blank, "title")?.id).toBe("t");
    expect(placeholderTemplate(theme, blank, "body")?.id).toBe("b");
  });
  it("скрытый заполнитель макета важнее одолженного", () => {
    expect(placeholderTemplate(theme, blankHidden, "title")?.id).toBe("ht");
    expect(placeholderTemplate(theme, blankHidden, "body")?.id).toBe("b");
    expect(promptLayout(theme, blankHidden)?.objects.map((o) => o.id)).toEqual(["ht", "b"]);
  });
  it("свой заполнитель макета важнее", () => {
    expect(placeholderTemplate(theme, photo, "media")?.id).toBe("m");
  });
  it("картинку и номер слайда не одалживаем", () => {
    expect(placeholderTemplate(theme, blank, "media")).toBeUndefined();
    expect(placeholderTemplate(theme, blank, "slideNumber")).toBeUndefined();
  });
  it("макет для подсказок дополнен одолженными заголовком и текстом", () => {
    expect(promptLayout(theme, blank)?.objects.map((o) => o.id)).toEqual(["t", "b"]);
    expect(promptLayout(theme, titleBody)).toBe(titleBody);
  });
});

describe("скрытый подзаголовок, как у «Градиента» Keynote", () => {
  const halfHidden: Layout = {
    id: "title-bullets-photo",
    name: "Заголовок, пункты и фото",
    objects: [obj("t2", "title", "Заголовок слайда"), obj("b2", "body", "Пункты")],
    hiddenPlaceholders: [obj("hs", "subtitle", "Подзаголовок слайда")],
  };
  it("галочка «Подзаголовок» берёт скрытый образец макета", () => {
    expect(placeholderTemplate(theme, halfHidden, "subtitle")?.id).toBe("hs");
  });
  it("подзаголовок не одалживается у «Заголовка и пунктов»", () => {
    expect(placeholderTemplate(theme, blank, "subtitle")).toBeUndefined();
  });
  it("подсказка включённого подзаголовка ищется по скрытому образцу", () => {
    expect(promptLayout(theme, halfHidden)?.objects.map((o) => o.id)).toEqual(["t2", "b2", "hs"]);
  });
});
