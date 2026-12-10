import { describe, expect, it } from "vitest";

import { buildEasing, buildFrames, DISSOLVE_EASE, letterFrames, orbitalLetterFrames, orbitalUnitFrames, PACED_EFFECTS, pieceZIndex, textLeadMs, transitionFrames, twistTiming } from "./effects";
import { LETTER_EFFECTS, NO_TEXT_CHOICE } from "./schedule";

const t = (effect: Parameters<typeof transitionFrames>[0]["effect"]) => ({ effect, durationMs: 500, trigger: { type: "onClick" as const } });

describe("плавность растворения как у Keynote 14.5 (запись g3 05.12)", () => {
  // Keynote: к четверти времени проявлено ≈12–15 %, к середине — половина, к трём четвертям ≈84 %; у нас было «ease» (≈36 % к четверти).
  it("переход «Наплыв» идёт плавно с обоих концов", () => {
    expect(DISSOLVE_EASE).toBe("cubic-bezier(0.42, 0, 0.58, 1)");
    expect(transitionFrames(t({ type: "dissolve" })).easing).toBe(DISSOLVE_EASE);
  });

  it("появление и исчезновение «Растворение» (и по абзацам) — той же плавностью; у остальных своя", () => {
    expect(buildEasing({ type: "dissolve" })).toBe(DISSOLVE_EASE);
    expect(buildEasing({ type: "moveIn", direction: "left" } as Parameters<typeof buildEasing>[0])).toBeUndefined();
  });
});

describe("переходы", () => {
  it("растворение: новый слайд проявляется поверх старого", () => {
    const f = transitionFrames(t({ type: "dissolve" }));
    expect(f.incomingOnTop).toBe(true);
    expect(f.incoming).toEqual([{ opacity: 0 }, { opacity: 1 }]);
  });

  it("сдвиг влево: оба слайда едут влево", () => {
    const f = transitionFrames(t({ type: "push", direction: "left" }));
    expect(f.outgoing).toEqual([{ transform: "translate(0%, 0%)" }, { transform: "translate(-100%, 0%)" }]);
    expect(f.incoming).toEqual([{ transform: "translate(100%, 0%)" }, { transform: "translate(0%, 0%)" }]);
  });

  it("появление сверху вниз: новый въезжает сверху, старый стоит", () => {
    const f = transitionFrames(t({ type: "moveIn", direction: "down" }));
    expect(f.incoming[0]).toEqual({ transform: "translate(0%, -100%)" });
    expect(f.outgoing).toEqual([]);
    expect(f.incomingOnTop).toBe(true);
  });

  it("исчезновение (reveal): старый уезжает, новый лежит под ним", () => {
    const f = transitionFrames(t({ type: "reveal", direction: "right" }));
    expect(f.incomingOnTop).toBe(false);
    expect(f.outgoing[1]).toEqual({ transform: "translate(100%, 0%)" });
  });

  it("шторка, через цвет, увеличение", () => {
    expect(transitionFrames(t({ type: "wipe", direction: "left" })).incoming).toEqual([
      { clipPath: "inset(0% 0% 0% 100%)" },
      { clipPath: "inset(0% 0% 0% 0%)" },
    ]);
    const c = transitionFrames(t({ type: "fadeThroughColor", color: "#000000" }));
    expect(c.backdrop).toBe("#000000");
    expect(c.outgoing.at(-1)).toMatchObject({ opacity: 0 });
    const z = transitionFrames(t({ type: "zoom", motion: "out", bounce: false }));
    expect(z.outgoing.at(-1)).toMatchObject({ opacity: 0 });
    expect(String(z.outgoing.at(-1)?.transform)).toContain("scale(");
  });
});

describe("переходы «Куб», «Зеркально», «Диафрагма», «Качели»", () => {
  const stage = { width: 1000, height: 500 };

  it("куб влево: грани поворачиваются вокруг середины куба (глубина — полширины), на чёрном", () => {
    const f = transitionFrames(t({ type: "cube", direction: "left", bounce: false }), stage);
    expect(f.backdrop).toBe("#000");
    expect(f.outgoing).toEqual([
      { transform: "perspective(2000px) translateZ(-500px) rotateY(0deg) translateZ(500px)" },
      { transform: "perspective(2000px) translateZ(-500px) rotateY(-90deg) translateZ(500px)" },
    ]);
    expect(f.incoming[0]).toEqual({ transform: "perspective(2000px) translateZ(-500px) rotateY(90deg) translateZ(500px)" });
  });

  it("куб вверх: поворот вокруг горизонтальной оси, глубина — полвысоты", () => {
    const f = transitionFrames(t({ type: "cube", direction: "up", bounce: false }), stage);
    expect(f.outgoing.at(-1)).toEqual({ transform: "perspective(2000px) translateZ(-250px) rotateX(90deg) translateZ(250px)" });
    expect(f.incoming[0]).toEqual({ transform: "perspective(2000px) translateZ(-250px) rotateX(-90deg) translateZ(250px)" });
  });

  it("зеркально: старый доходит до ребра за первую половину, новый — со второй", () => {
    const f = transitionFrames(t({ type: "flip", direction: "right", bounce: false }), stage);
    expect(f.outgoing).toEqual([
      { transform: "perspective(2000px) rotateY(0deg)" },
      { transform: "perspective(2000px) rotateY(90deg)", offset: 0.5 },
      { transform: "perspective(2000px) rotateY(90deg)" },
    ]);
    expect(f.incoming).toEqual([
      { transform: "perspective(2000px) rotateY(-90deg)" },
      { transform: "perspective(2000px) rotateY(-90deg)", offset: 0.5 },
      { transform: "perspective(2000px) rotateY(0deg)" },
    ]);
  });

  it("диафрагма: круг из середины до углов", () => {
    const f = transitionFrames(t({ type: "iris", inward: false }), stage);
    expect(f.incoming).toEqual([{ clipPath: "circle(0% at 50% 50%)" }, { clipPath: "circle(71% at 50% 50%)" }]);
    expect(f.incomingOnTop).toBe(true);
  });

  it("диафрагма внутрь: старый слайд сжимается кругом к середине, новый лежит под ним", () => {
    const f = transitionFrames(t({ type: "iris", inward: true }), stage);
    expect(f.outgoing).toEqual([{ clipPath: "circle(71% at 50% 50%)" }, { clipPath: "circle(0% at 50% 50%)" }]);
    expect(f.incoming).toEqual([]);
    expect(f.incomingOnTop).toBe(false);
  });

  const angle = (k: Keyframe) => Number(/rotate[XY]\((-?[\d.]+)deg\)/.exec(String(k.transform))?.[1]);

  it("куб с «Отскоком»: грань проскакивает своё место и возвращается, старая — вместе с ней", () => {
    const f = transitionFrames(t({ type: "cube", direction: "left", bounce: true }), stage);
    const incoming = f.incoming.map(angle);
    expect(incoming[0]).toBe(90);
    expect(incoming.at(-1)).toBe(0);
    expect(Math.min(...incoming)).toBeLessThan(0);
    expect(f.outgoing.map(angle).map((a, i) => a - incoming[i])).toEqual(f.outgoing.map(() => -90));
    expect(f.incoming.map((k) => k.offset)).toEqual(f.outgoing.map((k) => k.offset));
  });

  it("зеркально с «Отскоком»: новый слайд переворачивается чуть дальше и возвращается", () => {
    const f = transitionFrames(t({ type: "flip", direction: "right", bounce: true }), stage);
    const incoming = f.incoming.map(angle);
    expect(incoming[0]).toBe(-90);
    expect(incoming.at(-1)).toBe(0);
    expect(Math.max(...incoming)).toBeGreaterThan(0);
    expect(f.outgoing.map(angle).at(-1)).toBe(90);
  });

  it("качели: новый слайд опускается на петлях у верхнего края и раскачивается", () => {
    const f = transitionFrames(t({ type: "swing" }), stage);
    expect(f.incoming[0]).toMatchObject({ transformOrigin: "50% 0%", transform: "perspective(2000px) rotateX(-90deg)" });
    expect(f.incoming.at(-1)).toMatchObject({ transform: "perspective(2000px) rotateX(0deg)" });
    expect(f.incoming.some((k) => String(k.transform).includes("rotateX(1"))).toBe(true);
  });
});

describe("переходы Keynote: вращение, падение, сброс, кружение, переключение, смена, выцветание", () => {
  const stage = { width: 1000, height: 500 };

  it("вращение «Сверху слева»: новый слайд опускается сверху, поворачиваясь в плоскости на петле в левом верхнем углу (K102)", () => {
    const f = transitionFrames(t({ type: "revolve", direction: "topLeft" }), stage);
    expect(f.incoming[0]).toMatchObject({ transformOrigin: "0% 0%", transform: "rotate(-90deg)" });
    expect(f.incoming.at(-1)).toMatchObject({ transform: "rotate(0deg)" });
    expect(f.outgoing).toEqual([]);
    expect(f.incomingOnTop).toBe(true);
  });

  it("вращение: петля в названном углу, слайд приходит сверху или снизу", () => {
    const start = (direction: "topRight" | "bottomLeft" | "bottomRight") => transitionFrames(t({ type: "revolve", direction }), stage).incoming[0];
    expect(start("topRight")).toMatchObject({ transformOrigin: "100% 0%", transform: "rotate(90deg)" });
    expect(start("bottomLeft")).toMatchObject({ transformOrigin: "0% 100%", transform: "rotate(90deg)" });
    expect(start("bottomRight")).toMatchObject({ transformOrigin: "100% 100%", transform: "rotate(-90deg)" });
  });

  it("падение (K116): старый слайд падает к зрителю на петле у нижнего края, всё быстрее; под ним новый, без затухания", () => {
    const f = transitionFrames(t({ type: "fall" }), stage);
    const a = (k: Keyframe) => Number(/rotateX\((-?[\d.]+)deg\)/.exec(String(k.transform))![1]);
    // Камера в середине сцены (фокус 1,47 ширины), петля у нижнего края — сдвигом на полвысоты.
    expect(f.outgoing[0]).toMatchObject({ transformOrigin: "50% 50%", transform: "perspective(1470px) translateY(250px) rotateX(0deg) translateY(-250px)" });
    expect(a(f.outgoing.at(-1)!)).toBe(-90);
    expect(f.outgoing.every((k) => k.opacity === undefined)).toBe(true);
    // Разгон: к середине пути слайд повернулся меньше чем на треть.
    const mid = f.outgoing.find((k) => k.offset === 0.49)!;
    expect(a(mid)).toBeCloseTo(-21.6, 1);
    expect(f.incomingOnTop).toBe(false);
    expect(f.easing).toBe("linear");
  });

  it("сброс: новый слайд падает сверху и подпрыгивает", () => {
    const f = transitionFrames(t({ type: "drop" }), stage);
    expect(f.incoming[0]).toMatchObject({ transform: "translate(0%, -100%)", offset: 0 });
    expect(f.incoming.at(-1)).toMatchObject({ transform: "translate(0%, 0%)", offset: 1 });
    expect(f.incoming.length).toBeGreaterThan(2);
    expect(f.incomingOnTop).toBe(true);
  });

  it("кружение (K116): старый вращается и сжимается до 0,25 экрана, темнея к середине; там его сменяет новый и докручивается до 720°", () => {
    const f = transitionFrames(t({ type: "twirl" }), stage);
    const at = (fr: Keyframe[], offset: number) => fr.filter((k) => k.offset === offset);
    expect(f.outgoing[0]).toMatchObject({ transform: "rotate(0deg) scale(1)", filter: "brightness(1)", opacity: 1 });
    // В середине оба слайда в одном положении: старый на 399°, новый на 399° − 720° (показ по K116 и трём прогонам K117).
    const [lastOld, goneOld] = at(f.outgoing, 0.5);
    expect(lastOld).toMatchObject({ transform: "rotate(399deg) scale(0.268)", filter: "brightness(0.75)", opacity: 1 });
    expect(goneOld).toMatchObject({ opacity: 0 });
    const [hiddenNew, firstNew] = at(f.incoming, 0.5);
    expect(hiddenNew).toMatchObject({ opacity: 0 });
    expect(firstNew).toMatchObject({ transform: "rotate(-321deg) scale(0.268)", filter: "brightness(0.75)", opacity: 1 });
    expect(f.incoming.at(-1)).toMatchObject({ transform: "rotate(0deg) scale(1)", filter: "brightness(1)", opacity: 1 });
    // Keynote опережает прежнюю таблицу: на четверти пути уже ~89° и ~0,585; приходящий растёт быстрее, чем уходящий сжимался.
    expect(String(f.outgoing.find((k) => k.offset === 0.25)!.transform)).toBe("rotate(92deg) scale(0.551)");
    // Рывок Keynote (K117, три прогона, и K116): с 42 до 47 % слайд проворачивается на ≈110°, на 48–53 % почти стоит, к 58 % догоняет.
    const angle = (fr: Keyframe[], offset: number) => parseFloat(String(fr.find((k) => k.offset === offset)!.transform).slice(7));
    expect(angle(f.outgoing, 0.375)).toBe(214);
    expect(angle(f.outgoing, 0.475) - angle(f.outgoing, 0.425)).toBeGreaterThan(100);
    expect(angle(f.incoming, 0.525) - angle(f.outgoing, 0.475)).toBeLessThan(30);
    expect(angle(f.incoming, 0.575) - angle(f.incoming, 0.525)).toBeGreaterThan(80);
    // Новый светлеет зеркально старому вокруг 48,5 % (запись M123 против K116 по кадрам: при 0,925 новый светлел на 0,05 пути раньше Keynote):
    // на 56,25 % он ещё серый, как у Keynote (≈0,83), а не почти белый.
    const bright = (k: Keyframe) => parseFloat(String(k.filter).slice(11));
    expect(bright(f.incoming.find((k) => k.offset === 0.563)!)).toBeGreaterThan(0.8);
    expect(bright(f.incoming.find((k) => k.offset === 0.563)!)).toBeLessThan(0.88);
    expect(String(f.incoming.find((k) => k.offset === 0.75)!.transform)).toBe("rotate(-60deg) scale(0.688)");
  });

  it("переключение (K116): слайды стопкой едут вверх, раскрываются ножницами вокруг точки шва справа и сходятся обратно", () => {
    const [w, h] = [1920, 1080];
    const f = transitionFrames(t({ type: "switch" }), { width: w, height: h });
    // Точка слайда (x, y) на экране: transform применяется справа налево вокруг середины слайда (transformOrigin по умолчанию).
    const place = (k: Keyframe, [x, y]: [number, number]): [number, number] => {
      const ops = [...String(k.transform).matchAll(/(translate|rotate|scale)\(([^)]*)\)/g)].map((m) => [m[1], m[2].split(",").map((v) => parseFloat(v))] as const);
      let [px, py] = [x - w / 2, y - h / 2];
      for (const [op, v] of ops.reverse()) {
        if (op === "translate") [px, py] = [px + v[0], py + v[1]];
        else if (op === "scale") [px, py] = [px * v[0], py * v[0]];
        else {
          const r = (v[0] * Math.PI) / 180;
          [px, py] = [px * Math.cos(r) - py * Math.sin(r), px * Math.sin(r) + py * Math.cos(r)];
        }
      }
      return [px + w / 2, py + h / 2];
    };
    const at = (fr: Keyframe[], o: number) => fr.find((k) => k.offset === o)!;
    const close = (p: [number, number], q: [number, number]) => expect(p).toEqual(q.map((n) => expect.closeTo(n, 0)));
    // В начале старый на месте, новый — сразу под ним; в конце новый на месте.
    close(place(f.outgoing[0], [0, 0]), [0, 0]);
    close(place(f.outgoing[0], [w, h]), [w, h]);
    close(place(f.incoming[0], [0, 0]), [0, h]);
    close(place(f.incoming.at(-1)!, [0, 0]), [0, 0]);
    close(place(f.incoming.at(-1)!, [w, h]), [w, h]);
    // К 18 % стопка доехала: шов посередине экрана.
    close(place(at(f.outgoing, 0.18), [0, h]), [0, h / 2]);
    close(place(at(f.incoming, 0.18), [0, 0]), [0, h / 2]);
    // На 47,5 % ножницы раскрыты на ±27,5° вокруг точки шва справа за экраном (1,144 ширины): нижний край старого
    // и верхний край нового проходят через неё, клин чёрный слева, белое поле справа у экрана остаётся.
    const pivot: [number, number] = [1.144 * w, h / 2];
    const edgeAngle = (p: [number, number], q: [number, number]) => (Math.atan2(q[1] - p[1], q[0] - p[0]) * 180) / Math.PI;
    for (const [fr, y, sign] of [[f.outgoing, h, 1], [f.incoming, 0, -1]] as const) {
      const [l, r] = [place(at(fr, 0.475), [0, y]), place(at(fr, 0.475), [w, y])];
      expect(edgeAngle(l, r)).toBeCloseTo(27.5 * sign, 0);
      // Точка шва лежит на продолжении края.
      expect(edgeAngle(l, pivot)).toBeCloseTo(27.5 * sign, 0);
    }
    // Старый слайд не заливает экран: у левого края экрана его нижний край выше экрана — там чёрный клин.
    const oldEdge = [place(at(f.outgoing, 0.475), [0, h]), place(at(f.outgoing, 0.475), [w, h])];
    expect(oldEdge[0][1]).toBeLessThan(0);
    // Своей точки вращения нет: заливка анимации оставила бы её следующему переходу.
    expect([...f.outgoing, ...f.incoming].every((k) => k.transformOrigin === undefined)).toBe(true);
    expect([f.backdrop, f.easing]).toEqual(["#000000", "linear"]);
  });

  it("смена: то же с поворотом в глубину", () => {
    const f = transitionFrames(t({ type: "swap" }), stage);
    expect(String(f.outgoing.at(-1)?.transform)).toContain("rotateY(");
    expect(String(f.incoming[0].transform)).toContain("rotateY(");
    expect(f.incoming.at(-1)).toMatchObject({ transform: "perspective(2000px) translateX(0%) rotateY(0deg) scale(1)" });
  });

  it("выцветание и перемещение влево (K116): слайды едут вплотную на чёрном, старый гаснет, новый справа разгорается с 0,25", () => {
    const f = transitionFrames(t({ type: "fadeAndMove", direction: "left" }), stage);
    expect(f.outgoing[0]).toMatchObject({ opacity: 1, transform: "translate(0%, 0%)", offset: 0 });
    expect(f.outgoing.at(-1)).toMatchObject({ opacity: 0, transform: "translate(-100%, 0%)", offset: 1 });
    expect(f.incoming[0]).toMatchObject({ opacity: 0.25, transform: "translate(100%, 0%)", offset: 0 });
    expect(f.incoming.at(-1)).toMatchObject({ opacity: 1, transform: "translate(0%, 0%)", offset: 1 });
    // Keynote от видимого начала (K116): к 52,5 % пути пройдено 76,5 %, старый почти погас; слайды всё время вплотную.
    const mid = f.outgoing.findIndex((k) => k.offset === 0.525);
    expect(f.outgoing[mid]).toMatchObject({ opacity: 0.205, transform: "translate(-76.5%, 0%)" });
    expect(f.incoming[mid]).toMatchObject({ opacity: 0.87, transform: "translate(23.5%, 0%)" });
    expect([f.incomingOnTop, f.backdrop, f.easing]).toEqual([true, "#000000", "linear"]);
  });
});

describe("появление объектов", () => {
  const size = { width: 1920, height: 1080 };
  it("«Расширение»: из точки чуть больше своего размера и обратно", () => {
    const f = buildFrames({ type: "expand" }, "in", size);
    expect(f[0]).toEqual({ opacity: 0, transform: "scale(0)", offset: 0 });
    expect(f[1]).toMatchObject({ transform: "scale(1.12)" });
    expect(f.at(-1)).toEqual({ opacity: 1, transform: "scale(1)", offset: 1 });
  });

  it("исчезновение с промежуточными кадрами идёт обратным порядком, доли кадров зеркальны", () => {
    const f = buildFrames({ type: "expand" }, "out", size);
    expect(f.map((k) => k.offset)).toEqual([0, 0.3, 1]);
    expect(f.at(-1)).toMatchObject({ opacity: 0, transform: "scale(0)" });
  });

  it("«Сброс»: падает сверху из-за края слайда и подскакивает", () => {
    const f = buildFrames({ type: "drop" }, "in", size);
    expect(f[0]).toMatchObject({ transform: "translate(0px, -1080px)" });
    expect(f.some((k) => k.transform === "translate(0px, -43px)")).toBe(true);
    expect(f.at(-1)).toMatchObject({ transform: "translate(0px, 0px)" });
  });

  it("«Кружение», «Выцветание и масштаб», «Диафрагма», «Вращение»", () => {
    expect(buildFrames({ type: "twirl" }, "in", size)[0]).toEqual({ opacity: 0, transform: "rotate(-360deg) scale(0)" });
    expect(buildFrames({ type: "fadeAndScale" }, "in", size)[0]).toEqual({ opacity: 0, transform: "scale(1.5)" });
    expect(buildFrames({ type: "iris" }, "in", size)).toEqual([{ clipPath: "circle(0% at 50% 50%)" }, { clipPath: "circle(71% at 50% 50%)" }]);
    expect(buildFrames({ type: "pivot" }, "in", size)[0]).toEqual({ opacity: 0, transformOrigin: "0% 100%", transform: "rotate(-90deg)" });
  });

  it("возникновение — мгновенно", () => {
    expect(buildFrames({ type: "appear" }, "in", size)).toEqual([{ opacity: 0 }, { opacity: 1 }]);
    expect(buildFrames({ type: "appear" }, "out", size)).toEqual([{ opacity: 1 }, { opacity: 0 }]);
  });
  it("растворение и масштаб", () => {
    expect(buildFrames({ type: "dissolve" }, "out", size)).toEqual([{ opacity: 1 }, { opacity: 0 }]);
  });
  it("масштаб: появление с перелётом, как в фильме Keynote 14.5; уход — прежнее сжатие", () => {
    const f = buildFrames({ type: "scale" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0, transform: "scale(0)", offset: 0 });
    const at = (o: number) => f.find((k) => k.offset === o)!;
    expect(at(0.633)).toMatchObject({ opacity: 1, transform: "scale(1.08)" });
    expect(at(0.833).transform).toBe("scale(0.952)");
    expect(f.at(-1)).toMatchObject({ opacity: 1, transform: "scale(1)", offset: 1 });
    expect(PACED_EFFECTS).toContain("scale");
    const out = buildFrames({ type: "scale" }, "out", size);
    expect(out.at(-1)).toMatchObject({ opacity: 0, transform: "scale(0.2)" });
    expect(out[0].easing).toBe("cubic-bezier(0.25, 0.1, 0.25, 1)");
  });
  it("въезд с края: движется в сторону direction из-за края слайда", () => {
    expect(buildFrames({ type: "moveIn", direction: "left", bounce: false }, "in", size)).toEqual([
      { transform: "translate(1920px, 0px)" },
      { transform: "translate(0px, 0px)" },
    ]);
    expect(buildFrames({ type: "moveIn", direction: "up", bounce: true }, "out", size)).toEqual([
      { transform: "translate(0px, 0px)" },
      { transform: "translate(0px, -1080px)" },
    ]);
  });
  it("въезд с «Отскоком»: проскакивает своё место по ходу движения и возвращается", () => {
    const f = buildFrames({ type: "moveIn", direction: "left", bounce: true }, "in", size);
    const x = f.map((k) => Number(/translate\((-?[\d.]+)px/.exec(String(k.transform))?.[1]));
    expect(x[0]).toBe(1920);
    expect(x.at(-1)).toBe(0);
    expect(Math.min(...x)).toBeLessThan(0);
    expect(f.every((k, i) => i === 0 || (k.offset ?? 1) >= (f[i - 1].offset ?? 0))).toBe(true);
  });
});

describe("сборки Keynote: размывание, отскок, выцветание и перемещение, кручение, занос, компрессия, сдавливание, вспышка, дрейф", () => {
  const size = { width: 1000, height: 500 };
  it("размывание: из размытого и прозрачного в чёткое", () => {
    const f = buildFrames({ type: "blur" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0, filter: "blur(24px)" });
    expect(f.at(-1)).toMatchObject({ opacity: 1, filter: "blur(0px)" });
  });
  it("отскок: подпрыгивает снизу, перелетая место", () => {
    const f = buildFrames({ type: "bounceIn" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0, transform: "translate(0px, 125px)" });
    expect(f.some((k) => String(k.transform).includes("-20px"))).toBe(true);
    expect(f.at(-1)).toMatchObject({ transform: "translate(0px, 0px)" });
  });
  it("выцветание и перемещение вверх: приходит снизу на десятую слайда; уходит дальше вверх", () => {
    expect(buildFrames({ type: "fadeAndMove", direction: "up" }, "in", size)).toEqual([
      { opacity: 0, transform: "translate(0px, 50px)" },
      { opacity: 1, transform: "translate(0px, 0px)" },
    ]);
    expect(buildFrames({ type: "fadeAndMove", direction: "up" }, "out", size)).toEqual([
      { opacity: 1, transform: "translate(0px, 0px)" },
      { opacity: 0, transform: "translate(0px, -50px)" },
    ]);
  });
  it("«Кручение» как в замере K80: один оборот вокруг вертикали к трети длительности, заброс ~26° и на месте к середине, без перспективы", () => {
    const f = buildFrames({ type: "spin" }, "in", size);
    const angle = (k: Keyframe) => Number(/rotateY\((-?[\d.]+)deg\)/.exec(String(k.transform))?.[1]);
    expect(angle(f[0])).toBe(-360);
    expect(f[0].opacity).toBe(0);
    expect(f.every((k) => !String(k.transform).includes("perspective("))).toBe(true);
    const turned = f.find((k) => angle(k) === 0)!;
    expect(turned.offset).toBeGreaterThan(0.28);
    expect(turned.offset).toBeLessThan(0.37);
    expect(Math.max(...f.map(angle))).toBeGreaterThan(20);
    expect(Math.max(...f.map(angle))).toBeLessThan(32);
    const settled = f.filter((k) => Number(k.offset) >= 0.55);
    expect(settled.every((k) => angle(k) === 0 && k.opacity === 1)).toBe(true);
  });
  it("занос вправо: въезжает слева с наклоном и проскакивает место", () => {
    const f = buildFrames({ type: "skid", direction: "right" }, "in", size);
    expect(f[0]).toMatchObject({ transform: "translate(-1000px, 0px) skewX(-20deg)" });
    expect(f.at(-1)).toMatchObject({ transform: "translate(0px, 0px) skewX(0deg)" });
    expect(f.length).toBeGreaterThan(2);
  });
  it("компрессия и сдавливание — по высоте и по ширине", () => {
    expect(buildFrames({ type: "compress" }, "in", size)[0]).toMatchObject({ transform: "scale(1, 0)" });
    const s = buildFrames({ type: "squish" }, "in", size);
    expect(s[0]).toMatchObject({ transform: "scale(1.6, 0.2)" });
    expect(s.at(-1)).toMatchObject({ transform: "scale(1, 1)" });
  });
  it("вспышка: мигает ярким и остаётся", () => {
    const f = buildFrames({ type: "flash" }, "in", size);
    expect(f.filter((k) => k.opacity === 0).length).toBeGreaterThan(1);
    expect(f.at(-1)).toMatchObject({ opacity: 1, filter: "brightness(1)" });
  });
  it("дрейф и масштабирование влево: приходит справа, вырастая", () => {
    const f = buildFrames({ type: "driftAndScale", direction: "left" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0, transform: "translate(150px, 0px) scale(0.4)" });
    expect(f.at(-1)).toMatchObject({ opacity: 1, transform: "translate(0px, 0px) scale(1)" });
  });
});

describe("текстовые эффекты Keynote (кадры одной буквы, s64)", () => {
  const size = { width: 1000, height: 500 };
  it("«Клавиатура»: буква появляется сразу, как при наборе, и не гаснет", () => {
    const f = buildFrames({ type: "keyboard", order: "forward", cursor: true }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0 });
    expect(f[1]).toMatchObject({ opacity: 1 });
    expect(Number(f[1].offset)).toBeLessThanOrEqual(0.001);
    expect(f.at(-1)).toMatchObject({ opacity: 1 });
  });
  it("«Мерцание»: буква просто проявляется — когда, решает план букв под звёздами", () => {
    expect(buildFrames({ type: "shimmer" }, "in", size)).toEqual([{ opacity: 0 }, { opacity: 1 }]);
  });
  it("«Сверкание»: буква сразу чёрная, без плавного серого; разборка — пропадает в конце", () => {
    const f = buildFrames({ type: "sparkle", direction: "right" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0 });
    expect(f[1]).toMatchObject({ opacity: 1 });
    expect(Number(f[1].offset)).toBeLessThan(0.01);
    const out = buildFrames({ type: "sparkle", direction: "right" }, "out", size);
    expect(out.at(-2)).toMatchObject({ opacity: 1 });
    expect(out.at(-1)).toMatchObject({ opacity: 0 });
  });
});

describe("сборки Keynote: прилет и масштаб (крупно)", () => {
  const size = { width: 1000, height: 500 };
  const parse = (k: Keyframe) => {
    const m = /translate\((-?[\d.]+)px, (-?[\d.]+)px\) scale\(([\d.]+)\)/.exec(String(k.transform));
    return m ? { x: Number(m[1]), y: Number(m[2]), s: Number(m[3]) } : undefined;
  };
  it("прилет слева направо: издалека слева, крошечный и бледный, растёт и садится на место", () => {
    const f = buildFrames({ type: "flyIn", direction: "right" }, "in", size);
    const first = parse(f[0])!;
    expect(first.x).toBeLessThan(-400);
    expect(first.y).toBe(0);
    expect(first.s).toBeLessThan(0.1);
    expect(Number(f[0].opacity)).toBeLessThan(0.5);
    expect(f.at(-1)).toMatchObject({ opacity: 1, transform: "translate(0px, 0px) scale(1)" });
    const xs = f.map((k) => parse(k)!.x);
    expect(xs.every((x, i) => i === 0 || x >= xs[i - 1])).toBe(true);
    // Подлетает к концу всё быстрее растущим: к середине пути ещё мелкий.
    expect(parse(f[Math.floor(f.length / 2)])!.s).toBeLessThan(0.3);
  });
  it("прилет сверху вниз: из-за верха", () => {
    const first = parse(buildFrames({ type: "flyIn", direction: "down" }, "in", size)[0])!;
    expect(first.x).toBe(0);
    expect(first.y).toBeLessThan(-200);
  });
  it("со свистом слева: из точки, повёрнутый почти поперёк, дугой правее места, разворачивается и садится к 86 %", () => {
    const f = buildFrames({ type: "swoosh", direction: "right" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0 });
    expect(String(f[0].transform)).toMatch(/scale\(0\.0\d*\)/);
    expect(String(f[0].transform)).toMatch(/rotate\(9\dDEG\)/i);
    const mid = f.find((k) => k.offset === 0.41)!;
    expect(String(mid.transform)).toContain("translate(57px, 0px)");
    const home = f.find((k) => k.offset === 0.86)!;
    expect(home).toMatchObject({ opacity: 1, transform: "translate(0px, 0px) rotate(0deg) scale(1)" });
    expect(String(buildFrames({ type: "swoosh", direction: "left" }, "in", size).find((k) => k.offset === 0.41)!.transform)).toContain("translate(-57px, 0px)");
  });
  it("дрейф слева направо: выплывает из-за левого края, почти стоит на месте и уплывает вправо, тая", () => {
    const f = buildFrames({ type: "drift", direction: "right" }, "in", size);
    const at = (k: Keyframe) => /translate\((-?\d+)px, (-?\d+)px\)/.exec(String(k.transform))!.slice(1).map(Number);
    expect(f[0].opacity).toBe(0);
    expect(at(f[0])[0]).toBeLessThan(-500);
    const still = f.filter((k) => Number(k.offset) >= 0.365 && Number(k.offset) <= 0.56).map((k) => Math.abs(at(k)[0]));
    expect(Math.max(...still)).toBeLessThanOrEqual(10);
    expect(f.at(-1)!.opacity).toBe(0);
    expect(at(f.at(-1)!)[0]).toBeGreaterThan(400);
    expect(buildFrames({ type: "drift", direction: "right" }, "out", size)).toEqual(f);
    expect(at(buildFrames({ type: "drift", direction: "up" }, "in", size)[0])).toEqual([0, 310]);
  });
  it("темп дрейфа по замеру Keynote на 7 и 12 с: в долях длительности путь один и тот же", () => {
    const w = 1920;
    const f = buildFrames({ type: "drift", direction: "right" }, "in", { width: w, height: 1080 });
    const x = (k: Keyframe) => Number(/translate\((-?\d+)px/.exec(String(k.transform))![1]);
    const xAt = (p: number) => {
      const i = f.findIndex((k) => Number(k.offset) >= p);
      const [a, b] = [f[i - 1], f[i]];
      return x(a) + ((x(b) - x(a)) * (p - Number(a.offset))) / (Number(b.offset) - Number(a.offset));
    };
    // Время кадра — метка снимка плюс 0,3 с запаздывания съёмки; сдвиг от места в точках слайда.
    const measured: [number, number, number][] = [
      [12, 1.82, -666], [12, 2.59, -336], [12, 3.36, -107], [12, 4.12, -10], [12, 5.66, 8], [12, 7.18, 92], [12, 7.95, 301], [12, 8.72, 615],
      [7, 1.394, -301], [7, 2.348, -9], [7, 3.304, 9], [7, 4.247, 205], [7, 5.185, 905],
    ];
    for (const [sec, t, dx] of measured) expect(Math.abs(xAt((t + 0.3) / sec) - dx), `${sec} с, ${t} с`).toBeLessThan(0.05 * w);
  });
  it("по кругу: каждая буква кружит вокруг центра текста, соседние — на разный угол, облаком", () => {
    const pose = (k: Keyframe) => {
      const m = /^translate\((-?[\d.]+)px, (-?[\d.]+)px\) rotate\((-?[\d.]+)deg\) translate\((-?[\d.]+)px, (-?[\d.]+)px\)$/.exec(String(k.transform))!;
      return { cx: Number(m[1]), cy: Number(m[2]), a: Number(m[3]), bx: Number(m[4]), by: Number(m[5]) };
    };
    // Замер Keynote k69 («Печатная машинка», 8 с): в начале буквы повёрнуты на −1000…+1100°,
    // у соседних угол растёт примерно на 370° и после +1100° срывается обратно, поэтому слово — облако.
    const c = { x: 960, y: 540 };
    const first = orbitalUnitFrames(c, 0);
    expect(first[0].opacity).toBe(0);
    expect(pose(first[0]).a).toBeCloseTo(-1000, -1);
    expect(pose(orbitalUnitFrames(c, 1)[0]).a - pose(first[0]).a).toBeCloseTo(370, -1);
    expect(pose(orbitalUnitFrames(c, 5)[0]).a).toBeGreaterThan(800);
    expect(pose(orbitalUnitFrames(c, 6)[0]).a).toBeLessThan(-900);
    // Поворот всей буквы вокруг центра текста: точка поворота задана явно, не «центром рамки».
    for (const k of first) expect(pose(k)).toMatchObject({ cx: 960, cy: 540, bx: -960, by: -540 });
    // Угол спадает степенью 1,35 к посадке на 83 %: на 75 % первая буква ещё повёрнута на ≈ −44° (кадр Keynote).
    const frameAt = (f: Keyframe[], p: number) => f.find((k) => Math.abs(Number(k.offset) - p) < 1e-6)!;
    expect(pose(frameAt(first, 0.75)).a).toBeGreaterThan(-60);
    expect(pose(frameAt(first, 0.75)).a).toBeLessThan(-30);
    expect(pose(frameAt(first, 0.83)).a).toBe(0);
    expect(frameAt(first, 0.83).opacity).toBe(1);
    // Кадры частые: между соседними угол меняется не больше чем на 30°.
    for (let i = 1; i < first.length; i++) expect(Math.abs(pose(first[i]).a - pose(first[i - 1]).a)).toBeLessThanOrEqual(30);
    // Проявляется постепенно: к трети длительности ещё полупрозрачна.
    expect(Number(frameAt(first, 0.3).opacity)).toBeLessThan(0.5);
    expect(buildFrames({ type: "orbital" }, "in", size).at(-1)).toMatchObject({ opacity: 1 });
  });
  it("по кругу: на длинном тексте (больше 500 букв) кадры через 5 %, на обычном — через 1 %", () => {
    const boxes = (n: number) => Array.from({ length: n }, (_, i) => ({ x: i * 10, y: 0, w: 10, h: 20 }));
    expect(orbitalLetterFrames(boxes(500), [], "in")[0]).toHaveLength(101);
    const sparse = orbitalLetterFrames(boxes(501), [], "in");
    expect(sparse[0]).toHaveLength(21);
    expect(sparse[0].map((k) => k.offset)).toContain(0.75);
    expect(sparse.reduce((n, f) => n + f.length, 0)).toBeLessThan(11_000);
  });
  it("по кругу: центр текста переводится в координаты каждой буквы", () => {
    const boxes = [{ x: 0, y: 0, w: 10, h: 20 }, { x: 90, y: 0, w: 10, h: 20 }];
    const shifted = { a: 1, b: 0, c: 0, d: 1, e: -100, f: -40 };
    const [a, b] = orbitalLetterFrames(boxes, [undefined, shifted], "in");
    expect(String(a[0].transform)).toMatch(/^translate\(50px, 10px\)/);
    expect(String(b[0].transform)).toMatch(/^translate\(-50px, -30px\)/);
  });
  it("масштаб (крупно): из огромного и прозрачного уменьшается до своего размера", () => {
    const f = buildFrames({ type: "scaleBig" }, "in", size);
    expect(f[0]).toMatchObject({ opacity: 0, transform: "scale(5)" });
    expect(f.at(-1)).toMatchObject({ opacity: 1, transform: "scale(1)" });
  });
});

describe("сборки anim-k: «Жалюзи», «Зеркально», «Кручение и масштабирование»", () => {
  const size = { width: 1920, height: 1080 };

  it("«Зеркально» начинается зеркальной изнанкой и с отскоком проходит через ноль", () => {
    const f = buildFrames({ type: "mirror", direction: "right", bounce: true }, "in", size);
    expect(String(f[0].transform)).toContain("rotateY(180deg)");
    expect(f[f.length - 1].transform).toContain("rotateY(0deg)");
    const angles = f.map((k) => Number(/rotateY\((-?[\d.]+)deg\)/.exec(String(k.transform))?.[1]));
    expect(Math.min(...angles)).toBeLessThan(-20);
    expect(PACED_EFFECTS).toContain("mirror");
  });

  it("«Зеркально» с отскоком как в замере K80 (текст): ребро на четверти пути, отскок −35° к 1,8 с из 4", () => {
    const f = buildFrames({ type: "mirror", direction: "right", bounce: true }, "in", size);
    const at = (o: number) => {
      const k = f.find((x) => Math.abs(Number(x.offset) - o) < 1e-6);
      return Number(/rotateY\((-?[\d.]+)deg\)/.exec(String(k?.transform))?.[1]);
    };
    expect(Math.abs(at(0.25) - 90)).toBeLessThan(8);
    expect(at(0.45)).toBeLessThan(-30);
    expect(at(0.375)).toBe(0);
    expect(f.filter((k) => Number(k.offset) >= 0.7).every((k) => String(k.transform).includes("rotateY(0deg)"))).toBe(true);
  });

  it("«Зеркально» без отскока как у Keynote (ширина фигуры по кадрам K80): ребром к 0,425 пути, к 0,3 повёрнута на ~132°, к 0,575 — на ~42°", () => {
    const f = buildFrames({ type: "mirror", direction: "right", bounce: false }, "in", size);
    const angle = (u: number) => Number(/rotateY\((-?[\d.]+)deg\)/.exec(String(f.find((k) => Math.abs(Number(k.offset) - u) < 0.001)!.transform))![1]);
    expect(Math.abs(angle(0.425))).toBe(90);
    expect(Math.abs(angle(0.3))).toBeCloseTo(132, -1);
    expect(Math.abs(angle(0.575))).toBeCloseTo(42, -1);
  });

  it("«Зеркально» без отскока не заходит за ноль, вверх — по оси X", () => {
    const f = buildFrames({ type: "mirror", direction: "up", bounce: false }, "in", size);
    const angles = f.map((k) => Number(/rotateX\((-?[\d.]+)deg\)/.exec(String(k.transform))?.[1]));
    expect(angles.every((a) => Number.isFinite(a))).toBe(true);
    expect(angles.every((a) => a * angles[0] >= 0)).toBe(true);
  });

  it("«Куб» без отскока как у Keynote (ширина фигуры по кадрам K80): до 0,4 с из 4 не виден, встаёт ровно к 0,8 пути, тень грани уходит к 0,95", () => {
    const f = buildFrames({ type: "cube", direction: "right", bounce: false }, "in", size);
    expect(f.filter((k) => Number(k.offset) <= 0.1).every((k) => k.opacity === 0)).toBe(true);
    expect(f.some((k) => Number(k.offset) === 0.1)).toBe(true);
    expect(f.find((k) => /rotateY\(0deg\)/.test(String(k.transform)))?.offset).toBe(0.8);
    expect(f.find((k) => k.opacity === 1)?.offset).toBe(0.95);
  });

  it("«Жалюзи»: щели около 9 % полосы держатся до 0,74 пути, потом полосы смыкаются по одной справа налево к 0,82 (кадры K80 каждые 0,05 с, к 3,3 с из 4 квадрат сплошной)", () => {
    const f = buildFrames({ type: "blinds", direction: "left" }, "in", size);
    const closed = String(f[f.length - 1].clipPath);
    const at = (u: number) => String(f.filter((k) => Number(k.offset) <= u).at(-1)!.clipPath);
    expect(at(0.73)).not.toBe(closed);
    const mid = at(0.79);
    expect(mid).toMatch(/100% 0%, 100% 100%\)$/);
    expect(mid.startsWith("polygon(0% 100%")).toBe(false);
    const first = f.find((k) => String(k.clipPath) === closed);
    expect(Number(first?.offset)).toBeGreaterThan(0.8);
    expect(Number(first?.offset)).toBeLessThanOrEqual(0.825);
  });

  it("«Жалюзи» на тексте идут на 4 % длительности раньше, чем на фигуре (кривые проявления K80 и сверка R)", () => {
    expect(textLeadMs({ type: "blinds", direction: "left" }, 4000)).toBe(160);
    expect(textLeadMs({ type: "blinds", direction: "left" }, 2000)).toBe(80);
    expect(textLeadMs({ type: "dissolve" }, 4000)).toBe(0);
  });

  it("«Куб», «Зеркально» и «Вращение» в объёмном слое: перспектива как у Keynote, глубина грани — в точках экрана", () => {
    const depth = { scale: 0.5, perspective: 2016 };
    const cube = buildFrames({ type: "cube", direction: "right", bounce: false }, "in", size, { width: 200, height: 100 }, depth);
    expect(cube.every((k) => String(k.transform).startsWith("perspective(2016px) translateZ(-50px) rotateY("))).toBe(true);
    const mirror = buildFrames({ type: "mirror", direction: "up", bounce: true }, "in", size, { width: 200, height: 100 }, depth);
    expect(mirror.every((k) => /^perspective\(2016px\) rotateX\(/.test(String(k.transform)))).toBe(true);
    const spin = buildFrames({ type: "spin" }, "in", size, { width: 200, height: 100 }, depth);
    expect(spin.every((k) => /^perspective\(2016px\) rotateY\(/.test(String(k.transform)))).toBe(true);
    const flat = buildFrames({ type: "cube", direction: "right", bounce: false }, "in", size, { width: 200, height: 100 });
    expect(flat.some((k) => String(k.transform).includes("perspective"))).toBe(false);
  });

  it("«Жалюзи» на объекте открывают полосы из их середины", () => {
    const f = buildFrames({ type: "blinds", direction: "left" }, "in", size);
    expect(f[0].clipPath).toMatch(/^polygon\(/);
    const last = String(f[f.length - 1].clipPath);
    expect(last).toContain("0% 0%");
    expect(last).toContain("100% 0%");
    expect(String(f[0].clipPath).split(",").length).toBe(last.split(",").length);
  });

  it("«Жалюзи» как в замере K80: 7 полос, проявляются из прозрачности", () => {
    const f = buildFrames({ type: "blinds", direction: "left" }, "in", size);
    expect(String(f[0].clipPath).split(",").length).toBe(7 * 4);
    expect(f[0].opacity).toBe(0);
    expect(f[f.length - 1].opacity).toBe(1);
    const third = f.find((k) => k.offset !== undefined && Number(k.offset) >= 0.3 && Number(k.offset) <= 0.4);
    expect(Number(third?.opacity)).toBeLessThan(1);
  });

  it("«Жалюзи» на тексте — полосы по всей надписи, как на фигуре (видео K80); буквы «Кручения и масштабирования» крутятся из крупного", () => {
    expect(LETTER_EFFECTS).toContain("spinAndScale");
    expect(LETTER_EFFECTS).not.toContain("blinds");
    expect(NO_TEXT_CHOICE).toEqual(expect.arrayContaining(["blinds", "spinAndScale"]));
    const cw = buildFrames({ type: "spinAndScale", clockwise: true }, "in", size);
    const ccw = buildFrames({ type: "spinAndScale", clockwise: false }, "in", size);
    expect(cw[0].transform).toMatch(/rotate\(-\d+deg\) scale\([2-9]/);
    expect(ccw[0].transform).toMatch(/rotate\(\d+deg\)/);
    expect(cw[cw.length - 1]).toMatchObject({ opacity: 1, transform: "rotate(0deg) scale(1)" });
  });

  it("буква «Кручения и масштабирования» как у Keynote (замер K80 по пикселям): серой размытой в 16 раз крупнее, к пятой части пути в 6 раз, к трети втрое, дальше медленно садится", () => {
    const f = letterFrames({ type: "spinAndScale", clockwise: true }, "in")!;
    const pose = (k: Keyframe) => {
      const m = /rotate\((-?[\d.]+)deg\) scale\(([\d.]+)\)/.exec(String(k.transform))!;
      return { a: Number(m[1]), s: Number(m[2]) };
    };
    const blur = (k: Keyframe) => Number(/blur\(([\d.]+)px\)/.exec(String(k.filter))![1]);
    const at = (u: number) => f.find((k) => Math.abs(Number(k.offset) - u) < 0.012)!;
    expect(f[0].opacity).toBe(0);
    expect(pose(f[0]).s).toBeGreaterThanOrEqual(16);
    expect(pose(f[0]).a).toBeLessThanOrEqual(-40);
    // Проявляется серой и размытой: на 0,3–0,5 с у Keynote буква светло-серая с мягким краем.
    expect(Number(at(0.03).opacity)).toBeGreaterThan(0.1);
    expect(Number(at(0.03).opacity)).toBeLessThan(0.3);
    expect(pose(at(0.03)).s).toBeGreaterThanOrEqual(14);
    expect(Number(at(0.08).opacity)).toBeCloseTo(0.5, 1);
    expect(pose(at(0.08)).s).toBeCloseTo(10.5, 0);
    expect(blur(at(0.03))).toBeGreaterThan(blur(at(0.13)));
    expect(blur(at(0.13))).toBeGreaterThan(0);
    expect(blur(at(0.23))).toBe(0);
    expect(at(0.18).opacity).toBe(1);
    expect(pose(at(0.18)).s).toBeCloseTo(6.2, 1);
    expect(pose(at(0.385)).s).toBeCloseTo(2.7, 1);
    expect(pose(at(0.59)).s).toBeCloseTo(1.6, 1);
    expect(pose(at(0.9)).s).toBeCloseTo(1.15, 1);
    expect(f.at(-1)).toMatchObject({ opacity: 1, transform: "rotate(0deg) scale(1)", filter: "blur(0px)" });
    // Поздние куски у Keynote мельче на том же шаге пути: рост над обычным размером умножается на долю.
    expect(pose(letterFrames({ type: "spinAndScale", clockwise: true }, "in", 0.65)!.find((k) => k.offset === at(0.385).offset)!).s).toBeCloseTo(1 + 1.7 * 0.65, 2);
    expect(letterFrames({ type: "spinAndScale", clockwise: false }, "in")![0].transform).toMatch(/^rotate\(\d/);
    expect(letterFrames({ type: "dissolve" }, "in")).toBeUndefined();
  });

  it("«Куб» поворачивает грань из-за угла и с отскоком проскакивает", () => {
    const f = buildFrames({ type: "cube", direction: "right", bounce: true }, "in", size);
    const angles = f.map((k) => Number(/rotateY\((-?[\d.]+)deg\)/.exec(String(k.transform))?.[1]));
    expect(angles[0]).toBeLessThan(-45);
    expect(angles[angles.length - 1]).toBe(0);
    expect(Math.max(...angles)).toBeGreaterThan(0);
    expect(f[0].opacity).toBeLessThan(0.5);
    // Кадры K80 на тексте: к четверти пути (1 с из 4) надпись ещё серая — непрозрачность около 0,77.
    expect(Number(f.find((k) => k.offset === 0.25)?.opacity)).toBeCloseTo(0.77, 2);
    const calm = buildFrames({ type: "cube", direction: "right", bounce: false }, "in", size);
    expect(calm.every((k) => !/rotateY\([1-9]/.test(String(k.transform)))).toBe(true);
  });

  it("«Зеркально» и «Куб» без отскока как в замере K80 (фигура): проявляются медленно, к середине — около половины", () => {
    for (const effect of [
      { type: "mirror", direction: "right", bounce: false },
      { type: "cube", direction: "right", bounce: false },
    ] as const) {
      const f = buildFrames(effect, "in", size);
      expect(f[0].opacity).toBe(0);
      const mid = f.find((k) => Number(k.offset) >= 0.43 && Number(k.offset) <= 0.57);
      expect(Number(mid?.opacity)).toBeGreaterThan(0.3);
      expect(Number(mid?.opacity)).toBeLessThan(0.7);
      expect(f[f.length - 1].opacity).toBe(1);
    }
  });

  it("«Зеркально» и «Куб» на объекте без перспективы: WebKit сплющивает 3D у узлов SVG, перспектива даёт косой сдвиг", () => {
    for (const effect of [
      { type: "mirror", direction: "right", bounce: true },
      { type: "cube", direction: "up", bounce: false },
    ] as const) {
      expect(buildFrames(effect, "in", size).every((k) => !String(k.transform).includes("perspective("))).toBe(true);
    }
  });

  it("грань «Куба» — на глубине половины объекта, а не слайда", () => {
    const right = buildFrames({ type: "cube", direction: "right", bounce: true }, "in", size, { width: 200, height: 80 });
    expect(String(right[0].transform)).toContain("translateZ(-100px)");
    const up = buildFrames({ type: "cube", direction: "up", bounce: true }, "in", size, { width: 200, height: 80 });
    expect(String(up[0].transform)).toContain("translateZ(-40px)");
  });
});

describe("переход «Масштаб» по видео Keynote 14 (K98, K99)", () => {
  const zoom = (motion: "up" | "down" | "in" | "out", bounce = false) => transitionFrames(t({ type: "zoom", motion, bounce }));
  const scaleOf = (k: Keyframe | undefined) => Number(/scale\(([\d.]+)\)/.exec(String(k?.transform))?.[1]);
  const at = (frames: Keyframe[], offset: number) => frames.find((k) => Math.abs(Number(k.offset) - offset) < 1e-6);

  it("кадры заданы по замеру, без общего сглаживания показа", () => {
    for (const m of ["up", "down", "in", "out"] as const) expect(zoom(m).easing).toBe("linear");
  });

  it("«Вверх»: новый слайд вырастает из точки поверх старого и проявляется, старый стоит", () => {
    const f = zoom("up");
    expect(f.incomingOnTop).toBe(true);
    expect(f.outgoing).toEqual([]);
    expect(scaleOf(f.incoming[0])).toBeLessThan(0.1);
    expect(scaleOf(at(f.incoming, 0.5))).toBeGreaterThan(0.7);
    expect(scaleOf(at(f.incoming, 0.5))).toBeLessThan(0.8);
    expect(f.incoming.at(-1)).toMatchObject({ opacity: 1, transform: "scale(1)" });
    expect(f.incoming[0]).toMatchObject({ opacity: 0 });
  });

  it("«Вниз» — обратное «Вверх»: старый слайд уменьшается в точку и гаснет, новый стоит под ним", () => {
    const f = zoom("down");
    expect(f.incomingOnTop).toBe(false);
    expect(f.incoming).toEqual([]);
    expect(f.outgoing[0]).toMatchObject({ opacity: 1, transform: "scale(1)" });
    expect(scaleOf(f.outgoing.at(-1))).toBeLessThan(0.1);
    expect(f.outgoing.at(-1)).toMatchObject({ opacity: 0 });
  });

  it("«Внутрь»: новый слайд приходит крупным (около 4,6) и сжимается до своего размера; «Наружу» — старый улетает крупным", () => {
    const i = zoom("in");
    expect(i.incomingOnTop).toBe(true);
    expect(scaleOf(i.incoming[0])).toBeCloseTo(4.6, 1);
    expect(i.incoming.at(-1)).toMatchObject({ opacity: 1, transform: "scale(1)" });
    const o = zoom("out");
    expect(o.incomingOnTop).toBe(false);
    expect(scaleOf(o.outgoing.at(-1))).toBeCloseTo(4.6, 1);
    expect(o.outgoing.at(-1)).toMatchObject({ opacity: 0 });
  });

  it("«Отскок»: «Вверх» перелетает до 1,08 и проседает до 0,97; «Внутрь» проседает до 0,97 и отскакивает до 1,04", () => {
    const up = zoom("up", true).incoming.map(scaleOf);
    expect(Math.max(...up)).toBeCloseTo(1.08, 2);
    expect(Math.min(...up.slice(up.indexOf(Math.max(...up))))).toBeCloseTo(0.97, 2);
    expect(up.at(-1)).toBe(1);
    const inward = zoom("in", true).incoming.map(scaleOf);
    expect(Math.min(...inward)).toBeCloseTo(0.97, 2);
    expect(Math.max(...inward.slice(inward.indexOf(Math.min(...inward))))).toBeCloseTo(1.04, 2);
    expect(inward.at(-1)).toBe(1);
  });
});

describe("«Бельевая верёвка», «Капля», «Конфетти», «Сетка» (видео Keynote K101)", () => {
  const tr = (effect: Parameters<typeof t>[0]) => transitionFrames(t(effect));
  const angle = (k: Keyframe) => Number(/rotate\((-?[\d.]+)deg\)/.exec(String(k.transform))![1]);
  const moveX = (k: Keyframe) => Number(/translate\((-?[\d.]+)%/.exec(String(k.transform))![1]);

  it("«Бельевая верёвка» «Справа налево»: на чёрном фоне старый уезжает влево, новый приезжает справа и качается до остановки", () => {
    const f = tr({ type: "clothesline", direction: "left" });
    expect(f.backdrop).toBe("#000000");
    expect(moveX(f.outgoing.at(-1)!)).toBeLessThan(-100);
    expect(moveX(f.incoming[0])).toBeGreaterThan(100);
    expect(moveX(f.incoming.at(-1)!)).toBe(0);
    const swings = f.incoming.map(angle);
    // Переход через ноль считаем и тогда, когда в самой точке ноля стоит отдельный кадр.
    const tilted = swings.filter((a) => a !== 0);
    const signChanges = tilted.slice(1).filter((a, i) => a * tilted[i] < 0).length;
    expect(signChanges).toBeGreaterThanOrEqual(2);
    // Старый отстаёт низом, пока едет (G1: до 14°).
    expect(Math.max(...f.outgoing.map(angle).map(Math.abs))).toBe(14);
    expect(swings.at(-1)).toBe(0);
    // «Слева направо» — зеркально.
    const r = tr({ type: "clothesline", direction: "right" });
    expect(moveX(r.incoming[0])).toBeLessThan(-100);
    expect(angle(r.incoming[0])).toBe(-angle(f.incoming[0]));
  });

  it("«Бельевая верёвка» (K101 от видимого начала): старый уходит к 0,2 пути, новый на месте к 0,3, качание стихает к 0,8", () => {
    const f = tr({ type: "clothesline", direction: "left" });
    const gone = f.outgoing.find((k) => Math.abs(moveX(k)) >= 125)!;
    expect(Number(gone.offset)).toBeLessThanOrEqual(0.2);
    const placed = f.incoming.find((k) => moveX(k) === 0)!;
    expect(Number(placed.offset)).toBeLessThanOrEqual(0.3);
    const still = f.incoming.find((_, i) => f.incoming.slice(i).every((q) => angle(q) === 0))!;
    expect(Number(still.offset)).toBeLessThanOrEqual(0.8);
    // Покадровый замер K101 против M123: на 10 % старый уже ушёл на 62 % ширины, новый качается до 11,7° и обратно до 3,8°.
    expect(Math.abs(moveX(f.outgoing.find((k) => k.offset === 0.1)!))).toBe(62);
    expect(Math.max(...f.incoming.filter((k) => Number(k.offset) > 0.3).map((k) => Math.abs(angle(k))))).toBe(11.7);
    expect(Math.abs(angle(f.incoming.find((k) => k.offset === 0.525)!))).toBe(3.8);
    // Пары R M123: на 10 % новый уже выглядывает справа (край ≈95 % ширины), на 24 % ему ещё ≈16 % до места.
    expect(Math.abs(moveX(f.incoming.find((k) => k.offset === 0.1)!))).toBeLessThan(100);
    expect(Math.abs(moveX(f.incoming.find((k) => k.offset === 0.14)!))).toBe(75);
    expect(Math.abs(moveX(f.incoming.find((k) => k.offset === 0.258)!))).toBe(20);
  });

  it("«Капля» (K101, пары j-k14d): из середины до краёв расходятся 3–4 мягких тёмных кольца, внутри колец проступает новый слайд", () => {
    const f = tr({ type: "droplet" });
    expect(f.incomingOnTop).toBe(true);
    const o = f.overlay!;
    expect(o.background).toMatch(/^radial-gradient\(/);
    const rings = o.background.match(/rgba\(0, 0, 0, 0\.[1-9]\d*\)/g) ?? [];
    expect(rings.length).toBeGreaterThanOrEqual(3);
    expect(rings.length).toBeLessThanOrEqual(4);
    // Передний фронт темнее внутренних колец.
    const alpha = rings.map((r) => Number(r.match(/0\.\d+/)![0]));
    expect(alpha.at(-1)).toBe(Math.max(...alpha));
    // Кольца растут из точки и к краю светлеют.
    expect(o.keyframes[0].transform).toContain("scale(0)");
    expect(o.keyframes.at(-1)!.transform).toContain("scale(1)");
    expect(o.keyframes.at(-1)!.opacity).toBeLessThan(o.keyframes[1].opacity as number);
    // Кольца растут медленно (K101: к 0,6 длительности фронт на четверти пути до углов), внутри кольца пусто.
    const scaleAt = (k: Keyframe) => parseFloat(String(k.transform).split("scale(")[1]);
    const mid = o.keyframes.filter((k) => (k.offset as number) >= 0.55 && (k.offset as number) <= 0.65);
    expect(mid.length).toBeGreaterThan(0);
    for (const k of mid) expect(scaleAt(k)).toBeLessThanOrEqual(0.35);
    expect(o.background).toMatch(/transparent 4\d%/);
    // Кольцо закрывает углы экрана 1920×1080.
    expect(o.size).toBeGreaterThanOrEqual(Math.hypot(1920, 1080));
    // Новый слайд виден внутри фронта: круг растёт с теми же долями пути до углов.
    expect(f.incoming.map((k) => k.offset)).toEqual(o.keyframes.map((k) => k.offset));
    expect(f.incoming[0].clipPath).toBe("circle(0% at 50% 50%)");
    expect(parseFloat(String(f.incoming.at(-1)!.clipPath).slice(7))).toBeGreaterThanOrEqual(71);
  });

  it("«Конфетти» (K101, пары j-k14d): старый слайд крошится по всему экрану пятнышками ≈3 px от краёв к середине, крошки редеют и гаснут", () => {
    const f = tr({ type: "confetti", gravity: false });
    expect(f.incomingOnTop).toBe(false);
    // Новый слайд вырастает из чуть меньшего на чёрном фоне — по краям чёрная рамка (кадры j-k14e).
    expect(f.backdrop).toBe("#000000");
    expect(f.incoming[0].transform).toMatch(/scale\(0\.[89]\d*\)/);
    expect(f.incoming.at(-1)!.transform).toBe("scale(1)");
    // Крошки видны и на белом слайде: поверх — тёмная крошка, которая редеет и гаснет.
    const dark = f.overlay!;
    expect((dark.background.match(/url\(/g) ?? []).length).toBeGreaterThanOrEqual(2);
    expect(dark.size).toBeGreaterThanOrEqual(Math.hypot(1920, 1080));
    expect(dark.keyframes.at(-1)!.opacity).toBe(0);
    const m = f.outgoingMask!;
    const layers = m.image.split(/,\s*(?=url|linear|radial)/);
    expect(layers.length).toBe(4);
    expect(m.repeat).toBe("repeat, repeat, repeat, no-repeat");
    for (const l of layers.slice(0, 3)) {
      const svg = decodeURIComponent(l);
      expect((svg.match(/<rect /g) ?? []).length).toBeGreaterThanOrEqual(40);
    }
    // Крошка на экране — около 3 px: плитка maskSize px, крошка 3 из 48 единиц плитки.
    const tile = parseFloat(String(f.outgoing[0].maskSize));
    expect((tile * 3) / 48).toBeGreaterThanOrEqual(2);
    expect((tile * 3) / 48).toBeLessThanOrEqual(4);
    // Сплошная часть сжимается от краёв к середине.
    const solid = (k: Keyframe) => String(k.maskSize).split(",").at(-1)!.trim();
    expect(parseFloat(solid(f.outgoing[0]))).toBeGreaterThanOrEqual(200);
    // Сплошного куска почти сразу нет: у Keynote к 0,3 с крошится весь слайд.
    expect(f.outgoing.find((k) => solid(k) === "0% 0%")!.offset as number).toBeLessThanOrEqual(0.2);
    // Слоёв крошки становится меньше: сколько слоёв с ненулевым размером — не растёт.
    const alive = f.outgoing.map((k) => String(k.maskSize).split(",").slice(0, 3).filter((v) => !v.trim().startsWith("0px")).length);
    expect(alive[0]).toBe(3);
    expect(alive.slice(1).every((n, i) => n <= alive[i])).toBe(true);
    expect(Math.min(...alive)).toBeLessThanOrEqual(1);
    expect(f.outgoing.at(-1)!.opacity).toBe(0);
    // «Гравитация»: крошки падают вниз, «Невесомость» — нет.
    const fall = (k: Keyframe) => parseFloat(String(k.maskPosition).split(",")[0].trim().split(" ")[1]);
    const g = tr({ type: "confetti", gravity: true });
    expect(fall(g.outgoing.at(-1)!)).toBeGreaterThan(fall(g.outgoing[0]) + 100);
    expect(Math.abs(fall(f.outgoing.at(-1)!) - fall(f.outgoing[0]))).toBeLessThan(40);
  });

  it("«Сетка» (замер K101): слайд уходит в стену клеток с чёрными швами 4 %, стена едет на клетку, новый вырастает из соседней", () => {
    const stage = { width: 1920, height: 1080 };
    const f = transitionFrames(t({ type: "grid", direction: "right" }), stage, { background: "#123456" });
    const pose = (k: Keyframe) => {
      const m = /translate\((-?[\d.]+)px, (-?[\d.]+)px\) scale\(([\d.]+)\)/.exec(String(k.transform))!;
      return { x: Number(m[1]), y: Number(m[2]), s: Number(m[3]) };
    };
    const at = (frames: Keyframe[], offset: number) => frames.find((k) => Math.abs((k.offset as number) - offset) < 1e-6)!;
    // Пустые клетки — цвета фона слайда, швы чёрные — узором фона сцены.
    expect(f.backdrop).toMatch(/^linear-gradient\(to right, #000 .*, linear-gradient\(to bottom, #000 .*, #123456$/);
    expect(f.overlay).toBeUndefined();
    expect(f.easing).toBe("linear");
    // Начало и конец — слайд во весь экран.
    expect(pose(f.outgoing[0])).toEqual({ x: 0, y: 0, s: 1 });
    expect(pose(f.incoming.at(-1)!)).toEqual({ x: 0, y: 0, s: 1 });
    // К трети пути слайд — клетка 0,67 экрана, стена ещё стоит.
    expect(pose(at(f.outgoing, 0.325)).s).toBeCloseTo(0.669, 2);
    expect(pose(at(f.outgoing, 0.325)).x).toBeCloseTo(0, 0);
    // Половина сдвига — к 0,5 пути; новый слайд — ровно в соседней клетке слева (шаг клетки — 1,04 её ширины).
    const mid = pose(at(f.outgoing, 0.5)), midIn = pose(at(f.incoming, 0.5));
    expect(mid.s).toBeCloseTo(0.669, 2);
    expect(mid.x - midIn.x).toBeCloseTo(0.669 * 1.04 * 1920, 0);
    expect(mid.x).toBeGreaterThan(0.4 * 0.669 * 1.04 * 1920);
    expect(mid.x).toBeLessThan(0.65 * 0.669 * 1.04 * 1920);
    // К 0,7 пути новый на месте, дальше растёт; без фона слайда клетки белые.
    expect(pose(at(f.incoming, 0.7)).x).toBeCloseTo(0, 0);
    expect(transitionFrames(t({ type: "grid", direction: "up" }), stage).backdrop).toMatch(/, #ffffff$/);
    expect(pose(at(transitionFrames(t({ type: "grid", direction: "up" }), stage).outgoing, 0.5)).y).toBeLessThan(0);
  });

  it("«Сетка»: швы — узор фона сцены без своего слоя, едут плиткой размером и местом клетки (накладка стоила +110 МБ)", () => {
    const stage = { width: 1920, height: 1080 };
    for (const direction of ["right", "up"] as const) {
      const f = transitionFrames(t({ type: "grid", direction }), stage);
      expect(f.overlay).toBeUndefined();
      const first = f.backdropFrames![0], small = f.backdropFrames!.find((k) => (k.offset as number) >= 0.5)!;
      // В начале клетка — весь экран со швом 4 %, её середина — середина экрана.
      expect(first.backgroundSize).toBe("1996.8px 1123.2px, 1996.8px 1123.2px");
      expect(first.backgroundPosition).toBe("-38.4px -21.6px, -38.4px -21.6px");
      // В середине пути клетка меньше экрана.
      expect(parseFloat(String(small.backgroundSize))).toBeLessThan(1920);
    }
  });
});

describe("«Жалюзи», «Кручение», «Двери», «Перелистывание» (видео Keynote K105)", () => {
  const tr = (effect: Parameters<typeof t>[0]) => transitionFrames(t(effect));
  const turn = (k: Keyframe, axis: "X" | "Y") => Number(new RegExp(`rotate${axis}\\((-?[\\d.]+)deg\\)`).exec(String(k.transform))![1]);
  const outs = (f: ReturnType<typeof tr>) => f.pieces!.filter((p) => p.of === "outgoing");
  const ins = (f: ReturnType<typeof tr>) => f.pieces!.filter((p) => p.of === "incoming");
  // Точка (x, y) сцены на куске `p` в кадре `s`: кадры куска — в координатах его рамки.
  const apply = (p: ReturnType<typeof outs>[number], s: number, x: number, y: number) => {
    const b = p.box!, k = p.keyframes.at(s)!;
    const m = /matrix3d\(([^)]+)\)/.exec(String(k.transform))![1].split(",").map(Number);
    const lx = x - b.x, ly = y - b.y, w = m[3] * lx + m[7] * ly + m[15];
    return [b.x + (m[0] * lx + m[4] * ly + m[12]) / w, b.y + (m[1] * lx + m[5] * ly + m[13]) / w];
  };

  it("«Жалюзи» без WebGL — те же призмы 120°: старая грань уходит на угол blindsPrismAngle, новая на 120° позади неё; обратная сторона грани не видна", () => {
    const f = tr({ type: "blinds", direction: "left" });
    expect(outs(f)).toHaveLength(7);
    expect(ins(f)).toHaveLength(7);
    const at = (p: { keyframes: Keyframe[] }, t: number) => p.keyframes.find((k) => k.offset === t)!;
    const light = (k: Keyframe) => Number(/brightness\(([\d.]+)\)/.exec(String(k.filter))![1]);
    outs(f).forEach((p, i) => {
      expect(turn(p.keyframes[0], "Y")).toBe(0);
      expect(Math.abs(turn(p.keyframes.at(-1)!, "Y"))).toBe(120);
      expect(p.origin).toBe("50% 50%");
      expect(String(p.keyframes[0].transform)).toContain(`translate3d(${Math.round(((i + 0.5) / 7 - 0.5) * 1920 * 100) / 100}px, 0px, `);
    });
    for (const p of ins(f)) {
      expect(Math.abs(turn(p.keyframes[0], "Y"))).toBe(120);
      expect(p.keyframes[0].opacity).toBe(0);
      expect(turn(p.keyframes.at(-1)!, "Y")).toBe(0);
    }
    // 35 % — 66,5° (K105 в записях M123): обе грани видны, старая белая, новая со светом 0,49; 70 % — 142°: старая отвернулась.
    const o = at(outs(f)[3], 0.35), n = at(ins(f)[3], 0.35);
    expect(Math.abs(turn(o, "Y"))).toBe(66.5);
    expect(Math.abs(turn(n, "Y"))).toBe(53.5);
    expect([o.opacity, n.opacity, light(o), light(n)]).toEqual([1, 1, 1, 0.49]);
    expect(at(outs(f)[3], 0.7).opacity).toBe(0);
    // Ось призмы — за гранью на радиус вписанной окружности: ширина полосы / (2√3).
    expect(String(o.transform)).toContain(`, ${-Math.round((1920 / 7 / (2 * Math.sqrt(3))) * 100) / 100}px)`);
    expect(outs(f)[0].clip).toMatch(/^inset\(0% [\d.]+% 0% 0%\)$/);
    expect(outs(f)[6].clip).toMatch(/^inset\(0% 0% 0% [\d.]+%\)$/);
    const d = tr({ type: "blinds", direction: "down" });
    expect(Math.abs(turn(outs(d)[0].keyframes.at(-1)!, "X"))).toBe(120);
    expect(outs(d)[0].clip).toMatch(/^inset\(0% 0% [\d.]+% 0%\)$/);
  });

  it("«Кручение»: кадры ломтиков без сглаживания между собой (step-end) — иначе браузер раскладывает matrix3d на повороты и ломтики разлетаются", () => {
    const f = tr({ type: "twist", direction: "right", tilt: 3.3 });
    for (const p of [...outs(f), ...ins(f)]) expect(p.keyframes.slice(0, -1).every((k) => k.easing === "step-end")).toBe(true);
    expect(outs(f)[0].keyframes.length).toBeGreaterThanOrEqual(90);
  });

  it("«Кручение»: тень плавно меняется вдоль ленты — у соседних кусков на общем крае она одна, без полос", () => {
    const f = tr({ type: "twist", direction: "right", tilt: 3.3 });
    // У ломтика два треугольника подряд: соседние ломтики — через один.
    const o = outs(f), n = o.length / 2;
    const alphas = (k: Keyframe) => [...String(k.background).matchAll(/rgba\(0, 0, 0, ([\d.]+)\)/g)].map((m) => Number(m[1]));
    for (const p of [...o, ...ins(f)]) {
      expect(p.shade).toHaveLength(p.keyframes.length);
      for (const k of p.keyframes) expect(k.filter).toBeUndefined();
    }
    let shaded = 0;
    for (let s = 0; s < o[0].keyframes.length; s++)
      for (let i = 0; i + 1 < n; i++) {
        const a = alphas(o[2 * i].shade![s]), b = alphas(o[2 * i + 2].shade![s]);
        expect(a).toHaveLength(2);
        expect(Math.abs(a[1] - b[0])).toBeLessThan(0.02);
        if (a[0] !== a[1]) shaded++;
      }
    expect(shaded).toBeGreaterThan(0);
  });

  it("«Кручение»: углы каждого ломтика перед камерой (w > 0 у matrix3d) — иначе браузер рисует ломтик осколками", () => {
    for (const direction of ["left", "right"] as const) {
      const f = tr({ type: "twist", direction, tilt: 3.3 });
      // У ломтика два треугольника подряд, рамка — во всю высоту.
      const o = outs(f), n = o.length / 2;
      for (const pieces of [o, ins(f)])
        pieces.forEach((p, j) => {
          // Кадры — в координатах рамки куска: проверяем углы самой рамки.
          const { width: bw, height: bh } = p.box!;
          expect(p.box!.x).toBeCloseTo((Math.floor(j / 2) / n) * 1920, 1);
          expect(p.box!.y).toBe(0);
          expect(p.clip).toMatch(/^polygon\(/);
          for (const k of p.keyframes) {
            const m = /matrix3d\(([^)]+)\)/.exec(String(k.transform))![1].split(",").map(Number);
            for (const [x, y] of [[0, 0], [bw, 0], [bw, bh], [0, bh]]) expect(m[3] * x + m[7] * y + m[15]).toBeGreaterThan(0);
          }
        });
    }
  });

  it("«Кручение»: соседние куски сходятся по всей длине стыка, а не только в углах — прямые на слайде без лесенки (сверка R)", () => {
    for (const direction of ["left", "right"] as const) {
      const f = tr({ type: "twist", direction, tilt: 3.3 });
      for (const pieces of [outs(f), ins(f)]) {
        const n = pieces.length / 2, W = 1920, H = 1080;
        for (let s = 0; s < pieces[0].keyframes.length; s += 6) {
          const near = (a: number[], b: number[]) => expect(Math.hypot(a[0] - b[0], a[1] - b[1])).toBeLessThan(0.5);
          for (let i = 0; i < n; i++) {
            const [up, down] = [pieces[2 * i], pieces[2 * i + 1]];
            // Диагональ ломтика: общая у двух его треугольников.
            for (const u of [0.25, 0.5, 0.75]) near(apply(up, s, ((i + u) / n) * W, u * H), apply(down, s, ((i + u) / n) * W, u * H));
            // Край ломтика: правый у верхнего треугольника, левый — у нижнего треугольника соседа.
            if (i + 1 < n) for (const y of [0, 270, 540, 810, H]) near(apply(up, s, ((i + 1) / n) * W, y), apply(pieces[2 * i + 3], s, ((i + 1) / n) * W, y));
          }
        }
      }
    }
  });

  it("«Кручение»: на тяжёлых слайдах (много узлов) кусков вдвое меньше — копия слайда на каждый кусок дорогая", () => {
    const light = transitionFrames(t({ type: "twist", direction: "right", tilt: 3.3 }), { width: 1920, height: 1080 }, { slideNodes: 100 });
    const heavy = transitionFrames(t({ type: "twist", direction: "right", tilt: 3.3 }), { width: 1920, height: 1080 }, { slideNodes: 5000 });
    expect(heavy.pieces!.length).toBe(light.pieces!.length / 2);
    expect(outs(heavy).length / 2).toBeGreaterThanOrEqual(12);
  });

  it("«Кручение»: «Наклон» из чужого файла вне 1–10 зажат, не число — 3,3; кадры без NaN", () => {
    expect(twistTiming(NaN)).toEqual(twistTiming(3.3));
    expect(twistTiming(Infinity)).toEqual(twistTiming(3.3));
    expect(twistTiming(100)).toEqual(twistTiming(10));
    expect(twistTiming(-5)).toEqual(twistTiming(1));
    for (const tilt of [NaN, -5, 100]) {
      const f = tr({ type: "twist", direction: "right", tilt });
      for (const p of f.pieces!) for (const k of p.keyframes) expect(String(k.transform)).not.toMatch(/NaN|Infinity/);
    }
  });

  it("«Кручение»: «Наклон» больше — дальний край отстаёт сильнее, а каждый край переворачивается быстрее (K106: 3,3 и 10)", () => {
    const lo = twistTiming(1), def = twistTiming(3.3), hi = twistTiming(10);
    expect(def.spread).toBeCloseTo(0.25, 2);
    expect(def.span).toBeCloseTo(0.45, 2);
    expect(hi.spread).toBeCloseTo(0.5, 2);
    expect(hi.span).toBeCloseTo(0.3, 2);
    expect(lo.spread).toBeLessThan(def.spread);
    expect(lo.span).toBeGreaterThan(def.span);
    for (const t of [lo, def, hi]) expect(t.start + t.spread + t.span).toBeLessThanOrEqual(1);
    // Эффект берёт «Наклон» из перехода: в середине пути при 10 перевёрнуто меньше ломтиков, чем при 1.
    const turned = (tilt: number) => {
      const f = tr({ type: "twist", direction: "right", tilt });
      return outs(f).filter((p) => p.keyframes[Math.floor(p.keyframes.length / 2)].opacity === 0).length;
    };
    expect(turned(10)).toBeLessThan(turned(1));
  });

  it("«Кручение» «Слева направо»: слайд скручивается цельной лентой — левый край поворачивается раньше правого, на обороте новый слайд", () => {
    const f = tr({ type: "twist", direction: "right", tilt: 3.3 });
    const o = outs(f);
    expect(o.length).toBeGreaterThanOrEqual(12);
    expect(ins(f)).toHaveLength(o.length);
    const mid = Math.floor(o[0].keyframes.length / 2);
    // На середине левый край уже перевернулся (виден новый слайд), правый ещё лицом.
    expect(o[0].keyframes[mid].opacity).toBe(0);
    expect(ins(f)[0].keyframes[mid].opacity).toBe(1);
    expect(o.at(-1)!.keyframes[mid].opacity).toBe(1);
    // В начале — ровный старый слайд, в конце — ровный новый.
    for (const p of o) expect(apply(p, 0, p.box!.x + 10, p.box!.y + 10).map(Math.round)).toEqual([p.box!.x + 10, p.box!.y + 10]);
    for (const p of ins(f)) {
      expect(apply(p, -1, p.box!.x + 10, p.box!.y + 10).map(Math.round)).toEqual([p.box!.x + 10, p.box!.y + 10]);
      expect(p.keyframes.at(-1)!.opacity).toBe(1);
    }
    for (const p of o) expect(p.keyframes.at(-1)!.opacity).toBe(0);
    // «Справа налево» — первым поворачивается правый край.
    const l = outs(tr({ type: "twist", direction: "left", tilt: 3.3 }));
    expect(l.at(-1)!.keyframes[mid].opacity).toBe(0);
    expect(l[0].keyframes[mid].opacity).toBe(1);
  });

  it("«Двери»: половины старого слайда распахиваются к зрителю на петлях у краёв, новый слайд выезжает из глубины", () => {
    const f = tr({ type: "doors" });
    const [left, right] = outs(f);
    // Петли у внешних краёв, камера у середины сцены: петля — сдвигом на полширины.
    expect([left.origin, right.origin]).toEqual(["50% 50%", "50% 50%"]);
    expect(String(left.keyframes[0].transform)).toBe("perspective(2400px) translateX(-960px) rotateY(0deg) translateX(960px)");
    expect(left.clip).toBe("inset(0% 50% 0% 0%)");
    expect(right.clip).toBe("inset(0% 0% 0% 50%)");
    // Створки идут к зрителю: внутренние края выходят за экран.
    expect(turn(left.keyframes.at(-1)!, "Y")).toBeLessThan(-60);
    expect(turn(right.keyframes.at(-1)!, "Y")).toBeGreaterThan(60);
    expect(f.incomingOnTop).toBe(false);
    expect(f.incoming[0]).toMatchObject({ transform: "scale(0.42)", filter: "brightness(0.3)" });
    expect(f.incoming.at(-1)!.transform).toBe("scale(1)");
  });

  it("«Перелистывание» «Справа налево»: угол страницы загибается снизу справа, сгиб уходит влево вверх, под страницей новый слайд", () => {
    const f = tr({ type: "pageFlip", direction: "left" });
    expect(f.incomingOnTop).toBe(false);
    const points = (k: Keyframe) => String(k.clipPath).replace(/^polygon\(|\)$/g, "").split(",").map((p) => p.trim().split(" ").map(parseFloat));
    // В начале страница целая, в конце от неё ничего не осталось.
    const area = (k: Keyframe) => {
      const p = points(k);
      return Math.abs(p.reduce((s, [x, y], i) => { const [x2, y2] = p[(i + 1) % p.length]; return s + x * y2 - x2 * y; }, 0)) / 2;
    };
    expect(area(f.outgoing[0])).toBeCloseTo(10000, 0);
    expect(area(f.outgoing.at(-1)!)).toBeLessThan(1);
    // Все кадры с одинаковым числом точек — иначе обрезка не плывёт плавно.
    expect(new Set(f.outgoing.map((k) => points(k).length)).size).toBe(1);
    // Keynote держит страницу целой до ~0,45 пути, затем сгиб проходит быстро (K105) — первым пропадает нижний правый угол.
    const at = (u: number) => f.outgoing.reduce((b, x) => (Math.abs(Number(x.offset) - u) < Math.abs(Number(b.offset) - u) ? x : b));
    expect(area(at(0.4))).toBeCloseTo(10000, 0);
    expect(area(at(0.55))).toBeLessThan(9990);
    // На 0,95 у Keynote ещё видна полоса страницы у левого края (около 12 % кадра), уходит она в самом конце (K105 против M123).
    expect(area(at(0.95))).toBeGreaterThan(500);
    expect(area(at(0.95))).toBeLessThan(2000);
    const k = at(0.7);
    const inside = (x: number, y: number) => {
      const p = points(k); let c = false;
      for (let i = 0, j = p.length - 1; i < p.length; j = i++) if ((p[i][1] > y) !== (p[j][1] > y) && x < ((p[j][0] - p[i][0]) * (y - p[i][1])) / (p[j][1] - p[i][1]) + p[i][0]) c = !c;
      return c;
    };
    expect(inside(99, 99)).toBe(false);
    expect(inside(1, 1)).toBe(true);
    // Загиб — полоса поверх, вдоль сгиба.
    expect(f.overlay!.width).toBeGreaterThan(0);
    expect(f.overlay!.keyframes.length).toBe(f.outgoing.length);
    // Загиб отбрасывает мягкую тень на страницу под ним.
    expect(f.overlay!.shadow).toMatch(/drop-shadow\(.*rgba\(0, 0, 0, 0\.\d+\)\)/);
  });

  it("«Перелистывание»: загиб — трубка вдвое шире прежней (0,07 → ≈0,14, сверка R), светлая у сгиба и тёмная к внешнему краю, край чёткий (кадры K105 2–3, сверка R)", () => {
    const f = tr({ type: "pageFlip", direction: "left" });
    const o = f.overlay!;
    // Полоса повёрнута так, что её правый край (100 %) смотрит туда, куда идёт сгиб, — это сторона сгиба.
    const greys = [...o.background.matchAll(/#([0-9a-f]{2})[0-9a-f]{4}/g)].map((m) => parseInt(m[1], 16));
    expect(greys.at(-1)!).toBeGreaterThanOrEqual(0xe8);
    expect(greys[0]).toBeLessThan(0xa0);
    expect(o.width!).toBeGreaterThanOrEqual(1920 * 0.12);
    expect(o.width!).toBeLessThanOrEqual(1920 * 0.16);
    // Тень мягкая, но не размывает внешний край трубки.
    expect(Number(/drop-shadow\([^)]*?(\d+)px rgba/.exec(o.shadow!)![1])).toBeLessThanOrEqual(10);
  });
});

describe("«Дверь-вертушка», «Зеркальное отображение», «Отражение», «Со свистом» (видео Keynote K108)", () => {
  const tr = (effect: Parameters<typeof t>[0]) => transitionFrames(t(effect));
  const turnOf = (k: Keyframe, axis: "X" | "Y" | "Z") => Number(new RegExp(`rotate${axis}\\((-?[\\d.]+)deg\\)`).exec(String(k.transform))![1]);
  const light = (k: Keyframe) => Number(/brightness\(([\d.]+)\)/.exec(String(k.filter))![1]);

  it("куски со слоем 2 рисуются поверх кусков со слоем 1, даже если слой 1 у нового слайда (он выше старого)", () => {
    for (const effect of [{ type: "revolvingDoor", direction: "left", bounce: true }, { type: "revolvingDoor", direction: "right", bounce: false }, { type: "flop", direction: "down" }, { type: "flop", direction: "up" }] as const) {
      const f = tr(effect);
      // Слайды в показе: новый над старым, как задаёт сам переход.
      const slideZ = (of: string) => (of === "incoming" ? (f.incomingOnTop ? "2" : "1") : f.incomingOnTop ? "1" : "2");
      const z = (layer: number) => f.pieces!.filter((p) => p.layer === layer).map((p) => Number(pieceZIndex(p, slideZ(p.of))));
      expect(z(2).length, effect.type).toBe(2);
      expect(Math.min(...z(2)), `${effect.type} ${effect.direction}`).toBeGreaterThan(Math.max(...z(1)));
      // У каждого слоя есть куски обоих слайдов: без своего слоя старый кусок 2 ушёл бы под новый кусок 1.
      expect(new Set(f.pieces!.filter((p) => p.layer === 2).map((p) => p.of)).size).toBe(2);
      expect(new Set(f.pieces!.filter((p) => p.layer === 1).map((p) => p.of)).size).toBe(2);
    }
    // Кусок без своего слоя остаётся в слое своего слайда.
    expect(pieceZIndex({ of: "outgoing", origin: "50% 50%", keyframes: [] }, "1")).toBe("1");
  });

  it("«Дверь-вертушка» «Справа налево»: створки крестом на оси в середине — старый уходит правой стороной вглубь, новый приходит слева", () => {
    const f = tr({ type: "revolvingDoor", direction: "left", bounce: true });
    const piece = (of: string, layer: number) => f.pieces!.find((p) => p.of === of && p.layer === layer)!;
    const outNear = piece("outgoing", 2), incNear = piece("incoming", 2), outFar = piece("outgoing", 1), incFar = piece("incoming", 1);
    // Куски — половины слайда в своих рамках (вдвое меньше памяти); ось — середина слайда, поворот без сдвига вглубь.
    expect(String(outNear.keyframes[5].transform)).not.toMatch(/translateZ/);
    expect(outNear.box).toEqual({ x: 0, y: 0, width: 962, height: 1080 });
    expect(outNear.origin).toBe("960px 50%");
    expect(incNear.box).toEqual({ x: 958, y: 0, width: 962, height: 1080 });
    expect(incNear.origin).toBe("2px 50%");
    expect(outFar.box).toEqual({ x: 960, y: 0, width: 960, height: 1080 });
    expect(outFar.origin).toBe("0px 50%");
    expect(incFar.box).toEqual({ x: 0, y: 0, width: 960, height: 1080 });
    // Как у Keynote (K108): правая сторона старого уходит вглубь (rotateY положительный), ближе к зрителю его левая половина,
    // у нового — правая.
    expect(turnOf(outNear.keyframes[0], "Y")).toBe(0);
    expect(turnOf(outNear.keyframes.at(-1)!, "Y")).toBe(90);
    expect(turnOf(incNear.keyframes[0], "Y")).toBe(-90);
    expect(turnOf(incNear.keyframes.at(-1)!, "Y")).toBe(0);
    // Ход Keynote: медленный разгон, к 30 % створка прошла треть пути, к половине — встала.
    const turnAt = (u: number) => 90 + turnOf(incNear.keyframes.reduce((b, k) => (Math.abs(Number(k.offset) - u) < Math.abs(Number(b.offset) - u) ? k : b)), "Y");
    expect(turnAt(0.12)).toBeLessThan(12);
    expect(turnAt(0.3)).toBeGreaterThan(24);
    expect(turnAt(0.3)).toBeLessThan(36);
    expect(turnAt(0.55)).toBeGreaterThan(87);
    // «Отскок»: новый слайд проскакивает за ноль (около 8°) и возвращается.
    const over = Math.max(...incNear.keyframes.map((k) => turnOf(k, "Y")));
    expect(over).toBeGreaterThan(5);
    expect(over).toBeLessThan(11);
    expect(f.backdrop).toBe("#000000");
    // Ребром слайд скрыт: старый в конце, новый в начале.
    expect(outNear.keyframes.at(-1)!.opacity).toBe(0);
    expect(incNear.keyframes[0].opacity).toBe(0);
    expect(incNear.keyframes.at(-1)!.opacity).toBe(1);
    // Без «Отскока» — без проскока, тот же путь.
    const calm = tr({ type: "revolvingDoor", direction: "left", bounce: false }).pieces!.find((p) => p.of === "incoming" && p.layer === 2)!;
    expect(Math.max(...calm.keyframes.map((k) => turnOf(k, "Y")))).toBeLessThanOrEqual(0);
    // «Слева направо» — зеркально.
    const r = tr({ type: "revolvingDoor", direction: "right", bounce: true }).pieces!.find((p) => p.of === "incoming" && p.layer === 2)!;
    expect(turnOf(r.keyframes[0], "Y")).toBe(90);
    expect(r.box).toEqual({ x: 0, y: 0, width: 962, height: 1080 });
  });

  it("«Зеркальное отображение» «Сверху вниз»: верхняя половина складывается по средней линии и ложится на нижнюю, затемнение — градиентом", () => {
    const f = tr({ type: "flop", direction: "down" });
    expect(f.outgoing).toEqual([]);
    expect(f.incoming).toEqual([]);
    const [underTop, outBottom, outFlap, inFlap] = f.pieces!;
    // Половины в своих рамках, без фильтров: фильтр яркости на копии слайда — лишний буфер на весь экран (+434 МБ).
    expect(underTop).toMatchObject({ of: "incoming", box: { x: 0, y: 0, width: 1920, height: 540 } });
    expect(outBottom).toMatchObject({ of: "outgoing", box: { x: 0, y: 540, width: 1920, height: 540 } });
    expect(outFlap).toMatchObject({ of: "outgoing", box: { x: 0, y: 0, width: 1920, height: 540 }, origin: "50% 100%" });
    expect(inFlap).toMatchObject({ of: "incoming", box: { x: 0, y: 540, width: 1920, height: 540 }, origin: "50% 0%" });
    for (const p of f.pieces!) for (const k of p.keyframes) expect(k.filter).toBeUndefined();
    // Створки — над неподвижными половинами, иначе новый слайд (он сверху) спрячет складывающуюся половину старого.
    expect(outFlap.layer!).toBeGreaterThan(underTop.layer!);
    expect(inFlap.layer!).toBeGreaterThan(outBottom.layer!);
    expect(turnOf(outFlap.keyframes[0], "X")).toBe(0);
    expect(turnOf(inFlap.keyframes.at(-1)!, "X")).toBe(0);
    // Ход по кадрам K108 (2 с, начало через 0,35 с после нажатия): до половины почти стоит, ребром — к 77 %.
    // Камера близко, как у «Отражения» (1,61 ширины): поднятая створка крупнее и закрывает верх экрана.
    const near = (frames: Keyframe[], u: number) => frames.reduce((b, k) => (Math.abs(Number(k.offset) - u) < Math.abs(Number(b.offset) - u) ? k : b));
    const flapAt = (u: number) => Math.abs(turnOf(near(outFlap.keyframes, u), "X"));
    const backAt = (u: number) => Math.abs(turnOf(near(inFlap.keyframes, u), "X"));
    // Углы — по верхнему краю створки до ребра и по краю оборота после (K108, камера 1,61 ширины).
    const close = (v: number, want: number, tol: number) => expect(Math.abs(v - want)).toBeLessThan(tol);
    expect(flapAt(0.3)).toBeLessThan(4);
    close(flapAt(0.5), 28, 2);
    close(flapAt(0.55), 35.5, 2);
    close(flapAt(0.6), 46, 2);
    close(flapAt(0.65), 58.5, 2);
    close(flapAt(0.7), 74, 2);
    close(backAt(0.8), 75, 3);
    close(backAt(0.85), 50, 3);
    expect(String(outFlap.keyframes[10].transform)).toMatch(/^perspective\(3091px\)/);
    // Створка идёт к зрителю: верхняя половина поворачивается отрицательным углом, нижняя приходит с положительного.
    expect(turnOf(near(outFlap.keyframes, 0.62), "X")).toBeLessThan(0);
    expect(turnOf(near(inFlap.keyframes, 0.8), "X")).toBeGreaterThan(0);
    // Затемнение — градиентом по створке и по времени: к 45 % у сгиба уже темно (K108: 63 из 255), хотя створка едва сдвинулась.
    const alphas = (k: Keyframe) => [...String(k.background).matchAll(/rgba\(0, 0, 0, ([\d.]+)\)/g)].map((m) => Number(m[1]));
    const early = alphas(near(outFlap.shade!, 0.45));
    expect(String(near(outFlap.shade!, 0.45).background)).toMatch(/^linear-gradient\(to top/);
    // У самого сгиба поднятая створка темнее (размытая тёмная полоса, K108 на 50 %), пока она лежит — нет.
    expect(early[0]).toBeGreaterThan(0.75);
    expect(early[0]).toBeLessThan(0.87);
    expect(early[0]).toBeGreaterThan(early[1] + 0.05);
    const flat = alphas(near(outFlap.shade!, 0.25));
    expect(Math.abs((flat[0] - flat[1]) / 7 - (flat[1] - flat[2]) / 43)).toBeLessThan(0.002);
    expect(early.at(-1)!).toBeLessThan(0.1);
    // На 70 % вся створка тёмная: дальний край ≈ 0,74, у сгиба ≈ 0,9 — как чёрная полоса тени под ней, без ступеньки.
    const late = alphas(near(outFlap.shade!, 0.7));
    expect(late.at(-1)!).toBeCloseTo(0.74, 1);
    expect(late[0]).toBeCloseTo(0.9, 1);
    // Оборот: у сгиба светлый, к дальнему краю темнее, к концу без тени.
    const back = near(inFlap.shade!, 0.825);
    expect(String(back.background)).toMatch(/^linear-gradient\(to bottom/);
    expect(alphas(back)[0]).toBeLessThan(0.2);
    expect(alphas(back).at(-1)!).toBeGreaterThan(0.3);
    // K108 на 83,5 %: у сгиба ≈ 0,09, посередине ≈ 0,19, у края ≈ 0,45.
    const mid = alphas(near(inFlap.shade!, 0.835));
    expect(mid[1]).toBeLessThan(0.24);
    expect(mid.at(-1)!).toBeGreaterThan(0.4);
    expect(alphas(inFlap.shade!.at(-1)!).every((a) => a === 0)).toBe(true);
    // Тень под створкой на нижней половине старого (K108 на 70 %): чёрная полоса у сгиба ≈ 14 % половины,
    // дальше серая ≈ 0,8 и растворяется к ≈ 40 %.
    const stops = (k: Keyframe) => [...String(k.background).matchAll(/rgba\(0, 0, 0, ([\d.]+)\) ([\d.]+)%/g)].map((m) => [Number(m[1]), Number(m[2])]);
    const shadowAt = (u: number, at: number) => {
      const st = stops(near(outBottom.shade!, u));
      const i = st.findIndex(([, x]) => x >= at);
      if (i <= 0) return i === 0 ? st[0][0] : st.at(-1)![0];
      const [a0, x0] = st[i - 1], [a1, x1] = st[i];
      return x1 === x0 ? a1 : a0 + ((a1 - a0) * (at - x0)) / (x1 - x0);
    };
    expect(shadowAt(0.7, 5)).toBeGreaterThan(0.85);
    expect(shadowAt(0.7, 25)).toBeGreaterThan(0.6);
    expect(shadowAt(0.7, 25)).toBeLessThan(0.85);
    expect(shadowAt(0.7, 50)).toBe(0);
    // Без ступенек: чёрная полоса переходит в серую плавно, ни в одном кадре две точки тени не стоят в одном месте.
    for (const k of outBottom.shade!) {
      // За нижним краем экрана (100 %) тень обрезана — там совпадение точек не видно.
      const st = stops(k).slice(1);
      for (let i = 1; i < st.length; i++) if (st[i][1] === st[i - 1][1] && st[i][1] < 100) expect(Math.abs(st[i][0] - st[i - 1][0])).toBeLessThan(0.02);
    }
    // После ребра под краем оборота нет чёрной полосы: тень от ≈ 0,81 сразу растворяется (K108 на 85 %).
    expect(Math.max(...stops(near(outBottom.shade!, 0.85)).map(([a]) => a))).toBeLessThan(0.85);
    // Сразу после начала подъёма тень у сгиба уже тёмная и узкая (K108 на 40 %: 0,6 у сгиба, к 3 % половины — нет).
    expect(shadowAt(0.4, 0.3)).toBeGreaterThan(0.5);
    expect(shadowAt(0.4, 3)).toBe(0);
    // На 57 % (≈ 39°): чёрная у сгиба, на 8 % половины ещё ≈ 0,74, к 16 % растворилась.
    expect(shadowAt(0.5667, 8)).toBeGreaterThan(0.68);
    expect(shadowAt(0.5667, 17)).toBe(0);
    // После ребра тень идёт за дальним краем оборота: у сгиба её нет, ниже края — есть.
    expect(shadowAt(0.8, 42)).toBeGreaterThan(0.5);
    expect(shadowAt(0.2, 10)).toBe(0);
    // «Справа налево» — правая половина складывается влево вокруг вертикали.
    const l = tr({ type: "flop", direction: "left" }).pieces!;
    expect(l[2]).toMatchObject({ of: "outgoing", box: { x: 960, y: 0, width: 960, height: 1080 }, origin: "0% 50%" });
    expect(Math.abs(turnOf(near(l[2].keyframes, 0.7), "Y"))).toBeGreaterThan(60);
    expect(String(near(l[2].shade!, 0.62).background)).toMatch(/^linear-gradient\(to right/);
  });

  it("«Отражение» «Слева»: взгляд изнутри коробки — новая стена приходит слева, угол уходит вправо, внизу отражение", () => {
    const f = tr({ type: "reflection", direction: "left" });
    const walls = f.pieces!.filter((p) => !/scaleY\(-1\)/.test(String(p.keyframes[0].transform)));
    const mirrors = f.pieces!.filter((p) => /scaleY\(-1\)/.test(String(p.keyframes[0].transform)));
    expect(walls.map((p) => p.of)).toEqual(["outgoing", "incoming"]);
    expect(mirrors.map((p) => p.of)).toEqual(["outgoing", "incoming"]);
    const [out, inc] = walls;
    expect(turnOf(out.keyframes[0], "Y")).toBe(0);
    expect(turnOf(out.keyframes.at(-1)!, "Y")).toBe(-90);
    expect(turnOf(inc.keyframes[0], "Y")).toBe(90);
    expect(turnOf(inc.keyframes.at(-1)!, "Y")).toBe(0);
    // Стена сбоку темнее стены впереди.
    const mid = Math.floor(out.keyframes.length / 2);
    expect(light(inc.keyframes[Math.floor(mid / 2)])).toBeLessThan(light(out.keyframes[Math.floor(mid / 2)]));
    // Отражение — тёмное.
    for (const m of mirrors) expect(light(m.keyframes[mid])).toBeLessThan(0.5);
    expect(f.backdrop).toBe("#000000");
    expect(turnOf(walls[1].keyframes[0], "Y")).toBe(90);
    const r = tr({ type: "reflection", direction: "right" }).pieces!;
    expect(turnOf(r[1].keyframes[0], "Y")).toBe(-90);
  });

  it("«Со свистом» «Слева»: новый слайд прилетает издалека слева, кувыркаясь, с тенью на полу; старый стоит", () => {
    const f = tr({ type: "swoosh", direction: "left" });
    expect(f.outgoing).toEqual([]);
    expect(f.incomingOnTop).toBe(true);
    const first = String(f.incoming[0].transform), last = String(f.incoming.at(-1)!.transform);
    const z = (s: string) => Number(/translate3d\((-?[\d.]+)px, (-?[\d.]+)px, (-?[\d.]+)px\)/.exec(s)![3]);
    const x = (s: string) => Number(/translate3d\((-?[\d.]+)px/.exec(s)![1]);
    expect(z(first)).toBeLessThan(-3000);
    // Как у Keynote, слайд долго остаётся вдали: на середине пути он ещё меньше трети экрана и влетает в конце.
    const mid = String(f.incoming[Math.floor(f.incoming.length / 2)].transform);
    expect(z(mid)).toBeLessThan(-2 * 1920);
    expect(x(first)).toBeLessThan(0);
    expect(z(last)).toBe(0);
    expect(turnOf(f.incoming.at(-1)!, "Y")).toBe(0);
    expect(turnOf(f.incoming.at(-1)!, "Z")).toBe(0);
    // Пока слайд повёрнут оборотом к зрителю, он серый.
    const back = f.incoming.find((k) => Math.cos((turnOf(k, "Y") * Math.PI) / 180) < -0.5)!;
    expect(light(back)).toBeLessThan(0.7);
    // Тень на полу появляется и исчезает.
    expect(f.overlay!.keyframes[0].opacity).toBe(0);
    expect(f.overlay!.keyframes.at(-1)!.opacity).toBe(0);
    expect(Math.max(...f.overlay!.keyframes.map((k) => Number(k.opacity)))).toBeGreaterThan(0.4);
    expect(x(String(tr({ type: "swoosh", direction: "right" }).incoming[0].transform))).toBeGreaterThan(0);
    expect(x(String(tr({ type: "swoosh", direction: "center" }).incoming[0].transform))).toBe(0);
  });
});
