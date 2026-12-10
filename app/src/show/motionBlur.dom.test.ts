// @vitest-environment happy-dom
// «Применить к анимациям размывание движения», как у Keynote 14.5: замер показа (квадрат 200 pt, 750 pt/с,
// снимки окна показа) — край вдоль пути размыт на 10–90 % за ≈0,7 сдвига за 1/60 с, поперёк пути резкий;
// без флажка края резкие.
import { afterEach, describe, expect, it } from "vitest";
import { MotionBlur, motionBlurStreak, movingTargets, screenToLocal, STREAK_SAMPLES } from "./motionBlur";

describe("длина полосы", () => {
  it("750 pt/с при 60 кадрах — полоса 10 pt вдоль пути (0,8 сдвига за кадр), поперёк ноль", () => {
    const s = motionBlurStreak(12.5, 0, 1000 / 60);
    expect(s.x).toBeCloseTo(10, 6);
    expect(s.y).toBe(0);
  });

  it("не зависит от частоты кадров: тот же путь за два кадра — та же полоса", () => {
    expect(motionBlurStreak(25, 0, 2000 / 60).x).toBeCloseTo(motionBlurStreak(12.5, 0, 1000 / 60).x, 6);
  });

  it("по диагонали полоса идёт по диагонали — вдоль пути, а не по осям", () => {
    const s = motionBlurStreak(9, -9, 1000 / 60);
    expect(s.x).toBeCloseTo(7.2, 6);
    expect(s.y).toBeCloseTo(-7.2, 6);
  });

  it("на экране слайд уменьшен вдвое — полоса в единицах объекта та же", () => {
    const half = motionBlurStreak(6.25, 0, 1000 / 60, (v) => ({ x: v.x * 2, y: v.y * 2 }));
    expect(half.x).toBeCloseTo(10, 6);
  });

  it("медленный сдвиг не размывает, рывок не длиннее предела", () => {
    expect(motionBlurStreak(0.5, 0, 1000 / 60)).toEqual({ x: 0, y: 0 });
    expect(Math.hypot(...Object.values(motionBlurStreak(3000, 4000, 1000 / 60)))).toBeCloseTo(120, 6);
  });
});

it("повёрнутый на 90° объект: путь по экрану вправо — в его осях вниз", () => {
  const el = document.createElement("div");
  el.style.transform = "rotate(90deg)";
  document.body.append(el);
  const toLocal = screenToLocal(el, { width: 10, height: 10 } as DOMRect);
  const v = toLocal({ x: 10, y: 0 });
  el.remove();
  expect(v.x).toBeCloseTo(0, 6);
  expect(v.y).toBeCloseTo(-10, 6);
});

describe("показ", () => {
  let blur: MotionBlur | null = null;
  afterEach(() => {
    blur?.stop();
    blur = null;
    document.body.innerHTML = "";
  });

  function movingBox(): { el: HTMLElement; moveTo(x: number): void } {
    const el = document.createElement("div");
    Object.defineProperty(el, "offsetWidth", { value: 200 });
    let left = 0;
    el.getBoundingClientRect = () => ({ left, top: 100, width: 200, height: 200, right: left + 200, bottom: 300, x: left, y: 100, toJSON() {} }) as DOMRect;
    document.body.append(el);
    return { el, moveTo: (x) => (left = x) };
  }

  it("движущийся объект размыт вдоль пути, остановился — снова резкий, свой filter возвращён", () => {
    const box = movingBox();
    box.el.style.filter = "opacity(1)";
    blur = new MotionBlur(document.body);
    blur.enabled = true;
    blur.frame(0, [box.el]);
    expect(box.el.style.filter).toBe("opacity(1)");
    box.moveTo(12.5);
    blur.frame(1000 / 60, [box.el]);
    const id = /url\(["']?#([^"')]+)/.exec(box.el.style.filter)?.[1];
    expect(id).toBeTruthy();
    const offs = [...(document.getElementById(id!)?.querySelectorAll("feOffset") ?? [])].map((o) => [Number(o.getAttribute("dx")), Number(o.getAttribute("dy"))]);
    expect(offs).toHaveLength(STREAK_SAMPLES);
    expect(offs[0][0]).toBeCloseTo(-5, 6);
    expect(offs.at(-1)![0]).toBeCloseTo(5, 6);
    expect(offs.every(([, dy]) => dy === 0)).toBe(true);
    blur.frame(2000 / 60, []);
    expect(box.el.style.filter).toBe("opacity(1)");
  });

  it("остановился и снова поехал — тот же фильтр, не новый", () => {
    const box = movingBox();
    blur = new MotionBlur(document.body);
    blur.enabled = true;
    blur.frame(0, [box.el]);
    box.moveTo(12.5);
    blur.frame(1000 / 60, [box.el]);
    const first = box.el.style.filter;
    blur.frame(2000 / 60, [box.el]);
    expect(box.el.style.filter).toBe("");
    box.moveTo(25);
    blur.frame(3000 / 60, [box.el]);
    expect(box.el.style.filter).toBe(first);
    expect(document.querySelectorAll("filter")).toHaveLength(1);
  });

  it("флажок снят — объект не размывается", () => {
    const box = movingBox();
    blur = new MotionBlur(document.body);
    blur.frame(0, [box.el]);
    box.moveTo(30);
    blur.frame(1000 / 60, [box.el]);
    expect(box.el.style.filter).toBe("");
  });

  it("флажок сняли посреди движения — размытие сразу убрано", () => {
    const box = movingBox();
    blur = new MotionBlur(document.body);
    blur.enabled = true;
    blur.frame(0, [box.el]);
    box.moveTo(30);
    blur.frame(1000 / 60, [box.el]);
    expect(box.el.style.filter).toContain("url(");
    blur.enabled = false;
    expect(box.el.style.filter).toBe("");
  });
});

it("действия (перемещение по пути) двигает сам показ по кадрам — их обёртки тоже отслеживаются", () => {
  const root = document.createElement("div");
  root.innerHTML = `<svg><g class="show-action" data-action-object="a"><rect width="10" height="10"/></g><g class="other"/></svg>`;
  expect(movingTargets(root).map((e) => e.getAttribute("data-action-object"))).toEqual(["a"]);
});
