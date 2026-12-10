import { describe, expect, test } from "vitest";

import { NOTES_HEIGHT_DEFAULT, NOTES_HEIGHT_MIN, dragNotesHeight, notesBodyOf, notesHeightOf, notesMarks, setNotesCommand } from "./notesPane";

describe("панель заметок докладчика под слайдом", () => {
  test("высота из документа, без неё — исходная", () => {
    expect(notesHeightOf(undefined)).toBe(NOTES_HEIGHT_DEFAULT);
    expect(notesHeightOf({ navigatorHidden: false, notesShown: true, notesHeight: 210 })).toBe(210);
  });

  test("край тянут вверх — панель выше, вниз — ниже, но не меньше наименьшей и не выше места над ней", () => {
    expect(dragNotesHeight(150, -40, 600)).toBe(190);
    expect(dragNotesHeight(150, 500, 600)).toBe(NOTES_HEIGHT_MIN);
    expect(dragNotesHeight(150, -1000, 600)).toBeLessThan(600);
  });
});

describe("найденное в заметках", () => {
  const m = (slide: string, start: number, len: number, kind: "notes" | "body" = "notes") => ({ slide, place: { kind }, start, len }) as const;

  test("текст режется на куски, совпадения этого слайда отмечены, текущее — отдельно", () => {
    const found = { matches: [m("s1", 0, 3), m("s1", 8, 3, "body"), m("s2", 4, 3), m("s1", 7, 3)], current: 3 };
    expect(notesMarks("abc de abc!", "s1", found)).toEqual([
      { text: "abc", mark: "found" },
      { text: " de ", mark: null },
      { text: "abc", mark: "current" },
      { text: "!", mark: null },
    ]);
  });

  test("без найденного — весь текст одним куском", () => {
    expect(notesMarks("abc", "s1", null)).toEqual([{ text: "abc", mark: null }]);
  });
});

describe("заметки с оформлением", () => {
  const bold = { paragraphs: [{ runs: [{ text: "Сказать ", style: {} }, { text: "главное", style: { bold: true } }], style: {}, level: 0 }, { runs: [{ text: "дальше", style: {} }], style: {}, level: 0 }] };

  test("простой текст заметок — абзац на строку", () => {
    expect(notesBodyOf({ notes: "раз\nдва" }).paragraphs.map((p) => p.runs[0].text)).toEqual(["раз", "два"]);
    expect(notesBodyOf(undefined).paragraphs).toHaveLength(1);
  });

  test("оформленные заметки берутся как есть", () => {
    expect(notesBodyOf({ notes: "Сказать главное\nдальше", notesBody: bold })).toBe(bold);
  });

  test("команда пишет и простой текст, и куски", () => {
    expect(setNotesCommand("s1", bold)).toEqual({ type: "setNotes", slide: "s1", notes: "Сказать главное\nдальше", body: bold });
  });
});
