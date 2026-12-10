// Значения формул берутся заранее: копирование в событии copy синхронное.
import { describe, expect, it, vi } from "vitest";

vi.mock("./tableTarget", () => ({ tableTarget: () => null }));
vi.mock("./editorApi", () => ({ editorApi: { tableValues: vi.fn() } }));

import { newTable, setCellText } from "./logic/table";
import { cachedTableValues, prefetchTableValues } from "./tableValues";

const table = (b: string) => setCellText(setCellText(newTable(1, 2, { columnWidth: 100, rowHeight: 40 }), 0, 0, "5"), 0, 1, b);

describe("значения таблицы для буфера", () => {
  it("таблица с формулами считается заранее; изменилась — старые значения не годятся", async () => {
    const fetch = vi.fn(async () => ({ values: [["5", "10"]], errors: [[null, null]] }));
    const t = table("=A1*2");
    await prefetchTableValues(t, fetch);
    expect(cachedTableValues(t)).toEqual([["5", "10"]]);
    expect(cachedTableValues(structuredClone(t)), "та же таблица заново из ядра").toEqual([["5", "10"]]);
    await prefetchTableValues(t, fetch);
    expect(fetch).toHaveBeenCalledTimes(1);
    expect(cachedTableValues(table("=A1*3"))).toBeNull();
  });

  it("без формул ядро не спрашивают", async () => {
    const fetch = vi.fn(async () => ({ values: [["5", "7"]], errors: [[null, null]] }));
    await prefetchTableValues(table("7"), fetch);
    expect(fetch).not.toHaveBeenCalled();
  });
});

describe("два запроса подряд", () => {
  it("ответ на старую таблицу, пришедший после нового запроса, не затирает новую", async () => {
    let finishOld: (v: { values: string[][]; errors: (string | null)[][] }) => void = () => {};
    const old = table("=A1*4");
    const fresh = table("=A1*5");
    const slow = prefetchTableValues(old, () => new Promise((r) => (finishOld = r)));
    await prefetchTableValues(fresh, async () => ({ values: [["5", "25"]], errors: [[null, null]] }));
    finishOld({ values: [["5", "20"]], errors: [[null, null]] });
    await slow;
    expect(cachedTableValues(fresh)).toEqual([["5", "25"]]);
    expect(cachedTableValues(old)).toBeNull();
  });
});

describe("ссылки на другие таблицы слайда", () => {
  it("другая таблица слайда изменилась — значения считаются заново", async () => {
    const fetch = vi.fn(async () => ({ values: [["5", "8"]], errors: [[null, null]] }));
    const t = table("=Таблица 2::A1*2");
    await prefetchTableValues(t, fetch, "соседи-1");
    await prefetchTableValues(t, fetch, "соседи-1");
    expect(fetch).toHaveBeenCalledTimes(1);
    await prefetchTableValues(t, fetch, "соседи-2");
    expect(fetch).toHaveBeenCalledTimes(2);
    expect(cachedTableValues(t)).toEqual([["5", "8"]]);
  });
});
