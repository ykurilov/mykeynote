// Плавающее окно «Настройки изображения» (как в Keynote): уровни по гистограмме,
// экспозиция, контрастность, насыщенность, светлые участки, тени, резкость,
// удаление шума, температура, оттенок; «Улучшить автоматически», «Сбросить изображение».
// Работает с выделенными картинками и следует за выделением.
import { useEffect, useRef, useState, type PointerEvent as ReactPointerEvent } from "react";
import { createPortal } from "react-dom";

import type { ImageAdjustments } from "../../../bindings/ImageAdjustments";
import { useDocument } from "../../../core/store";
import { editorApi } from "../../editorApi";
import { adjust, enhance, resetAdjustments, toggleAdjustWindow, useImageMode } from "../../imageActions";
import { adjustmentsOf } from "../../logic/imageEdit";
import { Slider } from "../controls";
import { useSelection } from "./common";

type Key = keyof ImageAdjustments;

/** Ползунки окна: подпись, поле модели, нижняя граница (−100 или 0 %). */
const SLIDERS: readonly [string, Key, number][] = [
  ["Экспозиция", "exposure", -100],
  ["Контрастность", "contrast", -100],
  ["Насыщенность", "saturation", -100],
  ["Светлые участки", "highlights", 0],
  ["Тени", "shadows", 0],
  ["Резкость", "sharpness", 0],
  ["Удаление шума", "denoise", 0],
  ["Температура", "temperature", -100],
  ["Оттенок", "tint", -100],
];

function useHistogram(media: string | undefined): number[] {
  const doc = useDocument((s) => s.doc);
  const [h, setH] = useState<number[]>([]);
  useEffect(() => {
    setH([]);
    if (!doc || !media) return;
    let alive = true;
    editorApi
      .imageHistogram(doc, media)
      .then((x) => alive && setH(Array.isArray(x) ? x : []))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, [doc, media]);
  return h;
}

/** Гистограмма с двумя треугольниками: чёрная и белая точка. */
function Levels({ histogram, black, white, onChange }: { histogram: number[]; black: number; white: number; onChange: (p: Partial<ImageAdjustments>, final: boolean) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const W = 228;
  const H = 52;
  const max = Math.max(1, ...histogram.slice(1, 255));
  const path = histogram.length
    ? `M0 ${H} ` + histogram.map((v, i) => `L${((i / 255) * W).toFixed(1)} ${(H - Math.min(1, v / max) * H).toFixed(1)}`).join(" ") + ` L${W} ${H} Z`
    : "";
  const drag = (which: "black" | "white") => (e: ReactPointerEvent) => {
    e.preventDefault();
    const at = (x: number) => {
      const r = box.current!.getBoundingClientRect();
      const v = Math.round(Math.min(1, Math.max(0, (x - r.left) / r.width)) * 100) / 100;
      return which === "black" ? { blackLevel: Math.min(v, white - 0.01) } : { whiteLevel: Math.max(v, black + 0.01) };
    };
    const move = (m: PointerEvent) => onChange(at(m.clientX), false);
    const up = (m: PointerEvent) => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
      onChange(at(m.clientX), true);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return (
    <div className="image-levels" ref={box}>
      <svg className="image-levels__chart" width="100%" height={H} viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" aria-hidden>
        {path ? <path d={path} fill="currentColor" /> : null}
      </svg>
      <div className="image-levels__track">
        <button
          className="image-levels__handle image-levels__handle--black"
          aria-label="Чёрная точка"
          role="slider"
          aria-valuenow={Math.round(black * 100)}
          style={{ left: `${black * 100}%` }}
          onPointerDown={drag("black")}
        />
        <button
          className="image-levels__handle image-levels__handle--white"
          aria-label="Белая точка"
          role="slider"
          aria-valuenow={Math.round(white * 100)}
          style={{ left: `${white * 100}%` }}
          onPointerDown={drag("white")}
        />
      </div>
    </div>
  );
}

export function ImageAdjustWindow() {
  const open = useImageMode((s) => s.adjustOpen);
  const { objects } = useSelection();
  const [at, setAt] = useState(() => ({ x: Math.max(40, window.innerWidth - 271 - 300), y: 140 }));
  const pics = objects.filter((o) => o.content.type === "image");
  const first = pics[0];
  const img = first?.content.type === "image" ? first.content : null;
  const histogram = useHistogram(pics.length === 1 ? img?.media : undefined);
  if (!open) return null;

  const ids = pics.map((o) => o.id);
  const a = img ? adjustmentsOf(img) : null;
  const off = !a;
  const change = (patch: Partial<ImageAdjustments>, final: boolean, label = "Настройки изображения") => void adjust(ids, patch, final, label);

  const dragWindow = (e: ReactPointerEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("button")) return;
    const start = { x: e.clientX - at.x, y: e.clientY - at.y };
    const move = (m: PointerEvent) => setAt({ x: m.clientX - start.x, y: Math.max(0, m.clientY - start.y) });
    const stop = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", stop);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", stop);
  };

  return createPortal(
    <div className={`image-adjust-window ${off ? "image-adjust-window--off" : ""}`} role="dialog" aria-label="Настройки изображения" style={{ left: at.x, top: at.y }}>
      <div className="image-adjust-window__head" onPointerDown={dragWindow}>
        <span className="image-adjust-window__lights">
          <button className="image-adjust-window__light image-adjust-window__light--close" aria-label="Закрыть" onClick={() => toggleAdjustWindow(false)} />
          <span className="image-adjust-window__light" aria-hidden />
          <span className="image-adjust-window__light" aria-hidden />
        </span>
        <span className="image-adjust-window__title">Настройки изображения</span>
      </div>
      <div className="image-adjust-window__body">
        <div className="image-adjust-window__label">Уровни</div>
        <Levels histogram={histogram} black={a?.blackLevel ?? 0} white={a?.whiteLevel ?? 1} onChange={(p, final) => !off && change(p, final, "Уровни")} />
        {SLIDERS.map(([label, key, min]) => (
          <div className="image-adjust-window__row" key={key}>
            <span className="image-adjust-window__label">{label}</span>
            <Slider label={label} min={min} max={100} value={Math.round((a?.[key] ?? 0) * 100)} onChange={(v, final) => !off && change({ [key]: v / 100 }, final, label)} />
          </div>
        ))}
        <div className="image-adjust-window__buttons">
          <button className="push-btn" disabled={off} onClick={() => void enhance(pics)}>
            Улучшить автоматически
          </button>
          <button className="push-btn" disabled={off || !img?.adjustments} onClick={() => void resetAdjustments(ids)}>
            Сбросить изображение
          </button>
        </div>
      </div>
    </div>,
    document.body,
  );
}
