import { afterEach, describe, expect, test, vi } from "vitest";
import type { LineBoxQuery } from "../../bindings/LineBoxQuery";
import type { ParagraphLineBoxes } from "../../bindings/ParagraphLineBoxes";
import { LINE_BOX_CACHE_LIMIT, cachedLineBoxes, loadLineBoxes, onLineBoxes, setLineBoxSource } from "./lineBoxes";

const query = (size: number): LineBoxQuery => ({ style: { fontFamily: "Inter", fontSize: size }, rule: "multiple", value: 1 });
const boxes = (size: number): ParagraphLineBoxes => ({ columnTop: { height: size, baseline: size }, next: { height: size, baseline: size }, natural: size, multiple: 1 });
const answer = async (qs: LineBoxQuery[]) => qs.map((q) => boxes(q.style.fontSize!));

afterEach(() => {
  vi.useRealTimers();
  setLineBoxSource(answer);
});

describe("строки поля у ядра", () => {
  test("ядро не ответило — запрос повторяется, по ответу поле раскладывается заново", async () => {
    vi.useFakeTimers();
    let calls = 0;
    setLineBoxSource(async (qs) => {
      calls++;
      if (calls < 3) throw new Error("ядро занято");
      return answer(qs);
    });
    const relayout = vi.fn();
    const off = onLineBoxes(relayout);
    expect(cachedLineBoxes(query(48))).toBeNull();
    // Пока ответа нет, повторный вопрос не плодит запросов.
    expect(cachedLineBoxes(query(48))).toBeNull();
    await vi.runAllTimersAsync();
    off();
    expect(calls).toBe(3);
    expect(relayout).toHaveBeenCalledTimes(1);
    expect(cachedLineBoxes(query(48))).toEqual(boxes(48));
  });

  test("память ограничена: старые ответы вытесняются первыми", async () => {
    setLineBoxSource(answer);
    const all = Array.from({ length: LINE_BOX_CACHE_LIMIT + 5 }, (_, i) => query(10 + i / 100));
    await loadLineBoxes(all);
    expect(cachedLineBoxes(all[all.length - 1])).toEqual(boxes(all[all.length - 1].style.fontSize!));
    expect(cachedLineBoxes(all[0])).toBeNull();
  });
});
