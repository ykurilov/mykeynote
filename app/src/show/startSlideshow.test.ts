import { beforeEach, describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({ invoke: vi.fn(() => Promise.resolve()) }));

import { invoke } from "@tauri-apps/api/core";
import { useDocument } from "../core/store";
import { DEFAULT_APP_SETTINGS, useAppSettings } from "../prefs/appSettings";
import { startSlideshow } from "./index";

describe("startSlideshow: «Включить экран докладчика в полноэкранном режиме»", () => {
  beforeEach(() => {
    vi.mocked(invoke).mockClear();
    useDocument.setState({ doc: "d1" } as never);
    useAppSettings.setState({ ...DEFAULT_APP_SETTINGS } as never);
  });

  it("по умолчанию показ идёт с экраном докладчика", async () => {
    await startSlideshow();
    expect(invoke).toHaveBeenCalledWith("show_start", expect.objectContaining({ doc: "d1", presenter: true }));
  });

  it("флажок снят — показ без экрана докладчика", async () => {
    useAppSettings.setState({ presenterInFullscreen: false } as never);
    await startSlideshow();
    expect(invoke).toHaveBeenCalledWith("show_start", expect.objectContaining({ presenter: false }));
  });
});
