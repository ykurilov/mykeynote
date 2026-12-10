// Полный экран на время окна версий, как у Keynote: окно входит в него и,
// когда окно версий закрыли, возвращается как было. macOS пропускает выход,
// пока идёт вход, — поэтому выход ждёт, когда окно действительно вошло.

export type FullscreenWindow = {
  isFullscreen(): Promise<boolean>;
  setFullscreen(on: boolean): Promise<void>;
  onResized(handler: () => void): Promise<() => void>;
};

/** Сколько ждать конца входа, прежде чем всё равно выйти. */
const ENTER_LIMIT_MS = 3000;

/** Ввести окно в полный экран; вернуть отпускание. */
export function holdFullscreen(win: FullscreenWindow): () => void {
  let released = false;
  let entered: Promise<void> | null = null;
  void win.isFullscreen().then((already) => {
    if (already || released) return;
    entered = untilFullscreen(win);
    void win.setFullscreen(true);
  });
  return () => {
    released = true;
    if (entered) void entered.then(() => win.setFullscreen(false));
  };
}

function untilFullscreen(win: FullscreenWindow): Promise<void> {
  return new Promise((resolve) => {
    let stop: (() => void) | null = null;
    let done = false;
    const finish = () => {
      if (done) return;
      done = true;
      clearTimeout(timer);
      stop?.();
      resolve();
    };
    const timer = setTimeout(finish, ENTER_LIMIT_MS);
    void win.onResized(() => void win.isFullscreen().then((f) => f && finish())).then((u) => (done ? u() : (stop = u)));
  });
}
