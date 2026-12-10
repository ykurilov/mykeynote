// Слайд показа — в картинку для WebGL, без снимка экрана: SVG слоя со всем, что на нём сейчас видно
// (обёртки появлений, позы действий, итоги анимаций шагов), с картинками внутри — сам браузер растрирует его.

type Size = { width: number; height: number };

const SVG_NS = "http://www.w3.org/2000/svg";
const XLINK_NS = "http://www.w3.org/1999/xlink";
/** Те же правила, что в show.css: стили страницы в картинку не попадают. */
const LAYER_STYLE = ".show-build[data-hidden],.show-build[data-lifted]{visibility:hidden}";
/** Свойства, которые оставляют на объектах доигранные анимации (заливка «both» держит итог, в атрибутах его нет). */
const ANIMATED = ["opacity", "transform", "transform-origin", "transform-box", "visibility", "filter"] as const;

/** Картинка внутри SVG-картинки не грузится по ссылке, только вложенная (data:). Фото с камеры (4000×3000) браузер
 *  разжимал бы целиком на каждом переходе — дольше секунды, поэтому вкладываем копию размером с её место на экране. */
/** Готовые data:-строки по адресу и размеру: самые давние вытесняются, когда строк больше `maxBytes` символов
 *  (≈ байт: data: — ASCII) или больше `maxEntries` записей. Объём строки известен, когда она готова. */
export class InlineCache {
  private entries = new Map<string, { value: Promise<string>; bytes: number }>();
  private total = 0;

  constructor(
    private readonly maxBytes: number,
    private readonly maxEntries: number,
  ) {}

  get bytes(): number {
    return this.total;
  }

  has(key: string): boolean {
    return this.entries.has(key);
  }

  get(key: string): Promise<string> | undefined {
    const e = this.entries.get(key);
    if (!e) return undefined;
    this.entries.delete(key);
    this.entries.set(key, e);
    return e.value;
  }

  set(key: string, value: Promise<string>): void {
    this.drop(key);
    const e = { value, bytes: 0 };
    this.entries.set(key, e);
    value.then(
      (s) => {
        if (this.entries.get(key) !== e) return;
        e.bytes = s.length;
        this.total += e.bytes;
        this.evict(key);
      },
      () => {
        if (this.entries.get(key) === e) this.entries.delete(key);
      },
    );
    this.evict(key);
  }

  private drop(key: string): void {
    const e = this.entries.get(key);
    if (!e) return;
    this.total -= e.bytes;
    this.entries.delete(key);
  }

  /** Вытеснять с самых давних, пока не уложимся; `keep` — только что добавленная, её не трогаем. */
  private evict(keep: string): void {
    for (const key of [...this.entries.keys()]) {
      if (this.total <= this.maxBytes && this.entries.size <= this.maxEntries) return;
      if (key !== keep) this.drop(key);
    }
  }
}

const inlined = new InlineCache(96 * 1024 * 1024, 48);
const SMALLEST_SIDE = 256;

/** Наибольшая сторона картинки на экране, вверх до степени двойки: одна копия служит соседним размерам. */
function sideBucket(pixels: number): number {
  if (!Number.isFinite(pixels) || pixels <= 0) return Infinity;
  return Math.max(SMALLEST_SIDE, 2 ** Math.ceil(Math.log2(pixels)));
}

/** Сколько пикселей нужно каждой картинке слайда при `pixelScale` пикселей экрана на точку слайда. */
export function imageNeeds(svg: string | Element, pixelScale: number): Map<string, number> {
  const root = typeof svg === "string" ? new DOMParser().parseFromString(svg, "image/svg+xml").documentElement : svg;
  const needs = new Map<string, number>();
  for (const img of root.querySelectorAll("image")) {
    const href = img.getAttribute("href") ?? img.getAttributeNS(XLINK_NS, "href");
    if (!href) continue;
    const side = Math.max(Number(img.getAttribute("width")), Number(img.getAttribute("height")));
    const need = sideBucket(side * pixelScale);
    needs.set(href, Math.max(needs.get(href) ?? 0, need));
  }
  return needs;
}

function dataUrl(blob: Blob): Promise<string> {
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });
}

async function shrunk(href: string, side: number): Promise<string> {
  const r = await fetch(href);
  if (!r.ok) throw new Error(`${r.status} ${href}`);
  const blob = await r.blob();
  if (!Number.isFinite(side) || !blob.type.startsWith("image/") || blob.type === "image/svg+xml") return dataUrl(blob);
  const bitmap = await createImageBitmap(blob);
  const k = side / Math.max(bitmap.width, bitmap.height);
  if (k >= 1) {
    bitmap.close();
    return dataUrl(blob);
  }
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.round(bitmap.width * k));
  canvas.height = Math.max(1, Math.round(bitmap.height * k));
  const g = canvas.getContext("2d")!;
  g.imageSmoothingQuality = "high";
  g.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  // Фото — снова JPEG (мало весит), остальное — PNG: сохраняет прозрачность.
  return blob.type === "image/jpeg" ? canvas.toDataURL("image/jpeg", 0.92) : canvas.toDataURL("image/png");
}

function inline(href: string, side: number): Promise<string> {
  const key = `${side} ${href}`;
  const hit = inlined.get(key);
  if (hit) return hit;
  const p = shrunk(href, side);
  inlined.set(key, p);
  return p;
}

/** Заранее подготовить картинки слайда (пока идёт предыдущий): переход потом не ждёт разжатия фото. */
export function warmSlideImages(svg: string, pixelScale: number): Promise<void> {
  const needs = [...imageNeeds(svg, pixelScale)];
  return Promise.all(needs.map(([href, side]) => inline(href, side).catch(() => ""))).then(() => undefined);
}

/** SVG слоя как самостоятельный документ размером `pixels`: со стилями анимаций и вложенными картинками. */
export async function layerSvg(layer: HTMLElement, pixels: Size): Promise<string> {
  const source = layer.querySelector(":scope > svg");
  if (!source) throw new Error("слой без svg");
  const copy = source.cloneNode(true) as SVGSVGElement;
  const from = [source, ...source.querySelectorAll("*")];
  const to = [copy, ...copy.querySelectorAll("*")];
  const index = new Map(from.map((el, i) => [el, i]));
  for (const anim of layer.getAnimations({ subtree: true })) {
    const target = (anim.effect as KeyframeEffect | null)?.target;
    const i = target ? index.get(target) : undefined;
    if (i === undefined) continue;
    const cs = getComputedStyle(target!);
    const style = (to[i] as SVGElement).style;
    for (const prop of ANIMATED) style.setProperty(prop, cs.getPropertyValue(prop));
  }
  const style = document.createElementNS(SVG_NS, "style");
  style.textContent = LAYER_STYLE;
  copy.insertBefore(style, copy.firstChild);
  copy.setAttribute("width", String(pixels.width));
  copy.setAttribute("height", String(pixels.height));
  copy.setAttribute("preserveAspectRatio", "none");
  copy.style.removeProperty("width");
  copy.style.removeProperty("height");
  const viewBox = source.getAttribute("viewBox")?.split(/[\s,]+/).map(Number);
  const pixelScale = viewBox?.[2] ? pixels.width / viewBox[2] : 1;
  const needs = imageNeeds(copy, pixelScale);
  await Promise.all(
    [...copy.querySelectorAll("image")].map(async (img) => {
      const href = img.getAttribute("href") ?? img.getAttributeNS(XLINK_NS, "href");
      if (!href) return;
      const data = await inline(href, needs.get(href) ?? Infinity);
      img.removeAttributeNS(XLINK_NS, "href");
      img.setAttribute("href", data);
    }),
  );
  return new XMLSerializer().serializeToString(copy);
}

/** Картинка слоя размером `size × scale` пикселей, уже растрированная: передача в видеокарту — простое копирование.
 *  SVG-картинку браузер растрирует только при рисовании — это было бы в кадре перехода (≈100 мс на тяжёлом слайде). */
export async function rasterizeLayer(layer: HTMLElement, size: Size, scale: number): Promise<ImageBitmap | HTMLImageElement> {
  const pixels = { width: Math.max(1, Math.round(size.width * scale)), height: Math.max(1, Math.round(size.height * scale)) };
  const svg = await layerSvg(layer, pixels);
  const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  try {
    const img = new Image(pixels.width, pixels.height);
    img.src = url;
    await img.decode();
    const bitmap = await createImageBitmap(img).catch(() => null);
    if (!bitmap) return img;
    // Разжатая картинка SVG — ещё полный экран в памяти: снимок уже есть, она не нужна до сборки мусора.
    img.removeAttribute("src");
    return bitmap;
  } finally {
    URL.revokeObjectURL(url);
  }
}
