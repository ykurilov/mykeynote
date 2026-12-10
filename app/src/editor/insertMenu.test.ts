import { beforeEach, describe, expect, test, vi } from "vitest";

const a = vi.hoisted(() => ({
  insertChart: vi.fn(),
  insertConnectionLine: vi.fn(),
  insertDoubleArrowLine: vi.fn(),
  insertShape: vi.fn(),
  insertTable: vi.fn(),
  insertTextBox: vi.fn(),
}));
const media = vi.hoisted(() => ({ insertAnyMediaFromDialog: vi.fn(), insertLiveVideo: vi.fn(), openRecordAudio: vi.fn(), openWebVideoModal: vi.fn() }));
const cells = vi.hoisted(() => ({ startCellFormula: vi.fn() }));
const quick = vi.hoisted(() => ({ insertQuickFormula: vi.fn(), QUICK_FORMULAS: ["sum", "average", "min", "max", "count", "product"] }));
const comments = vi.hoisted(() => ({ addComment: vi.fn() }));
const pen = vi.hoisted(() => ({ startPenDrawing: vi.fn() }));
const editing = vi.hoisted(() => ({ textEditing: { insertLineBreak: vi.fn() } }));
vi.mock("./actions", () => a);
vi.mock("./mediaActions", () => media);
vi.mock("./cellActions", () => cells);
vi.mock("./quickFormula", () => quick);
vi.mock("./commentActions", () => comments);
vi.mock("./penActions", () => pen);
vi.mock("./ui/textEditing", () => editing);
vi.mock("./editorState", () => ({ useEditor: { getState: () => ({ editing: null }) } }));

import { type MenuId, runMenuAction } from "../core/menu";
import { registerInsertMenu } from "./insertMenu";

beforeEach(() => {
  vi.clearAllMocks();
  registerInsertMenu();
});

describe("меню «Вставить» вызывает те же действия, что Keynote", () => {
  test.each([
    ["insert.lineBreak", () => editing.textEditing.insertLineBreak],
    ["insert.text", () => a.insertTextBox],
    ["insert.comment", () => comments.addComment],
    ["insert.webVideo", () => media.openWebVideoModal],
    ["insert.liveVideo", () => media.insertLiveVideo],
    ["insert.recordAudio", () => media.openRecordAudio],
    ["insert.formula.edit", () => cells.startCellFormula],
    ["insert.choose", () => media.insertAnyMediaFromDialog],
    ["insert.pen", () => pen.startPenDrawing],
    ["insert.connectionCurve", () => a.insertConnectionLine],
  ] as const)("%s", (id, fn) => {
    runMenuAction(id as MenuId);
    expect(fn()).toHaveBeenCalledOnce();
  });

  test("подменю передают вид", () => {
    runMenuAction("insert.table.plain");
    expect(a.insertTable).toHaveBeenCalledWith(undefined, "plain");
    runMenuAction("insert.chart.donut");
    expect(a.insertChart).toHaveBeenCalledWith("donut");
    runMenuAction("insert.shape.star");
    expect(a.insertShape).toHaveBeenCalledWith("star");
    runMenuAction("insert.formula.product");
    expect(quick.insertQuickFormula).toHaveBeenCalledWith("product");
  });
});
