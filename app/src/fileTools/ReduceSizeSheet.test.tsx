// @vitest-environment happy-dom
import { act, createElement } from "react";
import { createRoot } from "react-dom/client";
import { describe, expect, it, vi } from "vitest";

import type { ReduceFileSizeOptions } from "../bindings/ReduceFileSizeOptions";
import { ReduceSizeSheet } from "./ReduceSizeSheet";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

describe("ReduceSizeSheet", () => {
  it("Esc закрывает лист, даже пока размер ещё считается", async () => {
    const onClose = vi.fn();
    const actions = { estimate: () => new Promise<never>(() => {}), reduceThis: vi.fn(), reduceCopy: vi.fn() };
    const host = document.body.appendChild(document.createElement("div"));
    const root = createRoot(host);
    await act(async () => root.render(createElement(ReduceSizeSheet, { actions, onClose })));
    const copy = [...host.querySelectorAll("button")].find((b) => b.textContent === "Уменьшить копию");
    expect(copy?.disabled).toBe(true);
    await act(async () => {
      document.body.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }));
    });
    expect(onClose).toHaveBeenCalledTimes(1);
    act(() => root.unmount());
    host.remove();
  });

  it("пересчитывает оценку при смене формата и отключает «Качество фильма» для «Сохранить исходный формат»", async () => {
    const seen: ReduceFileSizeOptions[] = [];
    const reduceThis = vi.fn(async () => {});
    const actions = {
      estimate: vi.fn(async (opts: ReduceFileSizeOptions) => {
        seen.push(opts);
        return { current: 5_000_000, reduced: opts.movieFormat === "hevc" ? 2_000_000 : 3_000_000, images: 0, movies: 1, audio: 0 };
      }),
      reduceThis,
      reduceCopy: vi.fn(async () => {}),
    };
    const host = document.body.appendChild(document.createElement("div"));
    const root = createRoot(host);
    await act(async () => root.render(createElement(ReduceSizeSheet, { actions, onClose: vi.fn() })));

    const quality = host.querySelector("select[aria-label='Качество фильма']") as HTMLSelectElement;
    expect(quality.disabled).toBe(false);
    expect(quality.value).toBe("1080p");

    const radios = [...host.querySelectorAll("input[type='radio']")] as HTMLInputElement[];
    expect(radios).toHaveLength(3);

    // «Сохранить исходный формат» отключает список «Качество фильма».
    await act(async () => radios[2].click());
    expect(quality.disabled).toBe(true);

    // «Видео высокой эффективности (HEVC)» возвращает список и передаёт hevc + 720p в reduceThis.
    await act(async () => radios[1].click());
    expect(quality.disabled).toBe(false);
    await act(async () => {
      quality.value = "720p";
      quality.dispatchEvent(new Event("change", { bubbles: true }));
    });

    const reduceBtn = [...host.querySelectorAll("button")].find((b) => b.textContent === "Уменьшить этот файл") as HTMLButtonElement;
    expect(reduceBtn.disabled).toBe(false);
    await act(async () => reduceBtn.click());

    expect(reduceThis).toHaveBeenCalledWith({
      shrinkImages: true,
      trimMedia: true,
      movieFormat: "hevc",
      movieQuality: "720p",
    });
    expect(seen.length).toBeGreaterThanOrEqual(4);
    act(() => root.unmount());
    host.remove();
  });
});
