// Слайды в буфере обмена. Метка с номером: `@1` — копии до схемы 3, где переход слайда хранился на входе в него.
import type { Slide } from "../../bindings/Slide";

const MARK = "mykeynote/slides@2";
const LEGACY_MARK = "mykeynote/slides@1";

export function serializeSlides(slides: Slide[]): string {
  return JSON.stringify({ format: MARK, slides });
}

/** Слайды из буфера; `null` — там не наши слайды. */
export function parseSlidesClip(text: string): Slide[] | null {
  try {
    const v = JSON.parse(text);
    if (!Array.isArray(v?.slides)) return null;
    if (v.format === MARK) return v.slides as Slide[];
    if (v.format === LEGACY_MARK) return moveTransitionsToOutgoing(v.slides as Slide[]);
    return null;
  } catch {
    return null;
  }
}

/** Как перенос в `.mykey` до схемы 3, но в пределах скопированного: переход входа в показываемый слайд
 *  уходит на предыдущий показываемый слайд буфера; у первого — некуда, он пропадает. */
function moveTransitionsToOutgoing(slides: Slide[]): Slide[] {
  const out = slides.map((s) => ({ ...s }));
  const shown = out.flatMap((s, i) => (s.skipped ? [] : [i]));
  const taken = shown.map((i) => out[i].transition);
  shown.forEach((i) => delete out[i].transition);
  taken.forEach((t, k) => {
    if (t && k > 0) out[shown[k - 1]].transition = t;
  });
  return out;
}
