/** Дольше этого навигатор не ждёт, пока показ поставит слайд: номер вне колоды показ не меняет. */
export const NAVIGATOR_LEAVE_LIMIT_MS = 400;

/**
 * Закрыть навигатор после «Переход» в тот миг, когда показ поставил новый слайд: как у Keynote 14.5,
 * поле, жёлтая рамка и слайд меняются одним кадром, и полоса уезжает уже от нового слайда.
 * `close` получает номер слайда, к которому шли.
 */
export function closeWithSlide(close: (n: number) => void) {
  let going: number | null = null;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const fire = () => {
    if (going === null) return;
    const n = going;
    going = null;
    clearTimeout(timer);
    close(n);
  };
  return {
    /** Нажат «Переход» к слайду `n`. */
    going(n: number) {
      going = n;
      clearTimeout(timer);
      timer = setTimeout(fire, NAVIGATOR_LEAVE_LIMIT_MS);
    },
    /** Показ поставил слайд. */
    shown: fire,
    cancel() {
      going = null;
      clearTimeout(timer);
    },
  };
}
