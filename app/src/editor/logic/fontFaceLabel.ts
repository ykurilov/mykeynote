// Подпись начертания по-русски, как в списках Keynote: «Regular» — «Обычный», «Bold Italic» — «Жирный курсив».
// Значение в списке остаётся системным именем начертания, меняется только то, что видит человек.
const WEIGHTS: Record<string, string> = {
  Thin: "Тонкий",
  "Extra Light": "Сверхсветлый",
  Light: "Светлый",
  Regular: "Обычный",
  Medium: "Средний",
  Semibold: "Полужирный",
  Bold: "Жирный",
  "Extra Bold": "Сверхжирный",
  Black: "Черный",
};

export function fontFaceLabel(name: string): string {
  if (name === "Italic") return "Курсив";
  const italic = name.endsWith(" Italic");
  const base = italic ? name.slice(0, -" Italic".length) : name;
  const ru = WEIGHTS[base];
  if (!ru) return name;
  return italic ? `${ru} курсив` : ru;
}
