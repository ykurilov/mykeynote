import { describe, expect, it } from "vitest";

import type { Build } from "../../bindings/Build";
import type { SlideObject } from "../../bindings/SlideObject";
import {
  addGalleryImages,
  createGalleryObject,
  deleteBuildRow,
  galleryRowOfShownFrame,
  galleryOf,
  moveGalleryImage,
  removeGalleryImage,
  reorderGalleryBuild,
  setGalleryCaptionMode,
  setGalleryCurrent,
  setGalleryImageDescription,
  setGalleryTransition,
  stepGallery,
  syncGalleryBuilds,
} from "./gallery";

const img = (media: string, fileName?: string) => ({ media, fileName });

function withThree(): SlideObject {
  return addGalleryImages(createGalleryObject({ width: 1920, height: 1080 }), [img("a", "a.png"), img("b", "b.png"), img("c", "c.png")]);
}

describe("галерея изображений", () => {
  it("новая галерея — как у Keynote 14.5: рамка 1731×609 по центру, «Подпись» включена, по центру и 24 пт", () => {
    const o = createGalleryObject({ width: 1920, height: 1080 });
    expect(o.frame).toMatchObject({ x: 94.5, y: 215, width: 1731, height: 609 });
    expect(o.content.type).toBe("gallery");
    expect(o.caption?.paragraphStyle.align).toBe("center");
    expect(o.caption?.charStyle.fontSize).toBe(24);
    expect(galleryOf(o)).toMatchObject({ images: [], current: 0, captionPerImage: true });
    // Нетронутая заготовка: пустой текст, «Подпись» ядро рисует только в редакторе.
    expect(o.caption?.body.paragraphs.flatMap((p) => p.runs.map((r) => r.text)).join("")).toBe("");
  });

  it("добавленные кадры встают в конец, видимым становится последний", () => {
    const o = withThree();
    expect(galleryOf(o)!.images.map((i) => i.fileName)).toEqual(["a.png", "b.png", "c.png"]);
    expect(galleryOf(o)!.current).toBe(2);
  });

  it("стрелки листают в пределах списка", () => {
    let o = setGalleryCurrent(withThree(), 0);
    o = stepGallery(o, -1);
    expect(galleryOf(o)!.current).toBe(0);
    o = stepGallery(stepGallery(o, 1), 1);
    expect(galleryOf(o)!.current).toBe(2);
    expect(galleryOf(stepGallery(o, 1))!.current).toBe(2);
  });

  it("убрать кадр: видимый сдвигается к соседу; перестановка оставляет видимым тот же кадр", () => {
    let o = setGalleryCurrent(withThree(), 2);
    o = removeGalleryImage(o, 2);
    expect(galleryOf(o)!.images.map((i) => i.media)).toEqual(["a", "b"]);
    expect(galleryOf(o)!.current).toBe(1);
    o = setGalleryCurrent(withThree(), 0);
    o = moveGalleryImage(o, 0, 2);
    expect(galleryOf(o)!.images.map((i) => i.media)).toEqual(["b", "c", "a"]);
    expect(galleryOf(o)!.current).toBe(2);
  });

  it("описание кадра и режим подписи", () => {
    let o = setGalleryImageDescription(withThree(), 1, "Лес");
    expect(galleryOf(o)!.images[1].description).toBe("Лес");
    o = setGalleryCaptionMode(o, false);
    expect(galleryOf(o)!.captionPerImage).toBe(false);
  });

  it("каждая смена кадра галереи — отдельная сборка: переставляется поштучно, «Нет» убирает все", () => {
    const o = setGalleryTransition(withThree(), { type: "dissolve", durationMs: 500 });
    const other: Build = {
      id: "b-other",
      object: "shape-1",
      phase: "in",
      effect: { type: "dissolve" },
      trigger: { type: "onClick" },
      durationMs: 1000,
      delivery: "allAtOnce",
    };
    const synced = syncGalleryBuilds([other], o, { type: "dissolve", durationMs: 500 })!;
    expect(synced).toHaveLength(3);
    expect(synced[1]).toMatchObject({ object: o.id, phase: "action", effect: { type: "dissolve" }, durationMs: 500 });
    expect(synced[2]).toMatchObject({ object: o.id, phase: "action", effect: { type: "dissolve" }, durationMs: 500 });
    expect(synced[1].id).not.toBe(synced[2].id);

    // Переставляем 1-ю смену кадра перед фигурой: фигура оказывается МЕЖДУ двумя сменами кадров.
    const movedFirst = reorderGalleryBuild(synced, o, 0, synced[1].id);
    expect(movedFirst.map((b) => b.object)).toEqual([o.id, "shape-1", o.id]);
    expect(movedFirst[0].id).toBe(synced[1].id);
    expect(movedFirst[2].id).toBe(synced[2].id);

    // Из старого файла без явных сборок галереи — материализует обе и сразу ставит первую на позицию 0.
    const fromLegacy = reorderGalleryBuild([other], o, 0);
    expect(fromLegacy.map((b) => b.object)).toEqual([o.id, "shape-1", o.id]);

    // Смена эффекта на «Нет» убирает все сборки галереи из списка, оставляя фигуру.
    const cleared = syncGalleryBuilds(movedFirst, o, { type: "none" })!;
    expect(cleared.map((b) => b.id)).toEqual(["b-other"]);
  });
});

describe("строки кадров галереи в окне «Порядок» (Keynote 14.5)", () => {
  const dissolve = { type: "dissolve" as const, durationMs: 500 };
  const shapeIn: Build = { id: "bs", object: "sh", phase: "in", effect: { type: "appear" }, trigger: { type: "onClick" }, durationMs: 0, delivery: "allAtOnce" };
  const setup = (current: number) => {
    const g = setGalleryCurrent(setGalleryTransition(withThree(), dissolve), current);
    const builds = [...syncGalleryBuilds([], g, dissolve)!, shapeIn];
    return { g, builds };
  };

  it("строка видимого кадра — смена с него на следующий; на последнем кадре строки нет", () => {
    const { g, builds } = setup(1);
    expect(galleryRowOfShownFrame(builds, g)?.id).toBe(builds[1].id);
    const last = setup(2);
    expect(galleryRowOfShownFrame(last.builds, last.g)).toBeNull();
  });

  it("удаление строки кадра убирает все строки галереи и ставит переход «Нет»", () => {
    const { g, builds } = setup(0);
    const r = deleteBuildRow({ id: "s", objects: [g], builds } as never, builds[0].id)!;
    expect(r.builds).toEqual([shapeIn]);
    expect(galleryOf(r.object!)!.transition).toEqual({ type: "none" });
  });

  it("удаление обычной строки убирает только её", () => {
    const { g, builds } = setup(0);
    const r = deleteBuildRow({ id: "s", objects: [g], builds } as never, "bs")!;
    expect(r.builds).toEqual(builds.slice(0, 2));
    expect(r.object).toBeUndefined();
  });
});
