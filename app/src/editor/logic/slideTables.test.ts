// Имена таблиц слайда — те же, что в ядре: общие случаи в fixtures/slideTableNamesCases.json.
import { describe, expect, it } from "vitest";
import type { SlideObject } from "../../bindings/SlideObject";
import { namedSlideTables } from "./slideTables";
import { newTable } from "./table";
import slideTableNamesCases from "./fixtures/slideTableNamesCases.json";

const tableObject = (id: string, title?: string): SlideObject =>
  ({
    id,
    frame: { x: 0, y: 0, width: 200, height: 120, rotation: 0 },
    content: { type: "table", ...newTable(2, 2, { columnWidth: 100, rowHeight: 40 }) },
    ...(title === undefined ? {} : { title: { text: { body: { paragraphs: [{ runs: [{ text: title }] }] } } } }),
  }) as never;

const names = (objects: SlideObject[]) => namedSlideTables(objects).map((t) => t.name);

describe("имена таблиц слайда", () => {
  it("общие случаи из fixtures/slideTableNamesCases.json совпадают с ядром", () => {
    expect(slideTableNamesCases.cases.length).toBeGreaterThanOrEqual(8);
    for (const c of slideTableNamesCases.cases) {
      const objects = c.titles.map((t, i) => tableObject(String(i), t ?? undefined));
      expect(names(objects), c.name).toEqual(c.names);
    }
  });
});
