// Частые правки (перетаскивание, ввод) — ядру уходит только последняя из
// накопившихся, пока предыдущая ещё обрабатывается.
export interface LatestOnly<T> {
  (value: T): Promise<void>;
  /** Дождаться, пока уйдёт всё накопленное. */
  flush(): Promise<void>;
}

export function latestOnly<T>(
  send: (value: T) => Promise<unknown>,
): LatestOnly<T> {
  let running: Promise<void> | null = null;
  let pending: { value: T } | null = null;

  const pump = async () => {
    while (pending) {
      const { value } = pending;
      pending = null;
      try {
        await send(value);
      } catch {
        // Ошибку показывает тот, кто отправляет (store.execute).
      }
    }
    running = null;
  };

  const fn = ((value: T) => {
    pending = { value };
    if (!running) running = pump();
    return running;
  }) as LatestOnly<T>;
  fn.flush = async () => {
    while (running) await running;
  };
  return fn;
}
