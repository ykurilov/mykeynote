// Четыре вида новой таблицы из окошка кнопки «Таблица», как у Keynote:
// с заголовками строки и столбца, только со строкой заголовка, без заголовков, с итогами.

export type TableKind = "headers" | "basic" | "plain" | "sums";

export type TableKindInfo = {
  kind: TableKind;
  /** Подпись образца (у Keynote — имя кнопки образца). */
  label: string;
  /** Столбцы и строки образца в окошке. */
  sampleColumns: number;
  sampleRows: number;
  headerRows: number;
  headerColumns: number;
  footerRows: number;
};

/** По порядку образцов на странице Keynote: слева направо, сверху вниз. */
export const TABLE_KINDS: readonly TableKindInfo[] = [
  { kind: "headers", label: "Таблица верхних колонтитулов", sampleColumns: 4, sampleRows: 4, headerRows: 1, headerColumns: 1, footerRows: 0 },
  { kind: "basic", label: "Основная таблица", sampleColumns: 3, sampleRows: 4, headerRows: 1, headerColumns: 0, footerRows: 0 },
  { kind: "plain", label: "Простая таблица", sampleColumns: 3, sampleRows: 3, headerRows: 0, headerColumns: 0, footerRows: 0 },
  { kind: "sums", label: "Таблица сумм", sampleColumns: 4, sampleRows: 5, headerRows: 1, headerColumns: 1, footerRows: 1 },
];

export const tableKind = (kind: TableKind): TableKindInfo => TABLE_KINDS.find((k) => k.kind === kind) ?? TABLE_KINDS[0];
