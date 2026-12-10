// Полоска окна показа «В окне»: видна, пока курсор над окном и двигался
// недавно; прячется, когда курсор ушёл из окна или замер.

export interface HoverChrome {
  /** Курсор двинулся над окном. */
  move(): void;
  /** Курсор ушёл из окна. */
  leave(): void;
  dispose(): void;
}

export function createHoverChrome(onChange: (visible: boolean) => void, idleMs = 2500): HoverChrome {
  let visible = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const set = (v: boolean) => {
    if (v === visible) return;
    visible = v;
    onChange(v);
  };
  return {
    move() {
      set(true);
      clearTimeout(timer);
      timer = setTimeout(() => set(false), idleMs);
    },
    leave() {
      clearTimeout(timer);
      set(false);
    },
    dispose() {
      clearTimeout(timer);
    },
  };
}

/** Щелчок листает слайд, если он левой кнопкой и не по полоске окна. */
export function clickTurnsSlide(button: number, target: Pick<Element, "closest"> | null): boolean {
  return button === 0 && !target?.closest?.(".show-strip");
}
