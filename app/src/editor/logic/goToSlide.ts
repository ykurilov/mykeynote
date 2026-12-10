// «Слайд › Переход › Слайд…»: номер слайда, как в ленте (с единицы), — его id.
export function slideByNumber(slides: readonly { id: string }[], typed: string): string | null {
  const n = Number(typed.trim());
  return Number.isInteger(n) && n >= 1 && n <= slides.length ? slides[n - 1].id : null;
}
