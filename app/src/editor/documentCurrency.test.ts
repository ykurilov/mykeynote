import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));

import { invoke } from "@tauri-apps/api/core";
import { documentCurrency } from "./documentCurrency";

describe("documentCurrency", () => {
  it("ждёт ответа ядра, а не отдаёт рубль заранее, и спрашивает один раз", async () => {
    let answer: (c: unknown) => void = () => undefined;
    vi.mocked(invoke).mockImplementationOnce(() => new Promise((r) => (answer = r)));
    const id = { language: "ru", region: "ID" };
    const first = documentCurrency(id);
    const second = documentCurrency(id);
    answer({ symbol: "Rp", code: "IDR", digits: 0 });
    expect(await first).toEqual({ symbol: "Rp", code: "IDR", digits: 0 });
    expect(await second).toEqual({ symbol: "Rp", code: "IDR", digits: 0 });
    expect(await documentCurrency(id)).toEqual({ symbol: "Rp", code: "IDR", digits: 0 });
    expect(invoke).toHaveBeenCalledTimes(1);
  });
});
