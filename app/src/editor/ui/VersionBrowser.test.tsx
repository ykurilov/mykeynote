// @vitest-environment happy-dom
// «Файл › Вернуть к версии › Просмотреть все версии…», как у Keynote: слева нынешний
// документ, справа выбранная версия, оба целым окном редактора; «Восстановить»
// возвращает её, «Готово» и Esc — выход без изменений.
import { act, createElement } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, describe, expect, it, vi } from "vitest";

let versions = [
  { id: "3000", savedAt: 3000 },
  { id: "2000", savedAt: 2000 },
  { id: "1000", savedAt: 1000 },
];
const defaultInvoke = async (cmd: string, args?: { version?: string }): Promise<unknown> => {
  if (cmd === "doc_versions") return versions;
  if (cmd === "version_preview_open") return `p-${args?.version}`;
  return undefined;
};
const invoke = vi.fn(defaultInvoke);
vi.mock("@tauri-apps/api/core", () => ({ invoke: (cmd: string, args?: unknown) => invoke(cmd, args as { version?: string }) }));

import { VersionBrowser } from "./VersionBrowser";

(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;

let root: Root | null = null;
const onClose = vi.fn();
const mount = async () => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  root = createRoot(host);
  await act(async () => root!.render(createElement(VersionBrowser, { doc: "d1", name: "План.mykey", slide: "s2", windowSize: { width: 1440, height: 900 }, onClose })));
};
const button = (text: string) => [...document.querySelectorAll("button")].find((b) => b.textContent === text);
const calls = (cmd: string) => invoke.mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const frameDoc = (pane: string) => {
  const src = document.querySelector<HTMLIFrameElement>(`.versions__pane--${pane} iframe`)?.getAttribute("src");
  return src ? new URLSearchParams(src.split("?")[1]) : null;
};
const shownVersion = () => frameDoc("version")?.get("doc")?.replace(/^p-/, "");
const opened = () => calls("version_preview_open").map((a) => (a as { version: string }).version);
const closed = () => calls("version_preview_close").map((a) => (a as { preview: string }).preview);

afterEach(() => {
  act(() => root?.unmount());
  root = null;
  document.body.innerHTML = "";
  invoke.mockClear();
  invoke.mockImplementation(defaultInvoke);
  onClose.mockClear();
  versions = [
    { id: "3000", savedAt: 3000 },
    { id: "2000", savedAt: 2000 },
    { id: "1000", savedAt: 1000 },
  ];
});

describe("окно версий", () => {
  it("рядом с нынешним документом — последняя версия, на шкале — все", async () => {
    await mount();
    expect(frameDoc("current")?.get("view")).toBe("preview");
    expect(frameDoc("current")?.get("doc")).toBe("d1");
    expect(frameDoc("current")?.get("slide")).toBe("s2");
    expect(shownVersion()).toBe("3000");
    expect(document.querySelectorAll(".versions__tick")).toHaveLength(3);
  });

  it("щелчок по шкале и стрелка вверх показывают более старую версию", async () => {
    await mount();
    await act(async () => (document.querySelectorAll<HTMLElement>(".versions__tick")[2]).click());
    expect(shownVersion()).toBe("1000");
    await act(async () => document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true })));
    expect(shownVersion()).toBe("2000");
    await act(async () => document.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowUp", bubbles: true })));
    expect(shownVersion()).toBe("1000");
  });

  it("стрелки у стопки листают версии и гаснут на краях", async () => {
    await mount();
    const earlier = () => document.querySelector<HTMLButtonElement>('button[aria-label="Более ранняя версия"]')!;
    const later = () => document.querySelector<HTMLButtonElement>('button[aria-label="Более поздняя версия"]')!;
    expect(later().disabled).toBe(true);
    await act(async () => earlier().click());
    await act(async () => earlier().click());
    expect(shownVersion()).toBe("1000");
    expect(earlier().disabled).toBe(true);
    await act(async () => later().click());
    expect(shownVersion()).toBe("2000");
  });

  it("«Восстановить» возвращает выбранную версию и закрывает окно", async () => {
    await mount();
    await act(async () => (document.querySelectorAll<HTMLElement>(".versions__tick")[1]).click());
    await act(async () => button("Восстановить")!.click());
    expect(calls("doc_restore_version")).toEqual([{ doc: "d1", version: "2000" }]);
    expect(onClose).toHaveBeenCalled();
  });

  it("«Готово» и Esc закрывают без изменений", async () => {
    await mount();
    await act(async () => button("Готово")!.click());
    await act(async () => document.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true })));
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(calls("doc_restore_version")).toEqual([]);
  });

  it("версий нет — так и сказано, восстанавливать нечего", async () => {
    versions = [];
    await mount();
    expect(document.querySelector(".versions__empty")?.textContent).toContain("Версий");
    expect(button("Восстановить")).toBeUndefined();
  });

  it("ошибка загрузки списка версий видна", async () => {
    invoke.mockImplementationOnce(async () => {
      throw "нет доступа к папке версий";
    });
    await mount();
    expect(document.querySelector("[role=alert]")?.textContent).toContain("нет доступа к папке версий");
  });

  it("ошибка открытия версии видна, и версия не запрашивается заново на каждую загрузку", async () => {
    invoke.mockImplementation(async (cmd: string, args?: { version?: string }) => {
      if (cmd === "doc_versions") return versions;
      if (cmd === "version_preview_open" && args?.version === "3000") throw "файл версии повреждён";
      if (cmd === "version_preview_open") return `p-${args?.version}`;
      return undefined;
    });
    await mount();
    expect(document.querySelector(".versions__pane--version [role=alert]")?.textContent).toContain("файл версии повреждён");
    await act(async () => (document.querySelectorAll<HTMLElement>(".versions__tick")[1]).click());
    await act(async () => (document.querySelectorAll<HTMLElement>(".versions__tick")[2]).click());
    await act(async () => (document.querySelectorAll<HTMLElement>(".versions__tick")[0]).click());
    expect(opened().sort()).toEqual(["1000", "2000", "3000"]);
  });

  it("ошибка «Восстановить» видна, окно остаётся открытым", async () => {
    invoke.mockImplementation(async (cmd: string, args?: { version?: string }) => {
      if (cmd === "doc_versions") return versions;
      if (cmd === "version_preview_open") return `p-${args?.version}`;
      if (cmd === "doc_restore_version") throw "диск только для чтения";
      return undefined;
    });
    await mount();
    await act(async () => button("Восстановить")?.click());
    expect(document.querySelector(".versions__error")?.textContent).toContain("диск только для чтения");
    expect(onClose).not.toHaveBeenCalled();
  });

  it("окно документа — редактор в масштабе окна версий", async () => {
    await mount();
    const frame = document.querySelector<HTMLIFrameElement>(".versions__pane--current iframe")!;
    expect(frame.style.width).toBe("1440px");
    expect(frame.style.height).toBe("900px");
    expect(frame.style.transform).toMatch(/^scale\(0\.\d+\)$/);
  });

  it("открытые для показа версии закрываются: лишние сразу, остальные — с окном версий", async () => {
    versions = [6, 5, 4, 3, 2, 1].map((n) => ({ id: `${n}000`, savedAt: n * 1000 }));
    await mount();
    for (let i = 1; i < versions.length; i++) await act(async () => (document.querySelectorAll<HTMLElement>(".versions__tick")[i]).click());
    expect(opened()).toEqual(["6000", "5000", "4000", "3000", "2000", "1000"]);
    expect(closed()).toEqual(["p-6000", "p-5000"]);
    act(() => root?.unmount());
    root = null;
    expect(closed().sort()).toEqual(["p-1000", "p-2000", "p-3000", "p-4000", "p-5000", "p-6000"]);
  });

  it("обои рабочего стола — фоном окна версий", async () => {
    invoke.mockImplementation(async (cmd: string, args?: { version?: string }) => {
      if (cmd === "versions_backdrop") return "data:image/jpeg;base64,AAAA";
      return defaultInvoke(cmd, args);
    });
    await mount();
    expect(document.querySelector<HTMLElement>(".versions__backdrop")?.style.backgroundImage).toContain("data:image/jpeg;base64,AAAA");
  });

  it("в шапке каждой половины — название окна документа", async () => {
    await mount();
    const titles = [...document.querySelectorAll(".versions__title")].map((t) => t.textContent);
    expect(titles).toEqual(["План.mykey", "План.mykey"]);
  });

  it("на шкале подписан только день — над его версиями", async () => {
    const day = 24 * 3600 * 1000;
    const now = Date.now();
    versions = [now - 1000, now - 2000, now - day - 1000].map((t) => ({ id: String(t), savedAt: t }));
    await mount();
    const labels = [...document.querySelectorAll(".versions__tick")].map((t) => t.querySelector(".versions__tick-label")?.textContent ?? null);
    expect(labels).toEqual([null, "Сегодня", "Вчера"]);
  });
});
