// Запись g3 05.12: после «Переход» Keynote 14.5 в одном кадре чистит поле, ставит жёлтую рамку
// и показывает новый слайд, затем полоса уезжает. У нас полоса начинала уезжать по нажатию,
// а слайд выходил на 0,1 с позже: половина отъезда пропадала.
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { closeWithSlide, NAVIGATOR_LEAVE_LIMIT_MS } from "./navigatorLeave";

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

test("навигатор закрывается, когда показ поставил новый слайд, а не по нажатию", () => {
  const close = vi.fn();
  const leave = closeWithSlide(close);
  leave.going(9);
  expect(close).not.toHaveBeenCalled();
  leave.shown();
  expect(close).toHaveBeenCalledExactlyOnceWith(9);
  leave.shown();
  expect(close).toHaveBeenCalledTimes(1);
});

test("смена слайда без перехода из навигатора его не трогает", () => {
  const close = vi.fn();
  closeWithSlide(close).shown();
  expect(close).not.toHaveBeenCalled();
});

test("показ не ответил (номер вне колоды) — навигатор всё равно закрывается", () => {
  const close = vi.fn();
  const leave = closeWithSlide(close);
  leave.going(99);
  vi.advanceTimersByTime(NAVIGATOR_LEAVE_LIMIT_MS - 1);
  expect(close).not.toHaveBeenCalled();
  vi.advanceTimersByTime(1);
  expect(close).toHaveBeenCalledExactlyOnceWith(99);
  leave.shown();
  expect(close).toHaveBeenCalledTimes(1);
});

test("закрытие окна показа снимает ожидание", () => {
  const close = vi.fn();
  const leave = closeWithSlide(close);
  leave.going(3);
  leave.cancel();
  vi.advanceTimersByTime(NAVIGATOR_LEAVE_LIMIT_MS);
  leave.shown();
  expect(close).not.toHaveBeenCalled();
});
