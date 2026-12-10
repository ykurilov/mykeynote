// Часы под управлением для съёмки фильма: время страницы идёт только по `advanceTo`.
// Таймеры, кадры экрана (requestAnimationFrame), performance.now, Date.now и Web Animations
// подчиняются этим часам, поэтому один и тот же документ даёт одни и те же кадры.

type Timer = { at: number; seq: number; fn: () => void; every?: number };

/** Начало отсчёта Date.now: постоянное, чтобы кадры не зависели от настоящей даты. */
const EPOCH_MS = Date.UTC(2026, 0, 1);

export interface VirtualClock {
  /** Текущее время часов, мс. */
  now(): number;
  /** Довести страницу до момента `ms`: сработают таймеры, кадры экрана и анимации до него. */
  advanceTo(ms: number): Promise<void>;
}

export function installVirtualClock(win: Window & typeof globalThis = window): VirtualClock {
  const yieldTask = (() => {
    const realTimeout = win.setTimeout.bind(win);
    // Настоящий тик: за ним доходят все обещания (then) страницы.
    return () => new Promise<void>((resolve) => realTimeout(resolve, 0));
  })();
  let now = 0;
  let seq = 0;
  const timers = new Map<number, Timer>();
  let frames = new Map<number, FrameRequestCallback>();
  /** Когда по часам создана анимация: её время — от этого момента. */
  const born = new WeakMap<Animation, number>();
  const tracked = new Set<Animation>();

  win.performance.now = () => now;
  win.Date.now = () => EPOCH_MS + now;

  const addTimer = (fn: () => void, ms: number | undefined, every?: number) => {
    const id = ++seq;
    timers.set(id, { at: now + Math.max(0, Number(ms) || 0), seq: id, fn, every });
    return id;
  };
  const call = (handler: TimerHandler, args: unknown[]) => () => {
    if (typeof handler === "function") (handler as (...a: unknown[]) => void)(...args);
  };
  win.setTimeout = ((handler: TimerHandler, ms?: number, ...args: unknown[]) => addTimer(call(handler, args), ms)) as typeof win.setTimeout;
  win.setInterval = ((handler: TimerHandler, ms?: number, ...args: unknown[]) => addTimer(call(handler, args), ms, Math.max(1, Number(ms) || 0))) as typeof win.setInterval;
  win.clearTimeout = ((id?: number) => void (id !== undefined && timers.delete(id))) as typeof win.clearTimeout;
  win.clearInterval = win.clearTimeout as typeof win.clearInterval;
  win.requestAnimationFrame = (cb: FrameRequestCallback) => {
    const id = ++seq;
    frames.set(id, cb);
    return id;
  };
  win.cancelAnimationFrame = (id: number) => void frames.delete(id);

  const animate = win.Element.prototype.animate;
  win.Element.prototype.animate = function (this: Element, ...args: Parameters<Element["animate"]>) {
    const a = animate.apply(this, args);
    adopt(a);
    return a;
  };

  function adopt(a: Animation) {
    // Законченная анимация остаётся в getAnimations (заливка вперёд): второй раз её не берём.
    if (born.has(a)) return;
    born.set(a, now);
    tracked.add(a);
    a.pause();
  }

  function endOf(a: Animation): number {
    const t = a.effect?.getComputedTiming();
    const end = Number(t?.endTime ?? 0);
    return Number.isFinite(end) ? end : Infinity;
  }

  /** Поставить все анимации в момент часов; дошедшие до конца — закончить (их обещания сработают). */
  function syncAnimations() {
    for (const a of win.document.getAnimations()) adopt(a);
    for (const a of [...tracked]) {
      if (a.playState === "idle" || a.playState === "finished") {
        tracked.delete(a);
        continue;
      }
      const local = now - (born.get(a) ?? now);
      if (local >= endOf(a)) {
        tracked.delete(a);
        a.finish();
      } else {
        a.currentTime = local;
      }
    }
  }

  function nextTimer(limit: number): [number, Timer] | undefined {
    let best: [number, Timer] | undefined;
    for (const entry of timers) {
      const t = entry[1];
      if (t.at > limit) continue;
      if (!best || t.at < best[1].at || (t.at === best[1].at && t.seq < best[1].seq)) best = entry;
    }
    return best;
  }

  async function advanceTo(target: number) {
    target = Math.max(now, target);
    for (;;) {
      await yieldTask();
      syncAnimations();
      const due = nextTimer(target);
      if (!due) break;
      const [id, t] = due;
      now = Math.max(now, t.at);
      if (t.every) t.at = now + t.every;
      else timers.delete(id);
      t.fn();
    }
    now = target;
    syncAnimations();
    // Один кадр экрана на шаг часов: колбэки, заказанные внутри, — уже к следующему.
    const due = frames;
    frames = new Map();
    for (const cb of due.values()) cb(now);
    await yieldTask();
    syncAnimations();
  }

  return { now: () => now, advanceTo };
}
