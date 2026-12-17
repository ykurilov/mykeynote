import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn() }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ message: vi.fn(() => Promise.resolve()) }));

import { invoke } from "@tauri-apps/api/core";
import { message } from "@tauri-apps/plugin-dialog";

import { useDocument } from "../../core/store";
import { saveExportAs } from "./index";
import { initialExport } from "./logic";
import type { DocumentSummary } from "../../bindings/DocumentSummary";

const summary = { id: "d1", title: "Презентация_ИИ-агенты", path: "/Users/me/Мои проекты/Эфир/Презентация_ИИ-агенты.mykey", draft: false } as unknown as DocumentSummary;

describe("«Экспорт › PDF › Сохранить…»", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockReset();
    vi.mocked(message).mockClear();
    useDocument.setState({ summary });
  });

  it("окно сохранения открывается в папке презентации, а PDF пишется по выбранному пути", async () => {
    vi.mocked(invoke).mockResolvedValue("/Users/me/Мои проекты/Эфир/Презентация_ИИ-агенты.pdf");
    const write = vi.fn(() => Promise.resolve(true));
    await saveExportAs(initialExport("pdf"), write);
    expect(invoke).toHaveBeenCalledWith("window_choose_save_path", {
      name: "Презентация_ИИ-агенты.pdf",
      extension: "pdf",
      prompt: "Экспортировать",
      directory: "/Users/me/Мои проекты/Эфир",
    });
    expect(write).toHaveBeenCalledWith(expect.objectContaining({ tab: "pdf" }), "/Users/me/Мои проекты/Эфир/Презентация_ИИ-агенты.pdf");
  });

  it("окно сохранения не открылось — человек видит ошибку, а не тишину", async () => {
    vi.mocked(invoke).mockRejectedValue("панель не открылась");
    const write = vi.fn(() => Promise.resolve(true));
    await saveExportAs(initialExport("pdf"), write);
    expect(write).not.toHaveBeenCalled();
    expect(message).toHaveBeenCalledWith(expect.stringContaining("панель не открылась"), expect.objectContaining({ kind: "error" }));
  });

  it("«Отменить» в окне сохранения — без файла и без сообщений", async () => {
    vi.mocked(invoke).mockResolvedValue(null);
    const write = vi.fn(() => Promise.resolve(true));
    await saveExportAs(initialExport("pdf"), write);
    expect(write).not.toHaveBeenCalled();
    expect(message).not.toHaveBeenCalled();
  });
});
