// «Отражение» на WebGL в настоящем браузере: чёрный потолок, стены-слайды и пол, отражающий их тусклее.
import { afterEach, expect, test } from "vitest";

import { confettiScene, dropletScene, irisScene, pageFlipScene } from "./glFlat";
import { doorScene, flopScene, reflectionScene } from "./glScenes";
import { sceneGlAvailable, sceneView } from "./sceneGl";

const size = { width: 480, height: 270 };

// Счёт живых картинок видеокарты: dispose должен отдавать всё, что взял переход.
let liveTextures = 0;
for (const proto of [WebGLRenderingContext.prototype, WebGL2RenderingContext.prototype]) {
  const create = proto.createTexture, remove = proto.deleteTexture;
  proto.createTexture = function (this: WebGLRenderingContext) {
    liveTextures++;
    return create.call(this);
  };
  proto.deleteTexture = function (this: WebGLRenderingContext, t: WebGLTexture | null) {
    if (t) liveTextures--;
    return remove.call(this, t);
  };
}
// Счёт созданных контекстов: холст с программой должен жить весь показ.
let liveContexts = 0;
const getContext = HTMLCanvasElement.prototype.getContext;
HTMLCanvasElement.prototype.getContext = function (this: HTMLCanvasElement, ...args: Parameters<HTMLCanvasElement["getContext"]>) {
  if (String(args[0]).startsWith("webgl")) liveContexts++;
  return (getContext as (...a: unknown[]) => RenderingContext | null).apply(this, args);
} as HTMLCanvasElement["getContext"];
let host: HTMLElement | null = null;
afterEach(() => {
  host?.remove();
  host = null;
});

function white(): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = size.width;
  c.height = size.height;
  const g = c.getContext("2d")!;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, c.width, c.height);
  return c;
}

test("«Отражение» на середине: потолок чёрный, стена светлая, пол — её тусклое отражение", () => {
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  const view = sceneView(host, white(), white(), (t) => reflectionScene("left", t, size), size, 1)!;
  expect(view).not.toBeNull();
  const canvas = host.querySelector("canvas")!;
  view.draw(0.5);
  const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl")) as WebGLRenderingContext;
  const px = new Uint8Array(canvas.width * canvas.height * 4);
  gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, px);
  const at = (x: number, y: number) => px[((canvas.height - 1 - y) * canvas.width + x) * 4];
  const ceiling = at(240, 8), wall = at(320, 135), floor = at(320, 255);
  expect(ceiling).toBeLessThan(10);
  expect(wall).toBeGreaterThan(150);
  expect(floor).toBeGreaterThan(15);
  expect(floor).toBeLessThan(wall * 0.6);
  view.dispose();
});

function pixels(canvas: HTMLCanvasElement): (x: number, y: number) => number {
  const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl")) as WebGLRenderingContext;
  // Размер запоминается сразу: после dispose общий холст может сменить размер.
  const { width, height } = canvas;
  const px = new Uint8Array(width * height * 4);
  gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, px);
  return (x, y) => px[((height - 1 - y) * width + x) * 4];
}

test("«Дверь-вертушка» на 30 % и 90 %: середина створки светлая, у пола — её тусклое отражение", () => {
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  const view = sceneView(host, white(), white(), (t) => doorScene("left", true, t, size), size, 1)!;
  expect(view).not.toBeNull();
  const canvas = host.querySelector("canvas")!;
  for (const t of [0.3, 0.9]) {
    view.draw(t);
    const at = pixels(canvas);
    // Середина створки (на 30 % — правая, повёрнутая; на 90 % — почти во весь кадр) не чёрная.
    expect(at(size.width / 2, size.height / 4), `створка на ${t}`).toBeGreaterThan(150);
    expect(at(Math.round(size.width * 0.75), size.height / 2), `створка на ${t}`).toBeGreaterThan(150);
  }
  // На 30 % слева внизу виден пол: отражение стены темнее самой стены, но не чёрное. К 90 % пол уходит из кадра.
  view.draw(0.3);
  const at = pixels(canvas);
  const x = Math.round(size.width * 0.15);
  const wall = at(x, Math.round(size.height * 0.6));
  const floor = at(x, size.height - 2);
  expect(wall).toBeGreaterThan(200);
  expect(floor).toBeLessThan(wall);
  expect(floor).toBeGreaterThan(wall * 0.5);
  view.dispose();
});

test("«Дверь-вертушка» 10 раз подряд: после dispose картинок на видеокарте не остаётся", () => {
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  const before = liveTextures;
  for (let run = 0; run < 10; run++) {
    const view = sceneView(host, white(), white(), (t) => doorScene(run % 2 ? "right" : "left", run % 3 === 0, t, size), size, 1)!;
    expect(view).not.toBeNull();
    for (const t of [0, 0.3, 0.6, 1]) view.draw(t);
    expect(liveTextures).toBe(before + 2);
    view.dispose();
    expect(liveTextures).toBe(before);
  }
  expect(host.querySelector("canvas")).toBeNull();
});

test("проверка доступности WebGL не пересоздаёт холст, взятый сценой под другое сглаживание", () => {
  host = document.createElement("div");
  document.body.appendChild(host);
  // Сцена больше порога сглаживания, окно теста — меньше: у сцены и окна разное сглаживание.
  const big = { width: 2240, height: 1260 };
  const first = sceneView(host, white(), white(), (t) => reflectionScene("left", t, big), big, 2)!;
  const canvas = host.querySelector("canvas");
  first.dispose();
  const contexts = liveContexts;
  expect(sceneGlAvailable()).toBe(true);
  const second = sceneView(host, white(), white(), (t) => reflectionScene("left", t, big), big, 2)!;
  expect(host.querySelector("canvas")).toBe(canvas);
  expect(liveContexts).toBe(contexts);
  second.dispose();
});

function filled(color: string): HTMLCanvasElement {
  const c = white();
  const g = c.getContext("2d")!;
  g.fillStyle = color;
  g.fillRect(0, 0, c.width, c.height);
  return c;
}

/** Нарисовать сцену на доле пути `t`: красный канал холста по точке. */
function drawn(from: string, to: string, scene: (t: number) => ReturnType<typeof irisScene>, t: number) {
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  const view = sceneView(host, filled(from), filled(to), scene, size, 1)!;
  expect(view).not.toBeNull();
  view.draw(t);
  const at = pixels(host.querySelector("canvas")!);
  const all: number[] = [];
  for (let y = 0; y < size.height; y += 3) for (let x = 0; x < size.width; x += 3) all.push(at(x, y));
  view.dispose();
  return { at, all };
}

test("«Диафрагма» на середине: в центре новый слайд, в углу старый, между ними мягкий край", () => {
  const { at, all } = drawn("#000", "#fff", (t) => irisScene(false, t, size), 0.5);
  expect(at(240, 135)).toBeGreaterThan(250);
  expect(at(2, 2)).toBeLessThan(5);
  expect(all.some((v) => v > 60 && v < 200)).toBe(true);
});

test("«Конфетти»: тёмные места слайда — тёмные крошки, светлые плашмя — светлые; под ними новый", () => {
  const grey = drawn("#808080", "#000", (t) => confettiScene(false, t, size), 0.3).all;
  expect(grey.some((v) => v > 10)).toBe(true);
  expect(Math.max(...grey)).toBeLessThan(100);
  const light = drawn("#fff", "#000", (t) => confettiScene(false, t, size), 0.3).all;
  expect(Math.max(...light)).toBeGreaterThan(150);
});

test("«Конфетти» (режим 5): чёрная плитка на белом — на 0,40/0,70 вокруг нет угольных крошек, а сама плитка чистая", () => {
  const slideWithTile = () => {
    const c = filled("#fff");
    const g = c.getContext("2d")!;
    g.fillStyle = "#000";
    g.fillRect(size.width / 2 - 24, size.height / 2 - 24, 48, 48);
    return c;
  };
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  const view = sceneView(host, slideWithTile(), slideWithTile(), (t) => confettiScene(false, t, size), size, 1)!;
  expect(view).not.toBeNull();
  const canvas = host.querySelector("canvas")!;
  const [bx0, bx1, by0, by1] = [size.width / 2 - 24, size.width / 2 + 24, size.height / 2 - 24, size.height / 2 + 24];

  const ringStats = () => {
    const at = pixels(canvas);
    let minR = 255, pitchBlack = 0;
    for (let y = by0 - 54; y < by1 + 54; y++) {
      for (let x = bx0 - 54; x < bx1 + 54; x++) {
        if (x >= bx0 - 6 && x < bx1 + 6 && y >= by0 - 6 && y < by1 + 6) continue;
        const r = at(x, y);
        if (r < minR) minR = r;
        if (r < 60) pitchBlack++;
      }
    }
    return { minR, pitchBlack, at };
  };

  // На 0,40 вокруг плитки нет угольно-чёрных точек (< 60).
  view.draw(0.4);
  const s40 = ringStats();
  expect(s40.pitchBlack, `t=0.40 minR=${s40.minR}`).toBe(0);

  // На 0,70 тёмные осколки снаружи плитки не темнее обычного фона белого конфетти (на 480×270 пара
  // наложившихся белых осколков ребром даёт 138; без dark_fade чёрные крошки падают < 110),
  // а внутри самой чёрной плитки нет светлой «мохнатости» (средняя яркость < 12).
  view.draw(0.7);
  const s70 = ringStats();
  expect(s70.pitchBlack, `t=0.70 minR=${s70.minR}`).toBe(0);
  expect(s70.minR, "t=0.70 без dark_fade чёрные крошки у плитки темнее 135").toBeGreaterThanOrEqual(135);
  let insideSum = 0, insideCount = 0;
  for (let y = by0; y < by1; y++) {
    for (let x = bx0; x < bx1; x++) {
      insideSum += s70.at(x, y);
      insideCount++;
    }
  }
  expect(insideSum / insideCount).toBeLessThan(12);
  view.dispose();
});

test("«Перелистывание» на 75 %: у угла уже новый слайд, у дальнего края старый, оборот страницы бледный", () => {
  const { at, all } = drawn("#000", "#fff", (t) => pageFlipScene("left", t, size), 0.75);
  expect(at(476, 266)).toBeGreaterThan(250);
  expect(at(3, 3)).toBeLessThan(5);
  expect(all.some((v) => v > 60 && v < 200)).toBe(true);
});

test("«Капля»: в начале — старый слайд, к концу — новый, посередине волны дают перепады яркости", () => {
  expect(Math.max(...drawn("#000", "#fff", (t) => dropletScene(t, size), 0.02).all)).toBeLessThan(60);
  const mid = drawn("#000", "#fff", (t) => dropletScene(t, size), 0.4).all;
  expect(Math.max(...mid) - Math.min(...mid)).toBeGreaterThan(20);
  expect(Math.min(...drawn("#000", "#fff", (t) => dropletScene(t, size), 0.98).all)).toBeGreaterThan(200);
});

test("«Зеркальное отображение» «Вниз»: у сгиба тень створки, внизу старый слайд, в конце весь кадр — новый", () => {
  const { at } = drawn("#fff", "#000", (t) => flopScene("down", t, size), 0.5);
  expect(at(240, 268)).toBeGreaterThan(240);
  expect(at(240, 137)).toBeLessThan(at(240, 268) * 0.5);
  expect(Math.max(...drawn("#fff", "#000", (t) => flopScene("down", t, size), 1).all)).toBeLessThan(10);
});

test("плоские сцены 10 раз подряд: после dispose картинок на видеокарте не остаётся", () => {
  const scenes = [
    (t: number) => irisScene(false, t, size),
    (t: number) => dropletScene(t, size),
    (t: number) => confettiScene(false, t, size),
    (t: number) => pageFlipScene("left", t, size),
    (t: number) => flopScene("down", t, size),
  ];
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  const before = liveTextures;
  for (let run = 0; run < 10; run++) {
    const view = sceneView(host, white(), white(), scenes[run % scenes.length], size, 1)!;
    expect(view).not.toBeNull();
    for (const t of [0, 0.3, 0.6, 1]) view.draw(t);
    expect(liveTextures).toBeGreaterThan(before);
    view.dispose();
    expect(liveTextures, `сцена ${run % scenes.length}`).toBe(before);
  }
  expect(host.querySelector("canvas")).toBeNull();
});
