import { describe, expect, it } from "vitest";

import { DEFAULT_LAYOUT, nextNotesScale, parseLayout, WINDOW_LAYOUT } from "./presenterLayout";

describe("вид окна докладчика (настройка приложения)", () => {
  it("по умолчанию как полноэкранный докладчик Keynote 14.5: оба слайда, часы и готовность, без заметок и таймера", () => {
    expect(parseLayout(null)).toEqual(DEFAULT_LAYOUT);
    expect(DEFAULT_LAYOUT).toMatchObject({ current: true, next: true, notes: false, clock: true, timer: false, ready: true, timerMode: "elapsed", motion: true, navigator: false });
    // Длительность «Осталось» у Keynote по умолчанию 00:00 (замер 05.12).
    expect(DEFAULT_LAYOUT.timerMinutes).toBe(0);
    expect(parseLayout(JSON.stringify({ timerMinutes: 0 })).timerMinutes).toBe(0);
  });

  it("сохранённое читается, мусор и чужие значения заменяются умолчаниями", () => {
    const l = parseLayout(JSON.stringify({ next: false, timerMode: "remaining", timerMinutes: 25, notesScale: 9, extra: 1 }));
    expect(l.next).toBe(false);
    expect(l.timerMode).toBe("remaining");
    expect(l.timerMinutes).toBe(25);
    expect(l.notesScale).toBe(3);
    expect(parseLayout("{не json").current).toBe(true);
    expect(parseLayout(JSON.stringify({ timerMode: "чепуха", timerMinutes: -5 })).timerMode).toBe("elapsed");
  });
});

describe("экран докладчика «В окне» (замеры Keynote 14.5)", () => {
  it("свой набор: навигатор открыт, часов и готовности нет, заметки видны", () => {
    expect(parseLayout(null, true)).toEqual(WINDOW_LAYOUT);
    expect(WINDOW_LAYOUT).toMatchObject({ navigator: true, clock: false, ready: false, notes: true, timer: true, notesInverted: false });
    // Сохранённые часы или инверсия в окне не включаются.
    expect(parseLayout(JSON.stringify({ clock: true, ready: true, notesInverted: true, notes: false }), true)).toMatchObject({ clock: false, ready: false, notesInverted: false, notes: true });
  });

  it("ширина навигатора запоминается между показами, как у Keynote, в пределах 178–302", () => {
    expect(parseLayout(null, true).navWidth).toBe(178);
    expect(parseLayout(JSON.stringify({ navWidth: 250, navigator: false }), true)).toMatchObject({ navWidth: 250, navigator: false });
    expect(parseLayout(JSON.stringify({ navWidth: 900 }), true).navWidth).toBe(302);
    expect(parseLayout(JSON.stringify({ navWidth: "широко" }), true).navWidth).toBe(178);
  });

  it("шрифт заметок шагает как у Keynote: 0,8 → 1 → 1,5 → 2 → 2,5 → 3", () => {
    const up: number[] = [];
    let s = 1;
    for (let i = 0; i < 5; i++) up.push((s = nextNotesScale(s, 1, true)));
    expect(up).toEqual([1.5, 2, 2.5, 3, 3]);
    const down: number[] = [];
    for (let i = 0; i < 6; i++) down.push((s = nextNotesScale(s, -1, true)));
    expect(down).toEqual([2.5, 2, 1.5, 1, 0.8, 0.8]);
    // Полноэкранный экран — прежний мелкий шаг.
    expect(nextNotesScale(1, 1)).toBe(1.1);
  });
});
