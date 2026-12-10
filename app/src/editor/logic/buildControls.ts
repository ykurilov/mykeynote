// Поля сборки в панели «Анимация», как у Keynote (K69): подписи «Процесса» и шкала ползунка «Длительность».
import type { Build } from "../../bindings/Build";
import type { SlideObject } from "../../bindings/SlideObject";
import type { TextContent } from "../../bindings/TextContent";

/** Пункты «Процесса» для текста: у списка Keynote говорит «пункт», у простых абзацев — «абзац». */
export function textDeliveryOptions(text: TextContent | undefined): { value: Build["delivery"]; label: string }[] {
  const list = (text?.body.paragraphs ?? []).some((p) => p.style.bullet !== undefined && p.style.bullet.type !== "none");
  return list
    ? [
        { value: "allAtOnce", label: "Все сразу" },
        { value: "byParagraph", label: "По пункту" },
        { value: "byParagraphGroup", label: "По пункту с группами" },
        { value: "byHighlightedParagraph", label: "По выделенному пункту" },
      ]
    : [
        { value: "allAtOnce", label: "Все сразу" },
        { value: "byParagraph", label: "По абзацу" },
        { value: "byParagraphGroup", label: "По группе абзацев" },
        { value: "byHighlightedParagraph", label: "По выделенному абзацу" },
      ];
}

/** Самая долгая сборка — 60 с, как у Keynote. */
export const MAX_BUILD_MS = 60_000;
/** Деления ползунка длительности. */
export const DURATION_SLIDER_STEPS = 1000;
const SCALE = Math.log(MAX_BUILD_MS / 1000 + 1);

/** Положение ползунка для длительности: у Keynote шкала ln(секунды + 1) от 0 до 60 с. */
export function durationToSlider(ms: number): number {
  return Math.round((Math.log(Math.min(MAX_BUILD_MS, Math.max(0, ms)) / 1000 + 1) / SCALE) * DURATION_SLIDER_STEPS);
}

/** Длительность по положению ползунка: до 10 с — с шагом 0,1 с, дальше — целые секунды; не меньше 0,1 с. */
export function durationFromSlider(v: number): number {
  const s = Math.exp((Math.min(DURATION_SLIDER_STEPS, Math.max(0, v)) / DURATION_SLIDER_STEPS) * SCALE) - 1;
  const ms = s < 10 ? Math.round(s * 10) * 100 : Math.round(s) * 1000;
  return Math.min(MAX_BUILD_MS, Math.max(100, ms));
}

/** Пункты «Анимации текста» с подписями Keynote 14 (замер K94). */
export const TEXT_ANIMATION_UNITS = [
  { value: "object", label: "Пообъектно" },
  { value: "word", label: "Пословно" },
  { value: "character", label: "Посимвольно" },
] as const;

/** Есть ли у сборки объекта «Анимация текста» и «Процесс» по абзацам. Keynote 14 (K94) показывает их у надписи
 *  и у любой фигуры, даже пустой; у линии и группы — нет. */
export function hasTextBuildOptions(o: SlideObject): boolean {
  const c = o.content;
  return c.type === "text" || (c.type === "shape" && c.geometry.type !== "line");
}
