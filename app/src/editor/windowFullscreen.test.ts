import { describe, expect, it } from "vitest";
import { fullscreenBand, subscribeCover } from "./windowFullscreen";

// Замер Keynote в полном экране (Mac, светлая тема): меню 30 + строка заголовка 28 —
// системная полоса закрывает 58 точек; шапка опускается на 46, её низ — на 100.
describe("fullscreenBand", () => {
  it("menu hidden: nothing moves, nothing is clipped", () => {
    expect(fullscreenBand({ fullscreen: true, cover: 0, toolbarHidden: false })).toEqual({ toolbarShift: 0, navigatorClip: 0, workspaceClip: 0 });
  });

  it("menu revealed: toolbar drops under the title row and the band hides thumbnails and canvas", () => {
    // Лента начинается на 12, холст — под шапкой 54: всё выше 100 закрыто полосой.
    expect(fullscreenBand({ fullscreen: true, cover: 58, toolbarHidden: false })).toEqual({ toolbarShift: 46, navigatorClip: 88, workspaceClip: 46 });
  });

  it("menu revealed with the toolbar hidden: only the title row covers the page", () => {
    expect(fullscreenBand({ fullscreen: true, cover: 58, toolbarHidden: true })).toEqual({ toolbarShift: 0, navigatorClip: 58, workspaceClip: 58 });
  });

  it("ordinary window: the title row is part of the window, no band", () => {
    expect(fullscreenBand({ fullscreen: false, cover: 58, toolbarHidden: false })).toEqual({ toolbarShift: 0, navigatorClip: 0, workspaceClip: 0 });
  });
});

describe("subscribeCover", () => {
  it("asks the window for the current cover only after the listener is in place", async () => {
    // Страницу перезагрузили при выехавшем меню: окно пришлёт 58 только по просьбе.
    const log: string[] = [];
    let deliver: (c: number) => void = () => {};
    const got: number[] = [];
    await subscribeCover(
      async (on) => {
        deliver = on;
        log.push("listen");
        return () => {};
      },
      async () => {
        log.push("ask");
        deliver(58);
      },
      (c) => got.push(c),
    );
    expect(log).toEqual(["listen", "ask"]);
    expect(got).toEqual([58]);
  });
});
