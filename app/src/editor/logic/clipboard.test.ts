import { describe, expect, it } from "vitest";

import { CLIPBOARD_MIME, parseClipboard, serializeObjects } from "./clipboard";
import { newTextBox } from "./objects";

describe("буфер обмена", () => {
  it("объекты переживают круг сериализации", () => {
    const o = newTextBox({ width: 1920, height: 1080 });
    const text = serializeObjects([o], "s_1");
    expect(CLIPBOARD_MIME).toContain("mykeynote");
    expect(parseClipboard(text)).toEqual({ objects: [o], sourceSlide: "s_1" });
  });

  it("чужой текст — не наши объекты", () => {
    expect(parseClipboard("просто текст")).toBeNull();
    expect(parseClipboard('{"a":1}')).toBeNull();
  });

  it("вставка из буфера видео и аудио со старым полем startOnClick не падает и очищает его", () => {
    const legacy = JSON.stringify({
      format: "mykeynote/objects@1",
      sourceSlide: "s_old",
      objects: [
        {
          id: "o_v",
          frame: { x: 0, y: 0, width: 640, height: 360, rotation: 0 },
          opacity: 1,
          locked: false,
          flipHorizontal: false,
          flipVertical: false,
          lockAspect: true,
          content: { type: "video", media: "m1", startOnClick: false, volume: 0.8, playAcrossSlides: false, repeat: "none", trimStartMs: 0, posterTimeMs: 0, description: "" },
        },
        {
          id: "o_grp",
          frame: { x: 0, y: 0, width: 90, height: 90, rotation: 0 },
          opacity: 1,
          locked: false,
          flipHorizontal: false,
          flipVertical: false,
          lockAspect: false,
          content: {
            type: "group",
            objects: [
              {
                id: "o_a",
                frame: { x: 0, y: 0, width: 90, height: 90, rotation: 0 },
                opacity: 1,
                locked: false,
                flipHorizontal: false,
                flipVertical: false,
                lockAspect: false,
                content: { type: "audio", media: "a1", startOnClick: true, volume: 1, playAcrossSlides: false, repeat: "none", trimStartMs: 0, description: "" },
              },
            ],
          },
        },
      ],
    });
    const parsed = parseClipboard(legacy);
    expect(parsed).not.toBeNull();
    expect(parsed!.objects).toHaveLength(2);
    expect("startOnClick" in (parsed!.objects[0].content as Record<string, unknown>)).toBe(false);
    const grp = parsed!.objects[1].content as { type: "group"; objects: { content: Record<string, unknown> }[] };
    expect("startOnClick" in grp.objects[0].content).toBe(false);
  });
});
