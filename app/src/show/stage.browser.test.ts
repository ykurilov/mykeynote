// Память показа: законченные анимации кусков перехода не должны держать удалённые копии слайда.
// WebKit хранит анимацию с заливкой «both» на шкале документа, пока её не отменят, — а с ней и всю копию слайда.
import { afterEach, expect, test } from "vitest";

import { Animator, createLayer, releaseTwist } from "./stage";
import type { SlideSchedule } from "./schedule";

const schedule: SlideSchedule = { steps: [], initiallyHidden: [], actors: new Map() };
const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 480 270"><rect width="480" height="270" fill="#36c"/></svg>`;
let host: HTMLElement | null = null;
const animate = Element.prototype.animate;

const getContext = HTMLCanvasElement.prototype.getContext;

afterEach(() => {
  Element.prototype.animate = animate;
  HTMLCanvasElement.prototype.getContext = getContext;
  releaseTwist();
  host?.remove();
  host = null;
});

// «Зеркальное отображение» идёт на WebGL; кусками — только запасной путь без WebGL: его и проверяем.
test("после «Зеркального отображения» кусками (без WebGL) анимации удалённых кусков отменены", async () => {
  releaseTwist();
  HTMLCanvasElement.prototype.getContext = (() => null) as typeof getContext;
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: "480px", height: "270px" });
  document.body.appendChild(host);
  const outgoing = createLayer(svg, schedule, new Set());
  const incoming = createLayer(svg.replace("#36c", "#d33"), schedule, new Set());
  host.append(outgoing, incoming);
  const made: { el: Element; anim: Animation }[] = [];
  Element.prototype.animate = function (this: Element, ...args: Parameters<Element["animate"]>) {
    const anim = animate.apply(this, args);
    made.push({ el: this, anim });
    return anim;
  };
  await new Animator().playTransition(host, outgoing, incoming, { effect: { type: "flop", direction: "down" }, durationMs: 120, trigger: { type: "onClick" } });
  const removed = made.filter(({ el }) => !el.isConnected);
  expect(removed.length).toBeGreaterThan(0);
  expect(removed.map(({ anim }) => anim.playState)).toEqual(removed.map(() => "idle"));
});

test("после «Зеркального отображения» на WebGL холст сцены убран со сцены, слои снова видны", async () => {
  releaseTwist();
  host = document.createElement("div");
  Object.assign(host.style, { position: "relative", width: "480px", height: "270px" });
  document.body.appendChild(host);
  const outgoing = createLayer(svg, schedule, new Set());
  const incoming = createLayer(svg.replace("#36c", "#d33"), schedule, new Set());
  host.append(outgoing, incoming);
  const notes: string[] = [];
  const animator = new Animator();
  animator.note = (line) => notes.push(line);
  await animator.playTransition(host, outgoing, incoming, { effect: { type: "flop", direction: "down" }, durationMs: 120, trigger: { type: "onClick" } });
  expect(notes.some((n) => n.startsWith("зеркальное отображение: движение"))).toBe(true);
  expect(host.querySelector("canvas")).toBeNull();
  expect([outgoing.style.visibility, incoming.style.visibility]).toEqual(["", ""]);
});
