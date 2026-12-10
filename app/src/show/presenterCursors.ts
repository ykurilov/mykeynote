// Курсоры «тянуть можно только вверх» и «только влево», как у Keynote у предела разделителя.
// В WebKit таких нет (n-resize и w-resize — курсоры рамки окна), поэтому рисуем свои.

const UP_ONLY = "M12 3 6.5 9.5H10.5V14H13.5V9.5H17.5Z M5 15.5H19V18.5H5Z";

const cursor = (rotate: number, fallback: string) => {
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='24' height='24' viewBox='0 0 24 24'><path d='${UP_ONLY}' transform='rotate(${rotate} 12 12)' fill='#000' stroke='#fff' stroke-width='1.5' stroke-linejoin='round' paint-order='stroke'/></svg>`;
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}") 12 12, ${fallback}`;
};

/** Разделитель слайдов у нижнего предела: тянуть можно только вверх. */
export const CURSOR_UP_ONLY = cursor(0, "row-resize");
/** Линия навигатора у правого предела: тянуть можно только влево. */
export const CURSOR_LEFT_ONLY = cursor(-90, "col-resize");
