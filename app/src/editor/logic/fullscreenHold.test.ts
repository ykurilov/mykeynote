// Окно версий уходит на весь экран и, закрываясь, возвращает окно как было.
// Закрыли, пока окно ещё входит в полный экран, — выход ждёт конца входа:
// иначе macOS пропустит выход и окно останется на весь экран.
import { describe, expect, it, vi } from "vitest";
import { holdFullscreen, type FullscreenWindow } from "./fullscreenHold";

function fakeWindow(startFullscreen = false) {
  let fullscreen = startFullscreen;
  let onResize: (() => void) | null = null;
  const win: FullscreenWindow & { finishEntering: () => void } = {
    isFullscreen: vi.fn(async () => fullscreen),
    setFullscreen: vi.fn(async () => {}),
    onResized: vi.fn(async (cb: () => void) => {
      onResize = cb;
      return () => (onResize = null);
    }),
    finishEntering: () => {
      fullscreen = true;
      onResize?.();
    },
  };
  return win;
}
const settle = () => new Promise((r) => setTimeout(r, 0));

describe("полный экран на время окна версий", () => {
  it("входит и, закрываясь, выходит", async () => {
    const win = fakeWindow();
    const release = holdFullscreen(win);
    await settle();
    expect(win.setFullscreen).toHaveBeenCalledWith(true);
    win.finishEntering();
    await settle();
    release();
    await settle();
    expect(win.setFullscreen).toHaveBeenLastCalledWith(false);
  });

  it("закрыли во время входа — выход после того, как окно вошло", async () => {
    const win = fakeWindow();
    const release = holdFullscreen(win);
    await settle();
    release();
    await settle();
    expect(win.setFullscreen).not.toHaveBeenCalledWith(false);
    win.finishEntering();
    await settle();
    await settle();
    expect(win.setFullscreen).toHaveBeenLastCalledWith(false);
  });

  it("окно уже было на весь экран — так и остаётся", async () => {
    const win = fakeWindow(true);
    const release = holdFullscreen(win);
    await settle();
    release();
    await settle();
    expect(win.setFullscreen).not.toHaveBeenCalled();
  });
});
