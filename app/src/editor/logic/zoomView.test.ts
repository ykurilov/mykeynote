import { describe, expect, test } from "vitest";

import { withZoom, zoomOf } from "./zoomView";

// Масштаб холста хранится в документе (вид окна), как у Keynote.
describe("масштаб в виде документа", () => {
  test("нет записи — «По размеру окна»", () => {
    expect(zoomOf(undefined)).toBe("fit");
    expect(zoomOf({ navigatorHidden: false })).toBe("fit");
    expect(zoomOf({ navigatorHidden: false, zoom: 1.5 })).toBe(1.5);
  });
  test("запись масштаба не трогает ленту слайдов", () => {
    const view = { navigatorWidth: 250, navigatorHidden: true };
    expect(withZoom(view, 2)).toEqual({ navigatorWidth: 250, navigatorHidden: true, zoom: 2 });
    expect(withZoom({ ...view, zoom: 2 }, "fit")).toEqual(view);
  });
});
