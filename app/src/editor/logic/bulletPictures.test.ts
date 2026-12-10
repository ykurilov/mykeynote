import { describe, expect, it } from "vitest";

import { BULLET_GALLERY, bulletPictureSvg, bulletPictureUrl, samePicture } from "./bulletPictures";

describe("пункты‑картинки", () => {
  it("галерея в порядке Keynote, первая — чёрный квадрат", () => {
    expect(BULLET_GALLERY.map((p) => p.kind)).toEqual(["square", "squareWhite", "squareGray", "ring", "ringWhite", "diamond"]);
  });

  it("рисунок галереи — SVG в data:, своя картинка — из медиатеки документа", () => {
    expect(bulletPictureSvg({ kind: "ring" })).toContain('stroke-width="15"');
    expect(bulletPictureUrl({ kind: "diamond" }, null)).toMatch(/^data:image\/svg\+xml,/);
    expect(bulletPictureUrl({ kind: "custom", media: "m1" }, null)).toBe("");
    expect(bulletPictureUrl({ kind: "custom", media: "m1" }, "d1")).toContain("m1");
  });

  it("одна и та же картинка: вид, у своей — ещё и файл", () => {
    expect(samePicture({ kind: "ring" }, { kind: "ring" })).toBe(true);
    expect(samePicture({ kind: "custom", media: "a" }, { kind: "custom", media: "b" })).toBe(false);
  });
});
