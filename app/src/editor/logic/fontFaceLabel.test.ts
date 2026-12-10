import { expect, it } from "vitest";

import { fontFaceLabel } from "./fontFaceLabel";

it("начертания по-русски, незнакомые — как есть", () => {
  expect(["Regular", "Bold", "Italic", "Bold Italic", "Light Italic", "Condensed"].map(fontFaceLabel)).toEqual(["Обычный", "Жирный", "Курсив", "Жирный курсив", "Светлый курсив", "Condensed"]);
});
