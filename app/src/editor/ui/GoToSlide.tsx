// Окно «Слайд…» (⌃⌘G): ввести номер слайда и перейти к нему. Esc закрывает.
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { useDocument } from "../../core/store";
import { goToSlide } from "../actions";
import { slideByNumber } from "../logic/goToSlide";
import type { Slide } from "../../bindings/Slide";

let opened = false;
const listeners = new Set<() => void>();
const setOpened = (v: boolean) => {
  opened = v;
  listeners.forEach((f) => f());
};
const subscribe = (f: () => void) => {
  listeners.add(f);
  return () => void listeners.delete(f);
};

/** Открыть окно «Слайд…». */
export function askGoToSlide() {
  setOpened(true);
}

export function GoToSlideHost() {
  const open = useSyncExternalStore(subscribe, () => opened);
  return open ? createPortal(<GoToSlide onClose={() => setOpened(false)} />, document.body) : null;
}

// Постоянный пустой список: новый `[]` в селекторе на каждый вызов зацикливает React.
const NO_SLIDES: readonly Slide[] = [];

function GoToSlide({ onClose }: { onClose: () => void }) {
  const slides = useDocument((s) => s.presentation?.slides ?? NO_SLIDES);
  const [typed, setTyped] = useState("");
  const input = useRef<HTMLInputElement>(null);
  const target = slideByNumber(slides, typed);
  useEffect(() => input.current?.focus(), []);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === "Escape" && onClose();
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);
  const go = () => {
    if (!target) return;
    onClose();
    goToSlide(target);
  };
  return (
    <div className="layout-dialog__backdrop" onPointerDown={(e) => e.target === e.currentTarget && onClose()}>
      <form className="layout-dialog" role="dialog" aria-modal="true" aria-label="Перейти к слайду" onSubmit={(e) => (e.preventDefault(), go())}>
        <h2 className="layout-dialog__title">Перейти к слайду</h2>
        <label className="layout-dialog__field">
          Номер слайда (1–{slides.length})
          <input ref={input} inputMode="numeric" value={typed} onChange={(e) => setTyped(e.target.value)} />
        </label>
        <div className="layout-dialog__buttons">
          <button type="button" onClick={onClose}>
            Отменить
          </button>
          <button type="submit" className="layout-dialog__primary" disabled={!target}>
            Перейти
          </button>
        </div>
      </form>
    </div>
  );
}
