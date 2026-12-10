import { describe, expect, it } from "vitest";

import { applySystemAccent } from "./systemAccent";

function fakeRoot() {
  const props = new Map<string, string>();
  const root = { style: { setProperty: (k: string, v: string) => props.set(k, v) } } as unknown as HTMLElement;
  return { root, props };
}

describe("applySystemAccent", () => {
  it("кладёт акцент светлой и тёмной темы в переменные окна", () => {
    const { root, props } = fakeRoot();
    applySystemAccent({ light: "#d0453f", dark: "#e5524c" }, root);
    expect(props.get("--system-accent-light")).toBe("#d0453f");
    expect(props.get("--system-accent-dark")).toBe("#e5524c");
  });

  it("без ответа окна ничего не трогает — остаётся AccentColor", () => {
    const { root, props } = fakeRoot();
    applySystemAccent(null, root);
    expect(props.size).toBe(0);
  });
});
