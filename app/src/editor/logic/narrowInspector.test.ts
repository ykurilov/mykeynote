import { describe, expect, it } from "vitest";
import { INSPECTOR_HIDE_WIDTH, inspectorOnResize } from "./narrowInspector";

describe("правая панель в узком окне, как у Keynote", () => {
  it("окно сузилось до порога — панель прячется и запоминается", () => {
    expect(inspectorOnResize({ width: INSPECTOR_HIDE_WIDTH, inspector: "animate", hiddenByWidth: null })).toMatchObject({ inspector: null, hiddenByWidth: "animate" });
  });
  it("шире порога — открытая панель остаётся", () => {
    const s = { width: INSPECTOR_HIDE_WIDTH + 1, inspector: "format" as const, hiddenByWidth: null };
    expect(inspectorOnResize(s)).toBe(s);
  });
  it("окно снова шире порога — спрятанная шириной панель возвращается", () => {
    expect(inspectorOnResize({ width: INSPECTOR_HIDE_WIDTH + 1, inspector: null, hiddenByWidth: "document" })).toMatchObject({ inspector: "document", hiddenByWidth: null });
  });
  it("панель, закрытую человеком, рост окна не открывает", () => {
    const s = { width: 1200, inspector: null, hiddenByWidth: null };
    expect(inspectorOnResize(s)).toBe(s);
  });
  it("человек открыл панель в узком окне — она не прячется снова, пока окно не станет шире", () => {
    const s = { width: 700, inspector: "format" as const, hiddenByWidth: "format" as const };
    expect(inspectorOnResize(s)).toBe(s);
  });
});
