import { describe, expect, it } from "vitest";

import type { Layout } from "../../bindings/Layout";
import type { SlideObject } from "../../bindings/SlideObject";
import { listDropIndex, matchesObjectFilter, objectListName, objectListRows } from "./objectList";

const base = { frame: { x: 0, y: 0, width: 10, height: 10, rotation: 0 }, opacity: 1, locked: false, flipHorizontal: false, flipVertical: false, lockAspect: false } as const;
const para = (text: string) => ({ runs: [{ text }] });
const text = (id: string, t: string, extra: Partial<SlideObject> = {}): SlideObject =>
  ({ ...base, id, content: { type: "text", text: { body: { paragraphs: t.split("\n").map(para) } } }, ...extra }) as unknown as SlideObject;
const shape = (id: string, geometry: object = { type: "rectangle" }, inner?: string): SlideObject =>
  ({ ...base, id, content: { type: "shape", geometry, fill: { type: "none" }, ...(inner ? { text: { body: { paragraphs: [para(inner)] } } } : {}) } }) as unknown as SlideObject;
const image = (id: string, fileName?: string): SlideObject => ({ ...base, id, content: { type: "image", media: "m", description: "", fileName } }) as unknown as SlideObject;
const group = (id: string, objects: SlideObject[]): SlideObject => ({ ...base, id, content: { type: "group", objects } }) as unknown as SlideObject;

describe("objectListName", () => {
  it("своё имя объекта главнее всего", () => {
    expect(objectListName(text("a", "Привет", { name: "Логотип" }))).toBe("Логотип");
  });
  it("текст и фигура с текстом — первой строкой текста", () => {
    expect(objectListName(text("a", "Итоги года\nвторая"))).toBe("Итоги года");
    expect(objectListName(shape("b", { type: "ellipse" }, "Внутри"))).toBe("Внутри");
  });
  it("без текста — по виду объекта", () => {
    expect(objectListName(text("a", ""))).toBe("Текст");
    expect(objectListName(shape("b"))).toBe("Фигура");
    expect(objectListName(shape("c", { type: "line", arrowStart: false, arrowEnd: true }))).toBe("Линия");
    expect(objectListName(image("d"))).toBe("Изображение");
    expect(objectListName(group("g", []))).toBe("Группа");
  });
  it("изображение, фильм и аудио с файлом — именем файла, без него — видом", () => {
    expect(objectListName(image("d", "фото.jpg"))).toBe("фото.jpg");
    const video = { ...base, id: "v", content: { type: "video", media: "m", fileName: "demo.mp4" } } as unknown as SlideObject;
    const videoNoName = { ...base, id: "v2", content: { type: "video", media: "m" } } as unknown as SlideObject;
    const audio = { ...base, id: "au", content: { type: "audio", media: "m", fileName: "voice.m4a" } } as unknown as SlideObject;
    const audioNoName = { ...base, id: "au2", content: { type: "audio", media: "m" } } as unknown as SlideObject;
    expect(objectListName(video)).toBe("demo.mp4");
    expect(objectListName(videoNoName)).toBe("Фильм");
    expect(objectListName(audio)).toBe("voice.m4a");
    expect(objectListName(audioNoName)).toBe("Аудио");
  });
});

describe("objectListRows", () => {
  const objects = [text("back", "Задний"), group("g", [shape("g1"), image("g2")]), shape("front")];

  it("верхний объект первым, группа свёрнута", () => {
    expect(objectListRows(objects, new Set()).map((r) => [r.id, r.depth])).toEqual([
      ["front", 0],
      ["g", 0],
      ["back", 0],
    ]);
    expect(objectListRows(objects, new Set()).find((r) => r.id === "g")).toMatchObject({ group: true, expanded: false });
  });

  it("раскрытая группа показывает свои объекты под собой, тоже сверху вниз", () => {
    expect(objectListRows(objects, new Set(["g"])).map((r) => [r.id, r.depth])).toEqual([
      ["front", 0],
      ["g", 0],
      ["g2", 1],
      ["g1", 1],
      ["back", 0],
    ]);
  });
});

describe("matchesObjectFilter", () => {
  it("ищет по имени без учёта регистра", () => {
    expect(matchesObjectFilter(text("a", "Итоги года"), "итоги")).toBe(true);
    expect(matchesObjectFilter(shape("b"), "итоги")).toBe(false);
    expect(matchesObjectFilter(shape("b"), "")).toBe(true);
  });
  it("группа подходит, если подходит её объект", () => {
    expect(matchesObjectFilter(group("g", [text("a", "Итоги")]), "итоги")).toBe(true);
  });
});

describe("listDropIndex", () => {
  // Список сверху вниз: c (верхний), b, a (нижний); в документе слои снизу вверх: a, b, c.
  const rows = ["c", "b", "a"];
  it("нижний объект, брошенный в самый верх, становится верхним", () => {
    expect(listDropIndex(rows, new Set(["a"]), 0)).toBe(2); // остальные снизу вверх: b, c → после обоих
  });
  it("верхний объект, брошенный в самый низ, становится нижним", () => {
    expect(listDropIndex(rows, new Set(["c"]), 3)).toBe(0);
  });
  it("между b и a", () => {
    expect(listDropIndex(rows, new Set(["c"]), 2)).toBe(1); // остальные a, b → c между ними
  });
});

describe("заполнители, как в Keynote", () => {
  const layout = { objects: [text("lt", "Заголовок презентации", { placeholder: "title" })] } as unknown as Layout;
  it("пустой заполнитель — подсказкой макета, серым курсивом", () => {
    const rows = objectListRows([text("t", "", { placeholder: "title" })], new Set(), "", layout);
    expect(rows[0]).toMatchObject({ name: "Заголовок презентации", prompt: true });
  });
  it("заполнитель с подсказкой макета — тоже подсказка", () => {
    expect(objectListRows([text("t", "Заголовок презентации", { placeholder: "title" })], new Set(), "", layout)[0].prompt).toBe(true);
  });
  it("заполнитель со своим текстом — обычная строка", () => {
    expect(objectListRows([text("t", "Итоги", { placeholder: "title" })], new Set(), "", layout)[0]).toMatchObject({ name: "Итоги", prompt: false });
  });
});
