import { describe, expect, it } from "vitest";

import { slide } from "../../show/testSlides";
import { parseSlidesClip, serializeSlides } from "./slidesClip";

const dissolve = (durationMs: number) => ({ effect: { type: "dissolve" as const }, durationMs, trigger: { type: "onClick" as const } });

describe("слайды в буфере обмена", () => {
  it("свои слайды переживают круг как есть", () => {
    const slides = [slide("a", { transition: dissolve(500) }), slide("b")];
    expect(parseSlidesClip(serializeSlides(slides))).toEqual(slides);
  });

  it("слайды, скопированные до схемы 3 (переход — на входе), переносят переход на предыдущий показываемый слайд буфера", () => {
    const old = JSON.stringify({
      format: "mykeynote/slides@1",
      slides: [slide("a", { transition: dissolve(100) }), slide("b", { transition: dissolve(200) }), slide("c", { skipped: true, transition: dissolve(300) }), slide("d", { transition: dissolve(400) })],
    });
    const got = parseSlidesClip(old)!;
    expect(got.map((s) => s.transition?.durationMs)).toEqual([200, 400, 300, undefined]);
  });

  it("чужое — не слайды", () => {
    expect(parseSlidesClip("текст")).toBeNull();
    expect(parseSlidesClip('{"format":"mykeynote/objects@1","objects":[]}')).toBeNull();
  });
});
