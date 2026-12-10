// «Пункты‑картинки» Keynote: кнопка «Текущее изображение:» с картинкой и стрелкой, по нажатию —
// окно «Пункты-картинки»: галерея по 4 в ряд и «Пользовательская картинка…».
import { useRef, useState, type CSSProperties } from "react";
import { createPortal } from "react-dom";

import type { BulletPicture } from "../../../../bindings/BulletPicture";
import { useDocument } from "../../../../core/store";
import { BULLET_GALLERY, BULLET_PICTURE_NAMES, bulletPictureUrl, samePicture } from "../../../logic/bulletPictures";
import { InspIcon } from "../../Icons";
import { Popover } from "../../Popover";
import { popoverArea } from "../../popoverWindow";

/** Размер окна галереи: ширина и высота (заголовок, сетка, «Пользовательская картинка…»), замер Keynote. */
const GALLERY_WIDTH = 200;
const GALLERY_HEIGHT = 270;
const WINDOW_MARGIN = 8;

/** Как у Keynote, окно выходит за край панели: стоит поверх окна программы, по центру под кнопкой.
 *  Снизу в окне программы ему не хватает места — над кнопкой; у края окна сдвигается внутрь,
 *  стрелка остаётся над кнопкой. */
export function galleryPlace(button: HTMLElement | null, windowWidth: number, windowHeight: number, areaLeft = 0): { style: CSSProperties; above: boolean } | undefined {
  if (!button) return undefined;
  const r = button.getBoundingClientRect();
  const center = r.left + r.width / 2;
  const half = GALLERY_WIDTH / 2;
  const left = Math.max(areaLeft + WINDOW_MARGIN + half, Math.min(center, windowWidth - WINDOW_MARGIN - half));
  const arrow = { ["--arrow-x" as string]: `${half + center - left}px` };
  if (windowHeight - r.bottom - 10 >= GALLERY_HEIGHT) return { style: { position: "fixed", left, top: r.bottom + 10, ...arrow }, above: false };
  return { style: { position: "fixed", left, top: r.top - 10, transform: "translate(-50%, -100%)", ...arrow }, above: true };
}

export function BulletPicturePicker({ picture, onPick, onCustom }: { picture: BulletPicture | "mixed"; onPick: (p: BulletPicture) => void; onCustom: () => void }) {
  const [open, setOpen] = useState(false);
  const well = useRef<HTMLButtonElement>(null);
  const area = popoverArea();
  const place = open ? galleryPlace(well.current, area.right, area.bottom, area.left) : undefined;
  const doc = useDocument((s) => s.doc);
  const pick = (p: BulletPicture) => {
    setOpen(false);
    onPick(p);
  };
  return (
    <span className="bullet-picture-anchor">
      <button
        ref={well}
        className="bullet-picture-well"
        aria-label="Тип пункта"
        aria-haspopup="dialog"
        aria-expanded={open}
        onMouseDown={(e) => e.preventDefault()}
        onClick={() => setOpen(!open)}
      >
        <span className="bullet-picture-well__image">{picture === "mixed" ? null : <img src={bulletPictureUrl(picture, doc)} alt={BULLET_PICTURE_NAMES[picture.kind]} />}</span>
        <span className="layout-card__chevron">{InspIcon.chevronDown()}</span>
      </button>
      {open ? createPortal(
        <Popover onClose={() => setOpen(false)} className={`bullet-pictures ${place?.above ? "bullet-pictures--above" : ""}`} style={place?.style}>
          <span className="popover__title">Пункты-картинки</span>
          <div className="bullet-pictures__grid">
            {BULLET_GALLERY.map((p) => (
              <button
                key={p.kind}
                className="bullet-pictures__item"
                aria-label={BULLET_PICTURE_NAMES[p.kind]}
                aria-pressed={picture !== "mixed" && samePicture(picture, p)}
                onMouseDown={(e) => e.preventDefault()}
                onClick={() => pick(p)}
              >
                <img src={bulletPictureUrl(p, doc)} alt="" />
              </button>
            ))}
          </div>
          <button
            className="bullet-pictures__custom"
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => {
              setOpen(false);
              onCustom();
            }}
          >
            Пользовательская картинка…
          </button>
        </Popover>,
        document.body,
      ) : null}
    </span>
  );
}
