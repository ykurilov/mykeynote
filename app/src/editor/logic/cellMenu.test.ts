import { describe, expect, it, vi } from "vitest";

import type { MenuItem } from "../ui/Popover";
import { cellClipboardMenu } from "./cellMenu";

const noop = { cut: vi.fn(), copy: vi.fn(), paste: vi.fn(), pasteMatchStyle: vi.fn(), clearAll: vi.fn(), toggleWrap: vi.fn() };
const labels = (items: ReturnType<typeof cellClipboardMenu>) => items.map((i) => (typeof i === "string" ? i : i.label));
const item = (items: ReturnType<typeof cellClipboardMenu>, label: string) => items.find((i): i is MenuItem => typeof i !== "string" && i.label === label)!;

describe("нижняя часть меню ячеек, как в Keynote", () => {
  it("порядок: буфер, «Переносить по словам», «Службы»", () => {
    expect(labels(cellClipboardMenu({ canPaste: true, wrap: true }, noop))).toEqual([
      "Вырезать",
      "Скопировать",
      "Вставить",
      "Вставить в текущем стиле",
      "Очистить все",
      "separator",
      "Переносить по словам",
      "separator",
      "Службы",
    ]);
    expect(item(cellClipboardMenu({ canPaste: true, wrap: true }, noop), "Службы").services).toBe(true);
  });

  it("пустой буфер — обе вставки серые", () => {
    const m = cellClipboardMenu({ canPaste: false, wrap: true }, noop);
    expect([item(m, "Вставить").disabled, item(m, "Вставить в текущем стиле").disabled]).toEqual([true, true]);
    const full = cellClipboardMenu({ canPaste: true, wrap: true }, noop);
    expect([item(full, "Вставить").disabled, item(full, "Вставить в текущем стиле").disabled]).toEqual([false, false]);
  });

  it("галочка переноса — когда ячейки переносят слова; пункт переключает перенос", () => {
    const toggleWrap = vi.fn();
    expect(item(cellClipboardMenu({ canPaste: true, wrap: true }, noop), "Переносить по словам").checked).toBe(true);
    const off = cellClipboardMenu({ canPaste: true, wrap: false }, { ...noop, toggleWrap });
    expect(item(off, "Переносить по словам").checked).toBe(false);
    item(off, "Переносить по словам").onSelect!();
    expect(toggleWrap).toHaveBeenCalledWith(true);
  });
});
