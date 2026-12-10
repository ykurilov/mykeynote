// Стрелки листания у выбранной «Галереи изображений» на холсте, как в Keynote 14.5:
// по краям рамки посередине; стрелка есть, только если в ту сторону есть кадр.
import type { Frame } from "../../bindings/Frame";
import type { SlideObject } from "../../bindings/SlideObject";
import { editGallery } from "../galleryActions";
import { currentIndex, galleryOf, stepGallery } from "../logic/gallery";
import "./gallery.css";

export function GalleryArrows({ object, scale, frameOf }: { object: SlideObject; scale: number; frameOf: (o: SlideObject) => Frame }) {
  const g = galleryOf(object);
  if (!g || g.images.length < 2) return null;
  const f = frameOf(object);
  const i = currentIndex(g);
  const step = (delta: -1 | 1) => void editGallery(object.id, (o) => stepGallery(o, delta), delta < 0 ? "Предыдущее изображение" : "Следующее изображение");
  const arrow = (delta: -1 | 1) => (
    <button
      type="button"
      className="gallery-arrow"
      aria-label={delta < 0 ? "Предыдущее изображение" : "Следующее изображение"}
      style={{ top: (f.height * scale) / 2, [delta < 0 ? "left" : "right"]: 10 }}
      onPointerDown={(e) => e.stopPropagation()}
      onClick={(e) => {
        e.stopPropagation();
        step(delta);
      }}
    >
      <svg width="10" height="14" viewBox="0 0 10 14" aria-hidden>
        <path d={delta < 0 ? "M7.5 1.5 2 7l5.5 5.5" : "M2.5 1.5 8 7l-5.5 5.5"} fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" />
      </svg>
    </button>
  );
  return (
    <div className="media-overlay">
      <div
        className="gallery-arrows"
        style={{
          position: "absolute",
          left: f.x * scale,
          top: f.y * scale,
          width: f.width * scale,
          height: f.height * scale,
          transform: f.rotation ? `rotate(${f.rotation}deg)` : undefined,
        }}
      >
        {i > 0 ? arrow(-1) : null}
        {i < g.images.length - 1 ? arrow(1) : null}
      </div>
    </div>
  );
}
