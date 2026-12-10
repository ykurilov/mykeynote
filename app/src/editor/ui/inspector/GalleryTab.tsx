// Вкладка «Галерея» инспектора «Формат», как в Keynote 14.5:
// - «Оформление»: «Заголовок» и «Подпись», под ними «Своя для каждого изображения» / «Единая для всех изображений»;
// - «Изображения»: список кадров (миниатюра и имя файла), «+» и «−»; щелчок показывает кадр;
// - «Описание изображения» видимого кадра (alt-текст в PDF и у агента).
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { editGallery, addGalleryImagesFromDialog } from "../../galleryActions";
import { currentIndex, galleryOf, moveGalleryImage, removeGalleryImage, setGalleryCaptionMode, setGalleryCurrent, setGalleryImageDescription } from "../../logic/gallery";
import { mediaSrcUrl } from "../../logic/media";
import { labelState, withCaption, withTitle } from "../../logic/objectLabels";
import { Checkbox, Radio, Section } from "../controls";
import "../gallery.css";

export function GalleryTab({ objects }: { objects: SlideObject[] }) {
  const doc = useDocument((s) => s.doc);
  const o = objects.length === 1 ? objects[0] : null;
  const g = o ? galleryOf(o) : null;
  if (!o || !g) return null;
  const id = o.id;
  const shown = currentIndex(g);
  const img = g.images[shown];
  const locked = o.locked;
  const caption = labelState([o], "caption");
  return (
    <>
      <Section title="Оформление" className="gallery-tab__look">
        <Checkbox checked={labelState([o], "title")} disabled={locked} onChange={(v) => void editGallery(id, (x) => withTitle(x, v), v ? "показ заголовка" : "скрытие заголовка")}>
          Заголовок
        </Checkbox>
        <Checkbox checked={caption} disabled={locked} onChange={(v) => void editGallery(id, (x) => withCaption(x, v), v ? "Показать подпись" : "Скрыть подпись")}>
          Подпись
        </Checkbox>
        <div className={`gallery-tab__mode ${caption === false ? "gallery-tab__mode--off" : ""}`}>
          <Radio checked={g.captionPerImage} onChange={() => void editGallery(id, (x) => setGalleryCaptionMode(x, true), "Своя подпись для каждого изображения")}>
            Своя для каждого изображения
          </Radio>
          <Radio checked={!g.captionPerImage} onChange={() => void editGallery(id, (x) => setGalleryCaptionMode(x, false), "Единая подпись для всех изображений")}>
            Единая для всех изображений
          </Radio>
        </div>
      </Section>

      <Section title="Изображения" className="gallery-tab__images">
        <ol className="gallery-list" aria-label="Изображения галереи">
          {g.images.map((im, i) => (
            <li
              key={`${im.media}-${i}`}
              className={`gallery-list__item ${i === shown ? "gallery-list__item--current" : ""}`}
              aria-selected={i === shown}
              draggable={!locked}
              onClick={() => i !== shown && void editGallery(id, (x) => setGalleryCurrent(x, i), "показ изображения")}
              onDragStart={(e) => e.dataTransfer.setData("text/x-mk-gallery-index", String(i))}
              onDragOver={(e) => e.dataTransfer.types.includes("text/x-mk-gallery-index") && e.preventDefault()}
              onDrop={(e) => {
                const from = Number(e.dataTransfer.getData("text/x-mk-gallery-index"));
                if (Number.isInteger(from) && from !== i) void editGallery(id, (x) => moveGalleryImage(x, from, i), "перемещение изображения");
              }}
            >
              {doc ? <img className="gallery-list__thumb" src={mediaSrcUrl(doc, im.media)} alt="" draggable={false} /> : null}
              <span className="gallery-list__name">{im.fileName ?? `Изображение ${i + 1}`}</span>
            </li>
          ))}
        </ol>
        <div className="gallery-list__buttons">
          <button type="button" className="gallery-list__btn" aria-label="Добавить изображения" disabled={locked} onClick={() => void addGalleryImagesFromDialog(id)}>
            +
          </button>
          <button
            type="button"
            className="gallery-list__btn"
            aria-label="Удалить изображение"
            disabled={locked || !g.images.length}
            onClick={() => void editGallery(id, (x) => removeGalleryImage(x, shown), "удаление изображения")}
          >
            −
          </button>
        </div>
      </Section>

      {img ? (
        <Section title="Описание изображения" className="insp-section--image-alt">
          <textarea
            className="text-input image-alt"
            aria-label="Описание изображения"
            defaultValue={img.description}
            key={`${id}-${shown}-${img.media}`}
            rows={3}
            disabled={locked}
            onKeyDown={(e) => e.stopPropagation()}
            onBlur={(e) => e.target.value !== img.description && void editGallery(id, (x) => setGalleryImageDescription(x, shown, e.target.value), "Описание изображения")}
          />
        </Section>
      ) : null}
    </>
  );
}
