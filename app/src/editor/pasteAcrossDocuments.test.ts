// Вставка слайдов и объектов из другого документа: медиа идут через буфер ядра,
// неудачная вставка не уводит окно на несуществующий слайд.
import { beforeEach, describe, expect, it, vi } from "vitest";

const copied = vi.fn();
const pictured = vi.fn();
const pasted = { revision: 1, createdSlides: ["n1", "n2"], createdObjects: [] };
vi.mock("./editorApi", () => ({ editorApi: { measureText: async () => 40 } }));
vi.mock("../core/api", async (load) => ({
  ...(await load<object>()),
  core: new Proxy(
    {},
    { get: (_, name) => (name === "copyClipboardMedia" ? async (...a: unknown[]) => copied(...a) : name === "clipboardAddPicture" ? async (...a: unknown[]) => pictured(...a) : name === "executePaste" ? async () => pasted : async () => {}) },
  ),
}));

import type { Command } from "../bindings/Command";
import type { MediaInfo } from "../bindings/MediaInfo";
import type { Slide } from "../bindings/Slide";
import { useDocument } from "../core/store";
import { copySelection, cutSelection, pasteText } from "./actions";
import { useEditor } from "./editorState";
import { newImageObject, pastedTextBox } from "./logic/objects";
import { CLIPBOARD_MIME } from "./logic/clipboard";

const realExecutePaste = useDocument.getState().executePaste;

const media = { id: "media-1", mime: "image/png", pixelSize: [100, 100], byteLen: 10 } as unknown as MediaInfo;
const picture = newImageObject(media, { width: 1920, height: 1080 });
const slide = { id: "s", layout: "blank", objects: [picture], builds: [] } as unknown as Slide;

function open(result: (c: Command) => unknown) {
  const sent: Command[] = [];
  const run = async (c: Command) => (sent.push(c), result(c));
  useDocument.setState({
    doc: "d",
    currentSlide: "s",
    layoutMode: false,
    presentation: { slides: [slide], slideSize: { width: 1920, height: 1080 } },
    execute: run,
    executePaste: run,
  } as never);
  return sent;
}

describe("вставка из другого документа", () => {
  beforeEach(() => {
    copied.mockClear();
    useEditor.setState({ selectedSlides: ["s"], selectedObjects: [], focus: "navigator" });
  });

  it("копирование слайдов отдаёт ядру их медиа", () => {
    open(() => null);
    expect(copySelection()).toBe(true);
    expect(copied).toHaveBeenCalledWith("d", [slide], []);
  });

  it("неудачная вставка слайдов оставляет текущий слайд и выбор", async () => {
    const sent = open(() => null);
    copySelection();
    await pasteText(null);
    expect(sent.map((c) => c.type)).toEqual(["batch"]);
    expect(useDocument.getState().currentSlide).toBe("s");
    expect(useEditor.getState().selectedSlides).toEqual(["s"]);
  });

  it("вставка объектов идёт вставкой из буфера и отдаёт ядру их медиа", async () => {
    useEditor.setState({ focus: "canvas", selectedObjects: [picture.id] });
    const sent: string[] = [];
    useDocument.setState({
      doc: "d",
      currentSlide: "s",
      layoutMode: false,
      presentation: { slides: [slide], slideSize: { width: 1920, height: 1080 } },
      execute: async () => (sent.push("execute"), null),
      executePaste: async () => (sent.push("paste"), null),
    } as never);
    copySelection();
    expect(copied).toHaveBeenCalledWith("d", [], [picture]);
    await pasteText(null);
    expect(sent).toEqual(["paste"]);
  });

  it("вставка слайдов запоминает, куда вернуться после её отмены", async () => {
    useDocument.setState({ doc: "d", currentSlide: "s", layoutMode: false, pasteReturn: null } as never);
    await realExecutePaste({ type: "batch", label: "вставку", commands: [] });
    expect(useDocument.getState().pasteReturn).toEqual({ slides: ["n1", "n2"], to: "s" });
  });
});

// Другие приложения (TextEdit, Keynote) видят только обычный текст: служебная строка вставки
// живёт в своём типе буфера, обычным текстом — только то, что положил бы Keynote.
describe("буфер для других приложений", () => {
  const board = () => {
    const data = new Map<string, string>();
    return { data, transfer: { setData: (type: string, value: string) => data.set(type, value) } as unknown as DataTransfer };
  };
  const words = pastedTextBox({ width: 1920, height: 1080 }, "Привет");
  const textSlide = { ...slide, objects: [picture, words] } as unknown as Slide;

  it("слайд: только свой тип, обычного текста нет", () => {
    open(() => null);
    const { data, transfer } = board();
    expect(copySelection(transfer)).toBe(true);
    expect([...data.keys()]).toEqual([CLIPBOARD_MIME]);
  });

  it("картинка: только свой тип, обычного текста нет", () => {
    open(() => null);
    useEditor.setState({ focus: "canvas", selectedObjects: [picture.id] });
    const { data, transfer } = board();
    copySelection(transfer);
    expect([...data.keys()]).toEqual([CLIPBOARD_MIME]);
  });

  it("картинка в буфер, как у Keynote: слайд — целиком, объекты — только они", async () => {
    open(() => null);
    await new Promise((r) => setTimeout(r, 0)); // картинки прошлых копирований
    pictured.mockClear();
    useEditor.setState({ focus: "navigator", selectedSlides: ["s"], selectedObjects: [] });
    copySelection(board().transfer);
    useEditor.setState({ focus: "canvas", selectedObjects: [picture.id] });
    copySelection(board().transfer);
    await new Promise((r) => setTimeout(r, 0));
    expect(pictured.mock.calls).toEqual([["d", "s", []], ["d", "s", [picture.id]]]);
  });

  it("«Вырезать» удаляет только после того, как ядро сняло копию для картинки", async () => {
    const sent = open(() => null);
    let snapshotTaken!: () => void;
    pictured.mockImplementationOnce(() => new Promise<void>((r) => (snapshotTaken = r)));
    useEditor.setState({ focus: "canvas", selectedObjects: [picture.id] });
    const cut = cutSelection(board().transfer);
    await new Promise((r) => setTimeout(r, 0));
    expect(sent).toEqual([]);
    snapshotTaken();
    await cut;
    expect(sent.length).toBeGreaterThan(0);
  });

  it("текстовый блок: обычным текстом — его текст", () => {
    open(() => null);
    useDocument.setState({ presentation: { slides: [textSlide], slideSize: { width: 1920, height: 1080 } } } as never);
    useEditor.setState({ focus: "canvas", selectedObjects: [words.id] });
    const { data, transfer } = board();
    copySelection(transfer);
    expect(data.get("text/plain")).toBe("Привет");
    expect(data.has(CLIPBOARD_MIME)).toBe(true);
  });
});

