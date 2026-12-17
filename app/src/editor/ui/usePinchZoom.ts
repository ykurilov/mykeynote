// Щипок двумя пальцами на трекпаде меняет масштаб холста, как в Keynote (замер на Keynote 14.5):
// плавно, без ступеней списка «Масштаб», в пределах 10%–400%, середина окна стоит на месте.
// WKWebView шлёт щипок событиями gesturestart/gesturechange/gestureend (scale — с начала щипка),
// Chromium и новые WebKit — колёсиком с ⌃. Обработчики гасят масштаб всей страницы.
import { useEffect, useRef, type RefObject } from "react";

import { pinchZoom, wheelPinchScale } from "../logic/pinchZoom";
import { setZoom } from "../zoom";

type GestureLike = Event & { scale?: number };

/** Колёсико с ⌃ позже этого — новый щипок: масштаб документа к этому времени уже пришёл. */
const WHEEL_PINCH_GAP_MS = 300;

/** Щипок на холсте `hostRef`; `scale` — масштаб, с которым слайд показан сейчас (у «По размеру окна» — свой). */
export function usePinchZoom(hostRef: RefObject<HTMLElement | null>, scale: number, mounted: unknown) {
  const shown = useRef(scale);
  shown.current = scale;
  useEffect(() => {
    const el = hostRef.current;
    if (!el) return;
    let gestureFrom: number | null = null;
    let wheelTarget = 0;
    let wheelAt = -Infinity;

    const zoomTo = (zoom: number) => {
      if (Math.abs(zoom - shown.current) > 1e-6) void setZoom(zoom);
    };
    const onGestureStart = (e: GestureLike) => {
      e.preventDefault();
      gestureFrom = shown.current;
    };
    const onGestureChange = (e: GestureLike) => {
      e.preventDefault();
      gestureFrom ??= shown.current;
      zoomTo(pinchZoom(gestureFrom, e.scale ?? 1));
    };
    const onGestureEnd = (e: GestureLike) => {
      e.preventDefault();
      gestureFrom = null;
    };
    const onWheel = (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      if (gestureFrom !== null) return;
      const now = performance.now();
      const from = now - wheelAt < WHEEL_PINCH_GAP_MS ? wheelTarget : shown.current;
      wheelAt = now;
      wheelTarget = pinchZoom(from, wheelPinchScale(e.deltaY));
      zoomTo(wheelTarget);
    };

    el.addEventListener("gesturestart", onGestureStart);
    el.addEventListener("gesturechange", onGestureChange);
    el.addEventListener("gestureend", onGestureEnd);
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => {
      el.removeEventListener("gesturestart", onGestureStart);
      el.removeEventListener("gesturechange", onGestureChange);
      el.removeEventListener("gestureend", onGestureEnd);
      el.removeEventListener("wheel", onWheel);
    };
  }, [hostRef, mounted]);
}
