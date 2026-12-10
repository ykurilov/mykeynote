// Нагрузка размывания движения на тяжёлом слайде в настоящем движке (WebKit — как окно показа на macOS):
// каждый кадр показа ищет движущееся и меряет его рамку — это не должно съедать заметную долю кадра.
import { afterEach, expect, it } from "vitest";
import { MotionBlur, movingTargets } from "./motionBlur";

const SVG_NS = "http://www.w3.org/2000/svg";

afterEach(() => {
  document.body.innerHTML = "";
});

function heavySlide(): HTMLElement {
  const frame = document.createElement("div");
  frame.style.cssText = "position:relative;width:960px;height:540px;overflow:hidden";
  const svg = document.createElementNS(SVG_NS, "svg");
  svg.setAttribute("width", "960");
  svg.setAttribute("height", "540");
  // 600 стоящих объектов и 12 действий («Перемещение»), которые показ двигает по кадрам сам.
  for (let i = 0; i < 600; i++) {
    const r = document.createElementNS(SVG_NS, "rect");
    r.setAttribute("x", `${(i * 37) % 940}`);
    r.setAttribute("y", `${(i * 53) % 520}`);
    r.setAttribute("width", "20");
    r.setAttribute("height", "20");
    r.setAttribute("fill", `hsl(${i % 360} 70% 50%)`);
    svg.append(r);
  }
  for (let i = 0; i < 12; i++) {
    const g = document.createElementNS(SVG_NS, "g");
    g.setAttribute("class", "show-action");
    const r = document.createElementNS(SVG_NS, "rect");
    r.setAttribute("width", "40");
    r.setAttribute("height", "40");
    g.append(r);
    svg.append(g);
  }
  frame.append(svg);
  // 24 сборки, идущие анимациями браузера.
  for (let i = 0; i < 24; i++) {
    const d = document.createElement("div");
    d.style.cssText = `position:absolute;left:${i * 30}px;top:${(i * 20) % 500}px;width:30px;height:30px;background:#36c`;
    frame.append(d);
    d.animate([{ transform: "translate(0,0)" }, { transform: "translate(600px,300px)" }], { duration: 60_000 });
  }
  document.body.append(frame);
  return frame;
}

it("тяжёлый слайд (600 объектов, 12 действий, 24 сборки): кадр размывания — меньше 2 мс", () => {
  const frame = heavySlide();
  const blur = new MotionBlur(frame);
  // Цикл кадров запускаем вручную, без rAF, чтобы замерить только свою работу.
  (blur as unknown as { on: boolean }).on = true;
  const actions = [...frame.querySelectorAll<SVGGElement>("g.show-action")];
  const frames = 120;
  let t = 0;
  const begin = performance.now();
  for (let f = 0; f < frames; f++) {
    actions.forEach((g, i) => g.setAttribute("transform", `translate(${f * 6 + i * 50},${f * 3 + i * 30})`));
    t += 1000 / 60;
    blur.frame(t, movingTargets(frame));
  }
  const perFrame = (performance.now() - begin) / frames;
  console.log(`размывание движения: ${perFrame.toFixed(3)} мс на кадр`);
  expect(document.querySelectorAll("filter").length).toBeGreaterThanOrEqual(12);
  expect(perFrame).toBeLessThan(2);
  blur.stop();
  expect(document.querySelectorAll("filter")).toHaveLength(0);
});
