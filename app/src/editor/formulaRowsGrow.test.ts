// Ввод в ячейку меняет результаты формул слайда: окно просит Rust дорастить их строки
// под показанное тем же шагом отмены, что и сам ввод.
import { expect, it, vi } from "vitest";

const { growFormulaRows } = vi.hoisted(() => ({ growFormulaRows: vi.fn(async (_doc: string, _slide: string | null, _key?: string) => true) }));
vi.mock("./editorApi", () => ({ editorApi: { measureCellText: async () => 10, growFormulaRows } }));
vi.mock("../core/api", async (load) => ({ ...(await load<object>()), core: new Proxy({}, { get: () => async () => {} }) }));

import type { Command } from "../bindings/Command";
import type { Slide } from "../bindings/Slide";
import { useDocument } from "../core/store";
import { commitCellText } from "./actions";
import { newTableObject, plainText } from "./logic/objects";

it("после ввода в ячейку строки формул слайда дорастают тем же шагом отмены", async () => {
  const table = newTableObject(2, 2, { width: 1920, height: 1080 });
  const order: string[] = [];
  const slide = { id: "s", objects: [table] } as unknown as Slide;
  growFormulaRows.mockImplementation(async () => (order.push("grow"), true));
  useDocument.setState({
    doc: "d",
    currentSlide: "s",
    presentation: { slides: [slide], slideSize: { width: 1920, height: 1080 } },
    execute: async (c: Command) => void order.push(c.type),
  } as never);
  await commitCellText(table.id, 0, 0, plainText("body", "=B1"), true);
  expect(order).toEqual(["updateObjects", "grow"]);
  expect(growFormulaRows).toHaveBeenCalledWith("d", "s", `cell:${table.id}`);
});
