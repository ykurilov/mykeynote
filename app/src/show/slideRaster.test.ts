// @vitest-environment happy-dom
import { describe, expect, it } from "vitest";

import { imageNeeds, InlineCache } from "./slideRaster";

describe("картинки слайда для «Кручения»", () => {
  it("каждой картинке — размер не больше, чем она займёт на экране, ступенями по степеням двойки", () => {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080">`
      + `<image href="mkmedia://localhost/d/a" x="0" y="0" width="560" height="420"/>`
      + `<image href="mkmedia://localhost/d/a" x="0" y="0" width="100" height="80"/>`
      + `<pattern id="p" width="64" height="32"><image href="mkmedia://localhost/d/b" width="64" height="32"/></pattern></svg>`;
    // Экран 2880 пикселей на слайд 1920: картинка 560 занимает 840 пикселей — хватит 1024.
    expect(imageNeeds(svg, 1.5)).toEqual(new Map([["mkmedia://localhost/d/a", 1024], ["mkmedia://localhost/d/b", 256]]));
  });

  it("без размеров у картинки — без уменьшения", () => {
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><image href="mkmedia://localhost/d/c"/></svg>`;
    expect(imageNeeds(svg, 1)).toEqual(new Map([["mkmedia://localhost/d/c", Infinity]]));
  });
});

describe("кэш вложенных картинок", () => {
  const text = (n: number) => Promise.resolve("x".repeat(n));
  const settle = () => new Promise((r) => setTimeout(r, 0));

  it("держит не больше заданного объёма: вытесняет самые давние", async () => {
    const cache = new InlineCache(100, 10);
    cache.set("a", text(60));
    cache.set("b", text(30));
    await settle();
    expect(cache.bytes).toBe(90);
    cache.set("c", text(50));
    await settle();
    expect(cache.has("a")).toBe(false);
    expect(cache.has("b")).toBe(true);
    expect(cache.has("c")).toBe(true);
    expect(cache.bytes).toBe(80);
  });

  it("недавно взятая запись живёт дольше", async () => {
    const cache = new InlineCache(100, 10);
    cache.set("a", text(40));
    cache.set("b", text(40));
    await settle();
    void cache.get("a");
    cache.set("c", text(40));
    await settle();
    expect(cache.has("a")).toBe(true);
    expect(cache.has("b")).toBe(false);
  });

  it("число записей — вторая граница; одна запись больше предела всё же остаётся", async () => {
    const cache = new InlineCache(1000, 2);
    cache.set("a", text(1));
    cache.set("b", text(1));
    cache.set("c", text(1));
    await settle();
    expect(cache.has("a")).toBe(false);
    const big = new InlineCache(10, 5);
    big.set("huge", text(50));
    await settle();
    expect(big.has("huge")).toBe(true);
  });

  it("неудачная загрузка из кэша уходит", async () => {
    const cache = new InlineCache(100, 10);
    const failed = Promise.reject(new Error("нет"));
    failed.catch(() => {});
    cache.set("a", failed);
    await settle();
    expect(cache.has("a")).toBe(false);
    expect(cache.bytes).toBe(0);
  });
});

