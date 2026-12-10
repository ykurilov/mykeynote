import { beforeEach, describe, expect, it, vi } from "vitest";

const renderSlideSvg = vi.fn(async () => "<svg/>");
vi.mock("../core/api", () => ({ core: { renderSlideSvg: (...a: unknown[]) => renderSlideSvg(...(a as [])) } }));
vi.mock("../core/events", () => ({ onWorkspaceEvent: vi.fn() }));

import { DeckSource } from "./deckSource";

describe("DeckSource: фон слайда", () => {
  beforeEach(() => renderSlideSvg.mockClear());

  it("окно съёмки фильма с прозрачным фоном просит слайды без фона", async () => {
    await new DeckSource("d", "movie", true).svgOf("s1");
    expect(renderSlideSvg).toHaveBeenCalledWith("d", "s1", "movie0-s1-", undefined, false, undefined, true);
  });

  it("обычный показ — с фоном", async () => {
    await new DeckSource("d", "show").svgOf("s1");
    expect(renderSlideSvg.mock.calls[0]).toEqual(["d", "s1", "show0-s1-", undefined, false, undefined, false]);
  });
});
