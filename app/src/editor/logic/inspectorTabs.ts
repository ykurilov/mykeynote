// Какая вкладка «Формата» открыта у выделения. Как в Keynote 14.5 (замеры k111–k113):
// выбранная вкладка открывается у всех видов объектов, где она есть («Расстановка» у картинки —
// и у фигуры, таблицы, диаграммы); у остальных остаётся их прежняя. Сначала — первая
// («Стиль», у таблицы «Таблица»), и у текстового блока из файла тоже. Только что вставленный
// текстовый блок — на «Тексте» при любой памяти, а память от этого не меняется.
// После перезапуска — снова первые.

/** Выбранные вкладки, последняя — первой, без повторов. */
export function rememberFormatTab<T extends string>(chosen: readonly T[], tab: T): T[] {
  return [tab, ...chosen.filter((t) => t !== tab)];
}

/** Вкладка для показа: у только что вставленного текстового блока — «Текст»; иначе последняя
 *  выбранная из доступных у этого выделения; иначе первая. */
export function shownFormatTab<T extends string>(chosen: readonly T[], available: readonly T[], opts: { insertedTextBox?: boolean } = {}): T {
  if (opts.insertedTextBox && available.includes("text" as T)) return "text" as T;
  return chosen.find((c) => available.includes(c)) ?? available[0];
}
