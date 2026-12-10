// Подписи над текущим и следующим слайдом в окне докладчика, как в Keynote.

export type CaptionInput = {
  /** Номер текущего слайда с нуля; null — показ ещё не начался. */
  current: number | null;
  /** Что покажется следующим: тот же слайд (очередная анимация) или другой; null — конец. */
  upcoming: { slide: number; sameSlide: boolean } | null;
  total: number;
  /** Сколько анимаций осталось на текущем слайде. */
  buildsLeft: number;
};

export function paneCaptions({ current, upcoming, total, buildsLeft }: CaptionInput): { current: string; next: string } {
  if (current === null) return { current: "Текущий слайд", next: "Следующий слайд" };
  const of = (n: number) => `слайд ${n + 1} из ${total}`;
  const next = buildsLeft > 0 && upcoming?.sameSlide ? `Анимаций осталось: ${buildsLeft}` : upcoming ? `Следующий: ${of(upcoming.slide)}` : "Конец слайд-шоу";
  return { current: `Текущий: ${of(current)}`, next };
}
