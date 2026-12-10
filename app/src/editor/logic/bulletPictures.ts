// «Пункты‑картинки» Keynote: галерея своих рисунков (зеркало bullet_picture_nodes в
// crates/render/src/text.rs) и своя картинка из медиатеки документа.
import type { BulletPicture } from "../../bindings/BulletPicture";
import { mediaUrl } from "./mediaUrl";

/** Галерея в порядке окна «Пункты-картинки» (как BulletPicture::GALLERY). */
export const BULLET_GALLERY: BulletPicture[] = [
  { kind: "square" },
  { kind: "squareWhite" },
  { kind: "squareGray" },
  { kind: "ring" },
  { kind: "ringWhite" },
  { kind: "diamond" },
];

/** Подписи картинок галереи для экранного диктора. */
export const BULLET_PICTURE_NAMES: Record<BulletPicture["kind"], string> = {
  square: "Чёрный квадрат",
  squareWhite: "Белый квадрат",
  squareGray: "Серый квадрат",
  ring: "Чёрное кольцо",
  ringWhite: "Белое кольцо",
  diamond: "Чёрный ромб",
  custom: "Своя картинка",
};

/** Сторона картинки к кеглю при «Размере» 100 % — высота строки шрифта (BULLET_PICTURE_EM). */
export const BULLET_PICTURE_EM = 1.16;
/** «Размер» при выборе «Пунктов‑картинок», как у Keynote. */
export const BULLET_PICTURE_DEFAULT_SIZE = 0.8;

/** Рисунок галереи в квадрате 100×100 (SVG). */
export function bulletPictureSvg(picture: BulletPicture): string {
  const ring = (stroke: string) => `<circle cx="50" cy="50" r="42.5" fill="none" stroke="${stroke}" stroke-width="15"/>`;
  const body = (() => {
    switch (picture.kind) {
      case "square":
      case "custom":
        return `<rect width="100" height="100" fill="#000"/>`;
      case "squareWhite":
        return `<rect x="2" y="2" width="96" height="96" fill="#fff" stroke="#c8c8c8" stroke-width="4"/>`;
      case "squareGray":
        return `<rect width="100" height="100" fill="#b2b2b2"/>`;
      case "ring":
        return ring("#000");
      case "ringWhite":
        return ring("#fff");
      case "diamond":
        return `<path d="M50 0L100 50L50 100L0 50Z" fill="#000"/>`;
    }
  })();
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 100">${body}</svg>`;
}

/** Адрес картинки для CSS и `<img>`: рисунок галереи — data:, своя — из медиатеки документа. */
export function bulletPictureUrl(picture: BulletPicture, doc: string | null): string {
  if (picture.kind === "custom") return doc ? mediaUrl(doc, picture.media) : "";
  return `data:image/svg+xml,${encodeURIComponent(bulletPictureSvg(picture))}`;
}

export const samePicture = (a: BulletPicture, b: BulletPicture) =>
  a.kind === b.kind && (a.kind !== "custom" || (b.kind === "custom" && a.media === b.media));
