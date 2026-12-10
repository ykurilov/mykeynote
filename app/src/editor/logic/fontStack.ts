/** Шрифты поля: как в mk-render, нет шрифта — встроенный Inter. И у объекта, и у куска текста. */
export function fontStack(family: string): string {
  return `"${family.replace(/"/g, "")}", "Inter", "MyKeynote Inter", sans-serif`;
}
