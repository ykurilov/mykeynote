// Вкладка «Изображение» инспектора «Формат» (как в Keynote): «Свойства файла» и «Заменить»,
// «Править маску», «Удалить фон» (Мгновенная альфа), «Настройки» — экспозиция и насыщенность,
// «Улучшить», окно «Настройки изображения», «Сбросить», описание.
import { useEffect, useState } from "react";

import type { ImageAdjustments } from "../../../bindings/ImageAdjustments";
import type { MediaInfo } from "../../../bindings/MediaInfo";
import type { SlideObject } from "../../../bindings/SlideObject";
import { useDocument } from "../../../core/store";
import { editorApi } from "../../editorApi";
import {
  adjust,
  enhance,
  finishImageMode,
  removeBackground,
  replaceImage,
  resetAdjustments,
  setDescription,
  startImageMode,
  toggleAdjustWindow,
  useImageMode,
} from "../../imageActions";
import { adjustmentsOf, fileLabel } from "../../logic/imageEdit";
import { NumberField, Section, Slider } from "../controls";
import "./image-tab.css";

const images = (objects: SlideObject[]) => objects.filter((o) => o.content.type === "image");

/** Сведения о файле картинки (размер) — у ядра, по требованию. */
export function useMediaInfo(media: string | undefined): MediaInfo | null {
  const doc = useDocument((s) => s.doc);
  const [info, setInfo] = useState<MediaInfo | null>(null);
  useEffect(() => {
    setInfo(null);
    if (!doc || !media) return;
    let alive = true;
    editorApi
      .mediaInfo(doc, media)
      .then((i) => alive && setInfo(i ?? null))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [doc, media]);
  return info;
}

/** Ряд «ползунок + поле в процентах» (−100…100): ползунок от середины, как в Keynote —
 *  без цветной дорожки, ручка-риска. */
export function PercentSlider({
  label,
  value,
  min = -100,
  onChange,
}: {
  label: string;
  value: number;
  min?: number;
  onChange: (v: number, final: boolean) => void;
}) {
  const pct = Math.round(value * 100);
  return (
    <div className="insp-line insp-line--spread image-adjust-line">
      <Slider centered label={label} min={min} max={100} value={pct} onChange={(v, final) => onChange(v / 100, final)} />
      <NumberField label={`${label}, %`} value={pct} min={min} max={100} suffix="%" width={64} onCommit={(v) => onChange(v / 100, true)} />
    </div>
  );
}

export function ImageTab({ objects }: { objects: SlideObject[] }) {
  const pics = images(objects);
  const first = pics[0];
  const img = first?.content.type === "image" ? first.content : null;
  const info = useMediaInfo(pics.length === 1 ? img?.media : undefined);
  const mode = useImageMode((s) => s.mode);
  const adjustOpen = useImageMode((s) => s.adjustOpen);
  const canRemoveBackground = useImageMode((s) => s.backgroundRemoval !== false);
  if (!first || !img) return null;
  const single = pics.length === 1;
  const ids = pics.map((o) => o.id);
  const a = adjustmentsOf(img);
  const change = (key: keyof ImageAdjustments, label: string) => (v: number, final: boolean) => void adjust(ids, { [key]: v }, final, label);
  const toggleMode = (kind: "mask") =>
    mode?.kind === kind && mode.object === first.id ? finishImageMode() : startImageMode(kind, first.id);

  return (
    <>
      <Section title="Свойства файла" className="insp-section--image-file">
        <div className="image-file">
          <span className="image-file__name" title={single ? fileLabel(img, info?.mime) : undefined}>
            {single ? (
              <svg className="image-file__icon" width="14" height="17" viewBox="0 0 14 17" aria-hidden>
                <path d="M1.5.5h7l4 4v11a1 1 0 0 1-1 1h-10a1 1 0 0 1-1-1v-14a1 1 0 0 1 1-1z" fill="#fff" stroke="rgba(0,0,0,.25)" />
                <path d="M8.5.5v4h4" fill="none" stroke="rgba(0,0,0,.25)" />
                <path d="M3 13l2.5-3 2 2 1.5-1.5L11 13z" fill="#8e8e93" />
              </svg>
            ) : null}
            {single ? fileLabel(img, info?.mime) : `Изображений: ${pics.length}`}
          </span>
          <button className="push-btn image-file__replace" disabled={!single} onClick={() => void replaceImage(first)}>
            Заменить
          </button>
        </div>
      </Section>
      <Section className="insp-section--image-tools">
        <div className="image-tools">
          <button
            className="push-btn"
            disabled={!single}
            aria-pressed={mode?.kind === "mask"}
            onClick={() => toggleMode("mask")}
          >
            {mode?.kind === "mask" ? "Готово" : "Править маску"}
          </button>
          {/* Как в Keynote 14.5: надпись не меняется; повторное нажатие удаляет фон заново из исходного файла. */}
          <button className="push-btn" disabled={!single || !canRemoveBackground} onClick={() => void removeBackground(first)}>
            Удалить фон
          </button>
        </div>
      </Section>
      <Section title="Настройки" className="insp-section--image-adjust">
        <div className="image-adjust__label">Экспозиция</div>
        <PercentSlider label="Экспозиция" value={a.exposure} onChange={change("exposure", "Экспозиция")} />
        <div className="image-adjust__label">Насыщенность</div>
        <PercentSlider label="Насыщенность" value={a.saturation} onChange={change("saturation", "Насыщенность")} />
        <div className="insp-buttons insp-buttons--image-adjust">
          <button className="push-btn" onClick={() => void enhance(pics)}>
            Улучшить
          </button>
          <button
            className="push-btn image-adjust__open"
            aria-pressed={adjustOpen}
            title="Настройки изображения"
            aria-label="Настройки изображения"
            onClick={() => toggleAdjustWindow()}
          >
            <svg width="16" height="12" viewBox="0 0 16 12" aria-hidden>
              <path d="M1 2.5h14M1 6h14M1 9.5h14" stroke="currentColor" strokeWidth="1.1" />
              <circle cx="5" cy="2.5" r="1.8" fill="var(--insp-control, #fff)" stroke="currentColor" strokeWidth="1.1" />
              <circle cx="11" cy="6" r="1.8" fill="var(--insp-control, #fff)" stroke="currentColor" strokeWidth="1.1" />
              <circle cx="7" cy="9.5" r="1.8" fill="var(--insp-control, #fff)" stroke="currentColor" strokeWidth="1.1" />
            </svg>
          </button>
          <button className="push-btn" disabled={!pics.some((o) => o.content.type === "image" && o.content.adjustments)} onClick={() => void resetAdjustments(ids)}>
            Сбросить
          </button>
        </div>
      </Section>
      {single ? (
        <Section title="Описание" className="insp-section--image-alt">
          <textarea
            className="text-input image-alt"
            aria-label="Описание картинки"
            defaultValue={img.description}
            key={first.id}
            rows={3}
            onKeyDown={(e) => e.stopPropagation()}
            onBlur={(e) => e.target.value !== img.description && void setDescription(first.id, e.target.value)}
          />
        </Section>
      ) : null}
    </>
  );
}
