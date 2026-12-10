import { describe, expect, it } from "vitest";

import type { BuildEffect } from "../bindings/BuildEffect";
import type { SlideObject } from "../core/types";
import { initialExport, imagesRequest } from "../interop/exportSheet/logic";
import type { DeckSource } from "./deckSource";
import { createCapturePage } from "./movieCapture";
import { makeDeck } from "./navigation";
import { build, shapeObject, slide, textObject } from "./testSlides";

const placed = (o: SlideObject): SlideObject => ({ ...o, frame: { x: 100, y: 200, width: 40, height: 20, rotation: 0 } });
const move = (x: number, y: number): BuildEffect => ({ type: "move", points: [{ x, y }], curved: false, alignToPath: false, acceleration: "none" });

describe("стадии сборок для агента", () => {
  it("окно съёмки отдаёт агенту те же стадии, что окно экспорта картинок: действия и затемнение", () => {
    const slides = [
      slide("s1", {
        objects: [placed(shapeObject("a")), textObject("t", ["один", "два"])],
        builds: [build("a"), build("a", { phase: "action", effect: move(400, 210), durationMs: 1000 }), build("t", { delivery: "byHighlightedParagraph" })],
      }),
      slide("plain", { objects: [shapeObject("b")] }),
    ];
    const source = { deck: makeDeck(slides), slideSize: { width: 1920, height: 1080 } } as unknown as DeckSource;
    const page = createCapturePage(source, {} as HTMLElement, { now: () => 0, advanceTo: async () => {} });

    const s = initialExport("images", { slideCount: 2 });
    const window = imagesRequest({ ...s, images: { ...s.images, eachBuildStage: true } }, slides).buildStages;
    const agent = page.stages();
    expect(agent).toEqual(window);
    // Есть и толчок, и приглушённый пункт: сравнение не пустое.
    expect(agent.s1.some((st) => st.poses.length > 0)).toBe(true);
    expect(agent.s1.some((st) => st.dimmed.length > 0)).toBe(true);
    expect(agent.plain).toBeUndefined();
  });
});
