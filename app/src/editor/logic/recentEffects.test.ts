import { beforeEach, describe, expect, it } from "vitest";

import { pushRecent, recentEffects, rememberEffect } from "./recentEffects";

describe("недавние эффекты в списке эффектов", () => {
  it("последний выбранный — первым, без повторов, не больше трёх", () => {
    expect(pushRecent([], "dissolve")).toEqual(["dissolve"]);
    expect(pushRecent(["dissolve", "push"], "push")).toEqual(["push", "dissolve"]);
    expect(pushRecent(["a", "b", "c"], "d")).toEqual(["d", "a", "b"]);
  });

  describe("память между запусками", () => {
    const store = new Map<string, string>();
    beforeEach(() => {
      store.clear();
      globalThis.localStorage = {
        getItem: (k: string) => store.get(k) ?? null,
        setItem: (k: string, v: string) => void store.set(k, v),
      } as Storage;
    });

    it("свой список у переходов и у сборок", () => {
      rememberEffect("transition", "push");
      rememberEffect("buildIn", "scale");
      rememberEffect("transition", "wipe");
      expect(recentEffects("transition")).toEqual(["wipe", "push"]);
      expect(recentEffects("buildIn")).toEqual(["scale"]);
      expect(recentEffects("buildOut")).toEqual([]);
    });

    it("испорченная запись не ломает список", () => {
      store.set("mykeynote.recentEffects.transition", "{не json");
      expect(recentEffects("transition")).toEqual([]);
    });
  });
});
