import { describe, expect, it } from "vitest";

import { latestOnly } from "./latestOnly";

describe("отправка только последней правки", () => {
  it("пока идёт отправка, копит только последнюю и шлёт её следом", async () => {
    const sent: number[] = [];
    let release: () => void = () => {};
    const send = latestOnly(async (n: number) => {
      sent.push(n);
      await new Promise<void>((r) => (release = r));
    });
    void send(1);
    void send(2);
    void send(3);
    expect(sent).toEqual([1]);
    release();
    await new Promise((r) => setTimeout(r, 0));
    expect(sent).toEqual([1, 3]);
    release();
    await send.flush();
    expect(sent).toEqual([1, 3]);
  });
});
