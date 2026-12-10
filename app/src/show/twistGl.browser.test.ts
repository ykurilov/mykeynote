// «Кручение» на WebGL в настоящем браузере: прямая слайда на скрученной ленте — гладкая кривая без излома,
// и слой показа превращается в картинку со всем, что на нём видно, без «грязного» холста.
import { afterEach, describe, expect, test } from "vitest";

import { rasterizeLayer, warmSlideImages } from "./slideRaster";
import { Animator, createLayer, prepareTwistIncoming, prepareTwistOutgoing, releaseTwist, takePreparedIncoming, takePreparedOutgoing } from "./stage";
import { twistGlAvailable, twistView } from "./twistGl";
import { releaseWarmScene } from "./sceneGl";
import { buildSchedule, hiddenAfter, type SlideSchedule } from "./schedule";
import { build, shapeObject, slide, textObject } from "./testSlides";
import type { SlideObject } from "../core/types";

const size = { width: 480, height: 270 };
let host: HTMLElement | null = null;

afterEach(() => {
  host?.remove();
  host = null;
});

function mount(): HTMLElement {
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: `${size.width}px`, height: `${size.height}px` });
  document.body.appendChild(host);
  return host;
}

/** Белый слайд с чёрной горизонталью на высоте `y` пикселей. */
function lineSlide(y: number, colour = "#000"): HTMLCanvasElement {
  const c = document.createElement("canvas");
  c.width = size.width;
  c.height = size.height;
  const g = c.getContext("2d")!;
  g.fillStyle = "#fff";
  g.fillRect(0, 0, c.width, c.height);
  g.fillStyle = colour;
  g.fillRect(0, y - 1, c.width, 2);
  return c;
}

/** Пиксели холста WebGL сразу после рисования (до того, как браузер их сбросит). */
function pixels(canvas: HTMLCanvasElement): Uint8Array {
  const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl")) as WebGLRenderingContext;
  const out = new Uint8Array(canvas.width * canvas.height * 4);
  gl.readPixels(0, 0, canvas.width, canvas.height, gl.RGBA, gl.UNSIGNED_BYTE, out);
  return out;
}

describe("«Кручение» на WebGL", () => {
  test("в начале холст — старый слайд, в конце — новый", () => {
    expect(twistGlAvailable()).toBe(true);
    const stage = mount();
    const view = twistView(stage, lineSlide(60), lineSlide(200), "left", 3.3, size, 1)!;
    expect(view).not.toBeNull();
    const canvas = stage.querySelector("canvas")!;
    const at = (px: Uint8Array, x: number, y: number) => px[((canvas.height - 1 - y) * canvas.width + x) * 4];
    view.draw(0);
    let px = pixels(canvas);
    expect(at(px, 240, 60)).toBeLessThan(80);
    expect(at(px, 240, 200)).toBeGreaterThan(200);
    view.draw(1);
    px = pixels(canvas);
    expect(at(px, 240, 200)).toBeLessThan(80);
    expect(at(px, 240, 60)).toBeGreaterThan(200);
    view.dispose();
    expect(stage.querySelector("canvas")).toBeNull();
  });

  test("прямая слайда в середине пути — гладкая кривая: без ступенек и изломов", () => {
    expect(twistGlAvailable()).toBe(true);
    const stage = mount();
    const view = twistView(stage, lineSlide(40), lineSlide(40, "#fff"), "left", 3.3, size, 1)!;
    const canvas = stage.querySelector("canvas")!;
    view.draw(0.4);
    const px = pixels(canvas);
    // Середина тёмной линии в каждом столбце экрана: тёмная полоска не толще 6 пикселей со светлой лентой сверху и снизу
    // (чёрный фон за лентой — не линия). Середина — по весу темноты, с точностью до долей пикселя.
    const lum = (x: number, y: number) => px[((canvas.height - 1 - y) * canvas.width + x) * 4];
    const centre: number[] = [];
    for (let x = 0; x < canvas.width; x++) {
      let found = NaN;
      for (let y = 1; y < canvas.height - 8 && Number.isNaN(found); y++) {
        if (lum(x, y - 1) < 110 || lum(x, y) >= 110) continue;
        let end = y;
        while (end < canvas.height - 1 && lum(x, end) < 110) end++;
        if (end - y > 6) continue;
        let sum = 0, weight = 0;
        for (let k = y - 1; k <= end; k++) {
          const dark = Math.max(0, lum(x, y - 1) - lum(x, k));
          sum += dark * k;
          weight += dark;
        }
        if (weight > 0) found = sum / weight;
      }
      centre.push(found);
    }
    // Вторая разность по соседним столбцам: у гладкой кривой она мала, ступенька или излом дают скачок.
    let worst = 0, counted = 0;
    for (let x = 2; x < centre.length - 2; x++) {
      const d = centre[x - 1] - 2 * centre[x] + centre[x + 1];
      if (Number.isFinite(d)) {
        worst = Math.max(worst, Math.abs(d));
        counted++;
      }
    }
    expect(counted).toBeGreaterThan(canvas.width * 0.5);
    expect(worst).toBeLessThan(1.5);
    view.dispose();
  });

  test("слой показа — в картинку: скрытая обёртка не видна, вложенная картинка видна, холст не «грязный»", async () => {
    const layer = document.createElement("div");
    // Зелёный квадрат 2×2 как PNG.
    const c = document.createElement("canvas");
    c.width = c.height = 2;
    const g = c.getContext("2d")!;
    g.fillStyle = "#00ff00";
    g.fillRect(0, 0, 2, 2);
    const green = c.toDataURL("image/png");
    layer.innerHTML = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#ffffff"/>`
      + `<g class="show-build" data-hidden=""><rect x="0" y="0" width="960" height="540" fill="#ff0000"/></g>`
      + `<g class="show-build" id="faded"><rect x="960" y="540" width="960" height="540" fill="#0000ff"/></g>`
      + `<image href="${green}" x="960" y="0" width="960" height="540" preserveAspectRatio="none"/></svg>`;
    document.body.appendChild(layer);
    // Итог анимации шага — только в анимации с заливкой, не в атрибутах.
    const fade = layer.querySelector("#faded")!.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 10, fill: "both" });
    fade.finish();
    const img = await rasterizeLayer(layer, size, 1);
    layer.remove();
    const canvas = document.createElement("canvas");
    canvas.width = size.width;
    canvas.height = size.height;
    const g2 = canvas.getContext("2d")!;
    g2.drawImage(img, 0, 0);
    const at = (x: number, y: number) => [...g2.getImageData(x, y, 1, 1).data.slice(0, 3)];
    expect(at(100, 60)).toEqual([255, 255, 255]);
    expect(at(360, 60)).toEqual([0, 255, 0]);
    expect(at(360, 200)).toEqual([255, 255, 255]);
  });

  test("переход «Кручение» в показе идёт холстом WebGL поверх скрытых слоёв и в конце всё убирает", async () => {
    const stage = mount();
    const layer = (fill: string) => {
      const el = document.createElement("div");
      el.className = "show-layer";
      Object.assign(el.style, { position: "absolute", inset: "0" });
      el.innerHTML = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080" style="display:block;width:100%;height:100%"><rect width="1920" height="1080" fill="${fill}"/></svg>`;
      stage.appendChild(el);
      return el;
    };
    const outgoing = layer("#ff0000"), incoming = layer("#0000ff");
    const animator = new Animator();
    const done = animator.playTransition(stage, outgoing, incoming, { effect: { type: "twist", direction: "left", tilt: 3.3 }, durationMs: 800, trigger: { type: "onClick" } });
    await new Promise<void>((r) => {
      const wait = () => (stage.querySelector("canvas") ? r() : requestAnimationFrame(wait));
      wait();
    });
    expect(outgoing.style.visibility).toBe("hidden");
    expect(incoming.style.visibility).toBe("hidden");
    await done;
    expect(stage.querySelector("canvas")).toBeNull();
    expect(outgoing.style.visibility).toBe("");
    expect(incoming.style.visibility).toBe("");
  });

  test("щелчок во время «Кручения» на WebGL доигрывает переход сразу", async () => {
    const stage = mount();
    const layer = () => {
      const el = document.createElement("div");
      Object.assign(el.style, { position: "absolute", inset: "0" });
      el.innerHTML = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#888"/></svg>`;
      stage.appendChild(el);
      return el;
    };
    const animator = new Animator();
    const done = animator.playTransition(stage, layer(), layer(), { effect: { type: "twist", direction: "right", tilt: 3.3 }, durationMs: 60_000, trigger: { type: "onClick" } });
    animator.finishAll();
    await done;
    expect(stage.querySelector("canvas")).toBeNull();
  });

  test("крупная картинка уменьшается до своего места на экране и рисуется верно", async () => {
    const c = document.createElement("canvas");
    c.width = 3000;
    c.height = 2000;
    const g = c.getContext("2d")!;
    g.fillStyle = "#ff0000";
    g.fillRect(0, 0, 1500, 2000);
    g.fillStyle = "#0000ff";
    g.fillRect(1500, 0, 1500, 2000);
    const big = URL.createObjectURL(await new Promise<Blob>((r) => c.toBlob((b) => r(b!), "image/png")));
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#fff"/><image href="${big}" x="0" y="0" width="960" height="640" preserveAspectRatio="none"/></svg>`;
    await warmSlideImages(svg, 0.25);
    const layer = document.createElement("div");
    layer.innerHTML = svg;
    document.body.appendChild(layer);
    const img = await rasterizeLayer(layer, size, 1);
    layer.remove();
    URL.revokeObjectURL(big);
    const out = document.createElement("canvas");
    out.width = size.width;
    out.height = size.height;
    const g2 = out.getContext("2d")!;
    g2.drawImage(img, 0, 0);
    const at = (x: number, y: number) => [...g2.getImageData(x, y, 1, 1).data.slice(0, 3)];
    expect(at(60, 80)).toEqual([255, 0, 0]);
    expect(at(180, 80)).toEqual([0, 0, 255]);
    expect(at(400, 200)).toEqual([255, 255, 255]);
  });

  test("потеря контекста WebGL посреди ленты заканчивает переход, следующий получает новый контекст", async () => {
    const stage = mount();
    const layer = () => {
      const el = document.createElement("div");
      Object.assign(el.style, { position: "absolute", inset: "0" });
      el.innerHTML = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#888"/></svg>`;
      stage.appendChild(el);
      return el;
    };
    const outgoing = layer(), incoming = layer();
    const done = new Animator().playTransition(stage, outgoing, incoming, { effect: { type: "twist", direction: "left", tilt: 3.3 }, durationMs: 60_000, trigger: { type: "onClick" } });
    const canvas = await new Promise<HTMLCanvasElement>((r) => {
      const wait = () => {
        const c = stage.querySelector("canvas");
        if (c) r(c);
        else requestAnimationFrame(wait);
      };
      wait();
    });
    const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl")) as WebGLRenderingContext;
    gl.getExtension("WEBGL_lose_context")!.loseContext();
    await done;
    expect(stage.querySelector("canvas")).toBeNull();
    expect(outgoing.style.visibility).toBe("");
    expect(twistGlAvailable()).toBe(true);
  });

  test("выход из показа отпускает контекст WebGL", () => {
    expect(twistGlAvailable()).toBe(true);
    const stage = mount();
    const view = twistView(stage, lineSlide(10), lineSlide(20), "left", 3.3, size, 1)!;
    const canvas = stage.querySelector("canvas")!;
    view.dispose();
    releaseTwist();
    const gl = (canvas.getContext("webgl2") ?? canvas.getContext("webgl")) as WebGLRenderingContext;
    expect(gl.isContextLost()).toBe(true);
    expect(twistGlAvailable()).toBe(true);
  });

  test("входящий слайд растрируется заранее, одна картинка — на один переход", async () => {
    const stage = mount();
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#00ff00"/></svg>`;
    const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    await prepareTwistIncoming(svg, schedule, stage);
    const layer = createLayer(svg, schedule, hiddenAfter(schedule, 0), 0);
    const other = createLayer(svg.replace("#00ff00", "#ff0000"), schedule, hiddenAfter(schedule, 0), 0);
    expect(takePreparedIncoming(other, size, 1)).toBeNull();
    const image = takePreparedIncoming(layer, size, 1);
    expect(image).not.toBeNull();
    const c = document.createElement("canvas");
    c.width = size.width;
    c.height = size.height;
    const g = c.getContext("2d")!;
    g.drawImage(image!, 0, 0);
    expect([...g.getImageData(10, 10, 1, 1).data.slice(0, 3)]).toEqual([0, 255, 0]);
    expect(takePreparedIncoming(layer, size, 1)).toBeNull();
  });

  test("недоделанную заготовку щелчок не ждёт: снимет слайд заново", () => {
    const stage = mount();
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#0000ff"/></svg>`;
    const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    void prepareTwistIncoming(svg, schedule, stage);
    const layer = createLayer(svg, schedule, hiddenAfter(schedule, 0), 0);
    expect(takePreparedIncoming(layer, size, 1)).toBeNull();
  });

  test("уходящий слайд в конечном состоянии снимается заранее — только для своего слоя", async () => {
    const stage = mount();
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#00ff00"/></svg>`;
    const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    const layer = createLayer(svg, schedule, hiddenAfter(schedule, 0), 0);
    const same = createLayer(svg, schedule, hiddenAfter(schedule, 0), 0);
    await prepareTwistOutgoing(layer, svg, schedule, stage);
    expect(takePreparedOutgoing(same, size, 1)).toBeNull();
    const image = takePreparedOutgoing(layer, size, 1);
    expect(image).not.toBeNull();
    const c = document.createElement("canvas");
    c.width = size.width;
    c.height = size.height;
    const g = c.getContext("2d")!;
    g.drawImage(image!, 0, 0);
    expect([...g.getImageData(10, 10, 1, 1).data.slice(0, 3)]).toEqual([0, 255, 0]);
    expect(takePreparedOutgoing(layer, size, 1)).toBeNull();
  });

  test("заготовка уходящего совпадает со снимком живого слоя после всех шагов: появление, поворот с масштабом, затемнение", async () => {
    const stage = mount();
    const at = (o: SlideObject, x: number, y: number, w: number, h: number): SlideObject => ({ ...o, frame: { x, y, width: w, height: h, rotation: 0 }, opacity: 1 });
    const deckSlide = slide("s", {
      objects: [at(shapeObject("a"), 100, 100, 400, 300), at(shapeObject("b"), 800, 200, 400, 400), at(textObject("t", ["раз", "два"]), 100, 600, 1200, 300)],
      builds: [
        build("a", { durationMs: 80 }),
        build("b", { phase: "action", effect: { type: "rotate", degrees: 30, acceleration: "none" }, durationMs: 80 }),
        build("b", { phase: "action", effect: { type: "resize", percent: 60, acceleration: "none" }, durationMs: 80 }),
        build("t", { delivery: "byHighlightedParagraph", durationMs: 80 }),
      ],
    });
    const schedule = buildSchedule(deckSlide);
    expect(schedule.steps.length).toBeGreaterThanOrEqual(4);
    expect(schedule.steps.some((st) => st.dims?.length)).toBe(true);
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#fff"/>
      <g data-object-id="a"><rect x="100" y="100" width="400" height="300" fill="#d33"/></g>
      <g data-object-id="b"><rect x="800" y="200" width="400" height="400" fill="#36c"/></g>
      <g data-object-id="t"><rect data-paragraph="0" x="100" y="600" width="1200" height="120" fill="#111"/><rect data-paragraph="1" x="100" y="760" width="1200" height="120" fill="#2a2"/></g></svg>`;
    const live = createLayer(svg, schedule, hiddenAfter(schedule, 0), 0);
    stage.appendChild(live);
    const animator = new Animator();
    for (let i = 0; i < schedule.steps.length; i++) {
      await Promise.all([animator.playStep(live, schedule.steps[i], { width: 1920, height: 1080 }), animator.playActions(live, schedule, i)]);
    }
    const draw = (image: CanvasImageSource) => {
      const c = document.createElement("canvas");
      c.width = size.width;
      c.height = size.height;
      const g = c.getContext("2d")!;
      g.drawImage(image, 0, 0);
      return g.getImageData(0, 0, size.width, size.height).data;
    };
    const liveShot = draw(await rasterizeLayer(live, size, 1));
    await prepareTwistOutgoing(live, svg, schedule, stage);
    const ready = takePreparedOutgoing(live, size, 1);
    expect(ready).not.toBeNull();
    const preparedShot = draw(ready!);
    let off = 0;
    for (let i = 0; i < liveShot.length; i += 4) {
      const d = Math.max(Math.abs(liveShot[i] - preparedShot[i]), Math.abs(liveShot[i + 1] - preparedShot[i + 1]), Math.abs(liveShot[i + 2] - preparedShot[i + 2]));
      if (d > 24) off++;
    }
    // Края фигур сглаживаются чуть по-разному — допустимо доли процента.
    expect(off / (size.width * size.height)).toBeLessThan(0.003);
    // Сам итог: красный виден, синий повёрнут (угол ушёл с места), первый пункт приглушён.
    const px = (x: number, y: number) => [...preparedShot.slice((y * size.width + x) * 4, (y * size.width + x) * 4 + 3)];
    expect(px(75, 62)[0]).toBeGreaterThan(180);
    expect(px(Math.round(805 / 4), Math.round(205 / 4))).toEqual([255, 255, 255]);
    expect(px(150, Math.round(650 / 4))[0]).toBeGreaterThan(120);
  });

  test("заготовка устаревает: правка слайда, новое расписание, другой размер", async () => {
    const stage = mount();
    const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="#00ff00"/></svg>`;
    const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    await prepareTwistIncoming(svg, schedule, stage);
    const edited = createLayer(svg.replace("#00ff00", "#ff0000"), schedule, hiddenAfter(schedule, 0), 0);
    const rescheduled: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    const otherSchedule = createLayer(svg, rescheduled, hiddenAfter(rescheduled, 0), 0);
    const layer = createLayer(svg, schedule, hiddenAfter(schedule, 0), 0);
    expect(takePreparedIncoming(edited, size, 1)).toBeNull();
    expect(takePreparedIncoming(otherSchedule, size, 1)).toBeNull();
    expect(takePreparedIncoming(layer, { width: 640, height: 360 }, 1)).toBeNull();
    expect(takePreparedIncoming(layer, size, 2)).toBeNull();
    await prepareTwistOutgoing(layer, svg, schedule, stage);
    expect(takePreparedOutgoing(layer, { width: 640, height: 360 }, 1)).toBeNull();
    expect(takePreparedOutgoing(layer, size, 1)).not.toBeNull();
  });

  test("отказ WebGL запоминается на весь показ, новый показ пробует снова", () => {
    releaseTwist();
    const original = HTMLCanvasElement.prototype.getContext;
    HTMLCanvasElement.prototype.getContext = (() => null) as typeof original;
    try {
      expect(twistGlAvailable()).toBe(false);
    } finally {
      HTMLCanvasElement.prototype.getContext = original;
    }
    expect(twistGlAvailable()).toBe(false);
    releaseTwist();
    expect(twistGlAvailable()).toBe(true);
  });
  test("до щелчка картинки следующего перехода уже в видеокарте, холст наготове скрыт; щелчок берёт их, выход отпускает", async () => {
    releaseTwist();
    const stage = mount();
    const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    const svg = (fill: string) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="${fill}"/></svg>`;
    const outgoing = createLayer(svg("#ff0000"), schedule, hiddenAfter(schedule, 0), 0);
    stage.appendChild(outgoing);
    await prepareTwistOutgoing(outgoing, svg("#ff0000"), schedule, stage);
    await prepareTwistIncoming(svg("#0000ff"), schedule, stage);
    const ready = stage.querySelector("canvas");
    expect(ready).not.toBeNull();
    expect(ready!.style.visibility).toBe("hidden");
    expect([ready!.width, ready!.height]).toEqual([size.width, size.height]);
    const incoming = createLayer(svg("#0000ff"), schedule, hiddenAfter(schedule, 0), 0);
    stage.appendChild(incoming);
    const animator = new Animator();
    const notes: string[] = [];
    animator.note = (line) => notes.push(line);
    await animator.playTransition(stage, outgoing, incoming, { effect: { type: "droplet" }, durationMs: 300, trigger: { type: "onClick" } });
    expect(notes.some((n) => n.startsWith("капля: видеокарта") && n.includes("(заранее)"))).toBe(true);
    expect(stage.querySelector("canvas")).toBeNull();
    // Заготовка без щелчка (выход из показа) — холст уходит со сцены.
    const again = createLayer(svg("#00ff00"), schedule, hiddenAfter(schedule, 0), 0);
    stage.appendChild(again);
    await prepareTwistOutgoing(again, svg("#00ff00"), schedule, stage);
    await prepareTwistIncoming(svg("#ffffff"), schedule, stage);
    expect(stage.querySelector("canvas")).not.toBeNull();
    releaseTwist();
    expect(stage.querySelector("canvas")).toBeNull();
  });
  test("заготовка видеокарты пропала, а закрытые растры остались — щелчок снимает слайды заново и идёт на WebGL", async () => {
    releaseTwist();
    const stage = mount();
    const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
    const svg = (fill: string) => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1920 1080"><rect width="1920" height="1080" fill="${fill}"/></svg>`;
    const outgoing = createLayer(svg("#ff0000"), schedule, hiddenAfter(schedule, 0), 0);
    stage.appendChild(outgoing);
    await prepareTwistOutgoing(outgoing, svg("#ff0000"), schedule, stage);
    await prepareTwistIncoming(svg("#0000ff"), schedule, stage);
    expect(stage.querySelector("canvas")).not.toBeNull();
    releaseWarmScene();
    const incoming = createLayer(svg("#0000ff"), schedule, hiddenAfter(schedule, 0), 0);
    stage.appendChild(incoming);
    const animator = new Animator();
    const notes: string[] = [];
    animator.note = (line) => notes.push(line);
    await animator.playTransition(stage, outgoing, incoming, { effect: { type: "droplet" }, durationMs: 300, trigger: { type: "onClick" } });
    const pictures = notes.find((n) => n.startsWith("капля: картинки слайдов"));
    expect(pictures).toBeDefined();
    expect(pictures).not.toContain("заранее");
    expect(pictures).not.toContain("кусками");
    expect(notes.some((n) => n.startsWith("капля: движение"))).toBe(true);
  });
});
