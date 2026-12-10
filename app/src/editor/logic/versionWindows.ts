// Размеры окон документов в окне версий — по замерам Keynote (кадр экрана 1600 точек
// шириной): оба окна вместе занимают 81,9 % ширины экрана, между ними 1,6 %, под ними —
// подписи и кнопки. Окно не выше 62 % экрана, чтобы снизу осталось место подписям.

export type Size = { width: number; height: number };

const BOTH_WINDOWS = 0.81875;
const GAP = 0.01625;
const MAX_HEIGHT = 0.62;

export function versionWindows(screen: Size, window: Size): Size & { gap: number; scale: number } {
  const gap = screen.width * GAP;
  const aspect = window.height > 0 ? window.width / window.height : 16 / 10;
  let width = (screen.width * BOTH_WINDOWS - gap) / 2;
  let height = width / aspect;
  if (height > screen.height * MAX_HEIGHT) {
    height = screen.height * MAX_HEIGHT;
    width = height * aspect;
  }
  return { width, height, gap, scale: window.width > 0 ? width / window.width : 1 };
}
