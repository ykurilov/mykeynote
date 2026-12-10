import { describe, expect, it } from "vitest";

import { KEYNOTE_GUIDES, snapMove, snapResizeEdges, snapResizeProportional } from "./snapping";

const slide = { width: 1000, height: 500 };
const r = (x: number, y: number, width: number, height: number) => ({
  x,
  y,
  width,
  height,
});

describe("направляющие при перемещении", () => {
  it("центр объекта прилипает к центру слайда и рисуется линия", () => {
    const s = snapMove(r(447, 100, 100, 50), [], slide, 6);
    expect(s.dx).toBe(3);
    expect(s.guides).toContainEqual(
      expect.objectContaining({ orientation: "vertical", position: 500 }),
    );
  });

  // В Keynote по умолчанию направляющие только по центру объекта, по краям выключены (настройки «Линейки», замер k81).
  it("край не прилипает к краю соседа и линии по нему нет", () => {
    const s = snapMove(r(204, 300, 50, 50), [r(100, 100, 100, 50)], slide, 6);
    expect(s).toEqual({ dx: 0, dy: 0, guides: [] });
  });

  it("верх не прилипает к верху соседа", () => {
    const s = snapMove(r(600, 98, 50, 50), [r(100, 100, 100, 70)], slide, 6);
    expect(s.dy).toBe(0);
  });

  it("край не прилипает к краю слайда", () => {
    const s = snapMove(r(3, 300, 50, 50), [], slide, 6);
    expect(s).toEqual({ dx: 0, dy: 0, guides: [] });
  });

  it("далеко от линий — ничего не меняется", () => {
    const s = snapMove(r(300, 300, 50, 50), [], slide, 6);
    expect(s).toEqual({ dx: 0, dy: 0, guides: [] });
  });

  it("центр прилипает к центру соседа", () => {
    const s = snapMove(r(600, 112, 50, 50), [r(100, 100, 100, 70)], slide, 6);
    expect(s.dy).toBe(-2);
    expect(s.guides).toEqual([{ orientation: "horizontal", position: 135, from: 100, to: 650 }]);
  });

  it("выбирает ближайшую линию", () => {
    // центр 495 → центр соседа 498 (3), центр слайда 500 (5)
    const s = snapMove(r(470, 10, 50, 50), [r(493, 400, 10, 10)], slide, 6);
    expect(s.dx).toBe(3);
  });

  it("направляющая тянется через оба объекта", () => {
    const s = snapMove(r(100, 300, 50, 50), [r(110, 100, 30, 30)], slide, 6);
    const g = s.guides.find(
      (x) => x.orientation === "vertical" && x.position === 125,
    )!;
    expect(g.from).toBe(100);
    expect(g.to).toBe(350);
  });

  it("одинаковые объекты в ряд: одна линия по середине, без линий по верху и низу (замер k77)", () => {
    const s = snapMove(r(907, 440, 200, 200), [r(98, 440, 200, 200), r(500, 440, 200, 200)], { width: 1920, height: 1080 }, 6);
    expect(s.guides.filter((g) => !g.spacing)).toEqual([{ orientation: "horizontal", position: 540, from: 0, to: 1920 }]);
  });
});

describe("направляющие при изменении размера", () => {
  it("тянем правый край — он прилипает к центру слайда, левый не трогаем", () => {
    const s = snapResizeEdges(
      r(300, 100, 196, 50),
      { right: true, bottom: false, left: false, top: false },
      [],
      slide,
      6,
    );
    expect(s.rect).toEqual(r(300, 100, 200, 50));
  });

  it("с флажком «по краям объекта» край к краю прилипает: правый край — к левому краю соседа", () => {
    const s = snapResizeEdges(
      r(300, 100, 297, 50),
      { right: true, bottom: false, left: false, top: false },
      [r(600, 300, 100, 50)],
      slide,
      6,
      { ...KEYNOTE_GUIDES, edges: true },
    );
    expect(s.rect).toEqual(r(300, 100, 300, 50));
    expect(s.guides).toContainEqual(expect.objectContaining({ orientation: "vertical", position: 600 }));
  });

  // Замер k82: в Keynote по умолчанию (края выключены) край при растягивании к краю соседа не прилипает — 397 так и остался.
  it("по умолчанию край к краю соседа не прилипает", () => {
    const s = snapResizeEdges(r(300, 100, 297, 50), { right: true, bottom: false, left: false, top: false }, [r(600, 300, 100, 50)], slide, 6);
    expect(s.rect).toEqual(r(300, 100, 297, 50));
    expect(s.guides).toEqual([]);
  });

  it("без флажка «по центру объекта» край к центру слайда не прилипает", () => {
    const s = snapResizeEdges(r(300, 100, 196, 50), { right: true, bottom: false, left: false, top: false }, [], slide, 6, { ...KEYNOTE_GUIDES, centres: false });
    expect(s.rect).toEqual(r(300, 100, 196, 50));
  });
});

// Направляющие согласованных размеров, как в Keynote (замер k82): ширина 297 прилипает к ширине соседа 300,
// и над обоими объектами — жёлтая стрелка во всю ширину; по высоте — слева от объектов.
describe("согласованные размеры при изменении размера", () => {
  const wide = { width: 1920, height: 1080 };
  const other = r(100, 100, 300, 300);
  const right = { right: true, bottom: false, left: false, top: false };

  it("ширина прилипает к ширине соседа, стрелки над обоими", () => {
    const s = snapResizeEdges(r(700, 600, 297, 200), right, [other], wide, 6);
    expect(s.rect).toEqual(r(700, 600, 300, 200));
    expect(s.guides).toEqual([
      { orientation: "horizontal", position: 100, from: 100, to: 400, spacing: true, size: true },
      { orientation: "horizontal", position: 600, from: 700, to: 1000, spacing: true, size: true },
    ]);
  });

  it("левый край: правый стоит на месте, ширина та же, что у соседа", () => {
    const s = snapResizeEdges(r(704, 600, 296, 200), { right: false, bottom: false, left: true, top: false }, [other], wide, 6);
    expect(s.rect).toEqual(r(700, 600, 300, 200));
  });

  it("высота прилипает к высоте соседа, стрелки слева от обоих", () => {
    const s = snapResizeEdges(r(700, 600, 300, 296), { right: false, bottom: true, left: false, top: false }, [other], wide, 6);
    expect(s.rect).toEqual(r(700, 600, 300, 300));
    expect(s.guides).toEqual([
      { orientation: "vertical", position: 100, from: 100, to: 400, spacing: true, size: true },
      { orientation: "vertical", position: 700, from: 600, to: 900, spacing: true, size: true },
    ]);
  });

  it("далеко от размера соседа — ни прилипания, ни стрелок", () => {
    const s = snapResizeEdges(r(700, 600, 280, 200), right, [other], wide, 6);
    expect(s.rect).toEqual(r(700, 600, 280, 200));
    expect(s.guides).toEqual([]);
  });

  it("без флажка «согласованные размеры» — ни прилипания, ни стрелок", () => {
    const s = snapResizeEdges(r(700, 600, 297, 200), right, [other], wide, 6, { ...KEYNOTE_GUIDES, sizes: false });
    expect(s.rect).toEqual(r(700, 600, 297, 200));
    expect(s.guides).toEqual([]);
  });

  // Замер k84: угол с пропорциями тоже прилипает к размеру соседа, стрелки — по обеим осям.
  const corner = { right: true, bottom: true, left: false, top: false };

  it("угол с пропорциями: размер прилипает к соседу, стрелки ширины и высоты у обоих", () => {
    const s = snapResizeProportional(r(700, 600, 297, 297), corner, [other], 6);
    expect(s.rect).toEqual(r(700, 600, 300, 300));
    expect(s.guides).toEqual([
      { orientation: "horizontal", position: 100, from: 100, to: 400, spacing: true, size: true },
      { orientation: "horizontal", position: 600, from: 700, to: 1000, spacing: true, size: true },
      { orientation: "vertical", position: 100, from: 100, to: 400, spacing: true, size: true },
      { orientation: "vertical", position: 700, from: 600, to: 900, spacing: true, size: true },
    ]);
  });

  it("угол с пропорциями: совпала только ширина — стрелки только ширины, противоположный угол на месте", () => {
    const s = snapResizeProportional(r(704, 600, 296, 148), { right: false, bottom: false, left: true, top: true }, [other], 6);
    expect(s.rect).toEqual(r(700, 598, 300, 150));
    expect(s.guides.map((g) => g.orientation)).toEqual(["horizontal", "horizontal"]);
  });

  it("угол с пропорциями без флажка «согласованные размеры» — размер не прилипает", () => {
    const s = snapResizeProportional(r(700, 600, 297, 297), corner, [other], 6, { ...KEYNOTE_GUIDES, sizes: false });
    expect(s.rect).toEqual(r(700, 600, 297, 297));
    expect(s.guides).toEqual([]);
  });

  it("угол с пропорциями без флажка «интервалы» — к равным промежуткам не прилипает", () => {
    const s = snapResizeProportional(r(813, 443, 297, 297), { left: true, right: false, top: true, bottom: false }, [r(358, 462, 200, 200), r(1360, 440, 200, 200)], 6, { ...KEYNOTE_GUIDES, spacing: false });
    expect(s.rect).toEqual(r(813, 443, 297, 297));
    expect(s.guides).toEqual([]);
  });
});

describe("флажки направляющих при перемещении", () => {
  it("с флажком «по краям объекта» край прилипает к краю соседа и рисуется линия", () => {
    const s = snapMove(r(204, 300, 50, 50), [r(100, 100, 100, 50)], slide, 6, { ...KEYNOTE_GUIDES, edges: true });
    expect(s.dx).toBe(-4);
    expect(s.guides).toContainEqual(expect.objectContaining({ orientation: "vertical", position: 200 }));
  });

  it("с флажком «по краям объекта» край прилипает к краю слайда", () => {
    const s = snapMove(r(3, 300, 50, 50), [], slide, 6, { ...KEYNOTE_GUIDES, edges: true });
    expect(s.dx).toBe(-3);
  });

  it("без флажка «по центру объекта» центр не прилипает к центру слайда", () => {
    const s = snapMove(r(447, 100, 100, 50), [], slide, 6, { ...KEYNOTE_GUIDES, centres: false });
    expect(s).toEqual({ dx: 0, dy: 0, guides: [] });
  });

  it("без флажка «согласованные интервалы» — ни прилипания к равным промежуткам, ни стрелок", () => {
    const s = snapMove(r(298, 100, 100, 100), [r(100, 100, 100, 100), r(500, 100, 100, 100)], { width: 1920, height: 1080 }, 6, { ...KEYNOTE_GUIDES, spacing: false });
    expect(s.dx).toBe(0);
    expect(s.guides.filter((g) => g.spacing)).toEqual([]);
  });
});

// Равные промежутки, как в Keynote (замер k76): три квадрата 200 пт в ряд; средний тянут —
// когда промежутки слева и справа почти равны, он прилипает к равным (858 → 859), и между ним
// и соседями рисуются жёлтые стрелки по середине общей по высоте части.
describe("равные промежутки при перемещении", () => {
  const wide = { width: 1920, height: 1080 };
  const left = r(358, 462, 200, 200);
  const right = r(1360, 440, 200, 200);
  const spacing = (s: ReturnType<typeof snapMove>) => s.guides.filter((g) => g.spacing);

  it("средний прилипает к равным промежуткам, и рисуются две стрелки", () => {
    const s = snapMove(r(855, 489, 200, 200), [left, right], wide, 6);
    expect(s.dx).toBe(4);
    expect(spacing(s)).toEqual([
      { orientation: "horizontal", position: 575.5, from: 558, to: 859, spacing: true },
      { orientation: "horizontal", position: 564.5, from: 1059, to: 1360, spacing: true },
    ]);
  });

  it("промежутки далеко не равны — стрелок нет и сдвига к ним нет", () => {
    const s = snapMove(r(910, 489, 200, 200), [left, right], wide, 6);
    expect(s.dx).toBe(0);
    expect(spacing(s)).toEqual([]);
  });

  it("сосед не напротив (не перекрывает по высоте) — не в счёт", () => {
    const s = snapMove(r(855, 489, 200, 200), [left, r(1360, 900, 200, 100)], wide, 6);
    expect(spacing(s)).toEqual([]);
  });

  it("по вертикали так же: стрелки вертикальные, по середине общей по ширине части", () => {
    const s = snapMove(r(500, 403, 100, 100), [r(480, 100, 100, 200), r(520, 600, 100, 100)], wide, 6);
    expect(s.dy).toBe(-3);
    expect(spacing(s)).toEqual([
      { orientation: "vertical", position: 540, from: 300, to: 400, spacing: true },
      { orientation: "vertical", position: 560, from: 500, to: 600, spacing: true },
    ]);
  });

  it("нечётная разница промежутков — сдвиг целый, стрелки по тому же положению, что и кадр", () => {
    const s = snapMove(r(856, 489, 200, 200), [left, r(1361, 440, 200, 200)], wide, 6);
    expect(s.dx).toBe(4);
    expect(spacing(s)).toEqual([
      { orientation: "horizontal", position: 575.5, from: 558, to: 860, spacing: true },
      { orientation: "horizontal", position: 564.5, from: 1060, to: 1361, spacing: true },
    ]);
  });

  it("объект вплотную к соседям (промежутки 0) — стрелок нет, как в Keynote", () => {
    const s = snapMove(r(300, 100, 200, 200), [r(100, 100, 200, 200), r(500, 100, 200, 200)], wide, 6);
    expect(s.dx).toBe(0);
    expect(spacing(s)).toEqual([]);
  });

  it("цепочка: крайний прилипает к промежутку, равному промежутку соседней пары (замер k77), стрелки на обоих", () => {
    const a = r(98, 462, 200, 200);
    const b = r(500, 440, 200, 200);
    const s = snapMove(r(907, 440, 200, 200), [a, b], wide, 6);
    expect(s.dx).toBe(-5);
    expect(spacing(s)).toEqual([
      { orientation: "horizontal", position: 551, from: 298, to: 500, spacing: true },
      { orientation: "horizontal", position: 540, from: 700, to: 902, spacing: true },
    ]);
  });

  it("цепочка в другую сторону: пара справа, объект слева", () => {
    const s = snapMove(r(95, 440, 200, 200), [r(500, 440, 200, 200), r(902, 440, 200, 200)], wide, 6);
    expect(s.dx).toBe(3);
    expect(spacing(s)).toEqual([
      { orientation: "horizontal", position: 540, from: 298, to: 500, spacing: true },
      { orientation: "horizontal", position: 540, from: 700, to: 902, spacing: true },
    ]);
  });

  it("цепочка далеко от промежутка пары — ни сдвига, ни стрелок", () => {
    const s = snapMove(r(950, 440, 200, 200), [r(98, 440, 200, 200), r(500, 440, 200, 200)], wide, 6);
    expect(s.dx).toBe(0);
    expect(spacing(s)).toEqual([]);
  });

  it("обычные направляющие выравнивания — без пометки промежутка", () => {
    const s = snapMove(r(447, 100, 100, 50), [], slide, 6);
    expect(s.guides.every((g) => !g.spacing)).toBe(true);
  });
});

describe("равные промежутки при изменении размера", () => {
  const wide = { width: 1920, height: 1080 };
  const left = r(358, 462, 200, 200);
  const right = r(1360, 440, 200, 200);
  const spacing = (g: { spacing?: true }[]) => g.filter((x) => x.spacing);

  it("угол картинки с сохранением пропорций: 299 → 302, промежутки 250 и 250 (замер k78)", () => {
    const s = snapResizeProportional(r(808, 438, 299, 299), { left: false, right: true, top: false, bottom: true }, [left, right], 6);
    expect(s.rect).toEqual(r(808, 438, 302, 302));
    expect(spacing(s.guides)).toEqual([
      { orientation: "horizontal", position: 562, from: 558, to: 808, spacing: true },
      { orientation: "horizontal", position: 540, from: 1110, to: 1360, spacing: true },
    ]);
  });

  it("угол с пропорциями: тянем левый верхний — правый нижний угол стоит на месте", () => {
    const s = snapResizeProportional(r(813, 443, 297, 297), { left: true, right: false, top: true, bottom: false }, [r(358, 462, 200, 200), r(1360, 440, 200, 200)], 6);
    // промежутки: слева 813-558=255, справа 1360-1110=250 → левый край на 808, ширина 302
    expect(s.rect).toEqual(r(808, 438, 302, 302));
  });

  it("правый край без пропорций прилипает к равным промежуткам", () => {
    const s = snapResizeEdges(r(808, 438, 299, 200), { left: false, right: true, top: false, bottom: false }, [left, right], wide, 6);
    expect(s.rect).toEqual(r(808, 438, 302, 200));
    expect(spacing(s.guides)).toEqual([
      { orientation: "horizontal", position: 550, from: 558, to: 808, spacing: true },
      { orientation: "horizontal", position: 539, from: 1110, to: 1360, spacing: true },
    ]);
  });

  it("цепочка при изменении размера: промежуток до пары равен промежутку внутри пары", () => {
    const s = snapResizeEdges(r(100, 440, 195, 200), { left: false, right: true, top: false, bottom: false }, [r(500, 440, 200, 200), r(902, 440, 200, 200)], wide, 6);
    expect(s.rect).toEqual(r(100, 440, 198, 200));
    expect(spacing(s.guides)).toEqual([
      { orientation: "horizontal", position: 540, from: 298, to: 500, spacing: true },
      { orientation: "horizontal", position: 540, from: 700, to: 902, spacing: true },
    ]);
  });

  it("промежутки далеко не равны — размер не меняется, стрелок нет", () => {
    const s = snapResizeEdges(r(808, 438, 280, 200), { left: false, right: true, top: false, bottom: false }, [left, right], wide, 6);
    expect(s.rect).toEqual(r(808, 438, 280, 200));
    expect(spacing(s.guides)).toEqual([]);
  });
});

// Свои направляющие слайда («Вид › Направляющие»), Keynote 14.5 (k103, k104): объект прилипает к ним теми же точками,
// что и к другим объектам, — по умолчанию серединой, края не прилипают; с флажком «по краям» прилипают и края.
describe("свои направляющие слайда при перемещении", () => {
  const own = [
    { axis: "horizontal" as const, position: 300 },
    { axis: "vertical" as const, position: 700 },
  ];

  it("середина прилипает к своей горизонтальной и вертикальной", () => {
    expect(snapMove(r(600, 273, 50, 50), [], slide, 6, KEYNOTE_GUIDES, own).dy).toBe(2);
    expect(snapMove(r(672, 100, 50, 50), [], slide, 6, KEYNOTE_GUIDES, own).dx).toBe(3);
  });

  it("край по умолчанию не прилипает, с флажком «по краям» — прилипает", () => {
    expect(snapMove(r(600, 302, 50, 50), [], slide, 6, KEYNOTE_GUIDES, own).dy).toBe(0);
    expect(snapMove(r(600, 302, 50, 50), [], slide, 6, { ...KEYNOTE_GUIDES, edges: true }, own).dy).toBe(-2);
  });

  it("дальше порога и с порогом 0 (⌘) — не прилипает", () => {
    expect(snapMove(r(600, 265, 50, 50), [], slide, 6, KEYNOTE_GUIDES, own).dy).toBe(0);
    expect(snapMove(r(600, 273, 50, 50), [], slide, 0, KEYNOTE_GUIDES, own).dy).toBe(0);
  });
});
