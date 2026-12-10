import { describe, expect, it } from "vitest";

import type { SlideComment } from "../../bindings/SlideComment";
import type { SlideObject } from "../../bindings/SlideObject";
import { commentAnchor, commentDate, commentsInOrder, commentTint, menuComment, neighbourComment, newComment, withCommentText, withoutComment } from "./comments";

const rect = { id: "o_1", frame: { x: 300, y: 200, width: 100, height: 50, rotation: 0 }, content: { type: "shape" } } as unknown as SlideObject;

describe("комментарии к слайду", () => {
  it("новый комментарий у выбранного объекта встаёт к его левому верхнему углу", () => {
    const c = newComment({ author: "Анна", object: rect, now: new Date("2026-11-28T10:00:00Z") });
    expect(c.id).toMatch(/^c_/);
    expect(c).toMatchObject({ author: "Анна", text: "", object: "o_1", x: 300, y: 200, created: "2026-11-28T10:00:00.000Z" });
  });

  it("без объекта — в левом верхнем углу слайда", () => {
    const c = newComment({ author: "", now: new Date(0) });
    expect(c.object).toBeUndefined();
    expect([c.x, c.y]).toEqual([0, 0]);
  });

  it("стикер едет за объектом; объект удалили — остаётся на месте", () => {
    const c = { ...newComment({ author: "", object: rect, now: new Date(0) }) };
    const moved = { ...rect, frame: { ...rect.frame, x: 500, y: 10 } };
    expect(commentAnchor(c, [moved])).toEqual({ x: 500, y: 10, height: 50 });
    expect(commentAnchor(c, [])).toEqual({ x: 300, y: 200, height: 0 });
  });

  it("стикер у объекта внутри повёрнутой группы встаёт в координаты слайда", () => {
    const child = { id: "o_ch", frame: { x: 250, y: 140, width: 100, height: 60, rotation: 0 }, content: { type: "shape" } } as unknown as SlideObject;
    const group = {
      id: "o_gr",
      frame: { x: 200, y: 100, width: 400, height: 200, rotation: 90 },
      content: { type: "group", objects: [child] },
    } as unknown as SlideObject;
    const c: SlideComment = { id: "c_g", author: "Анна", created: "", text: "В группе", object: "o_ch", x: 0, y: 0 };
    const anchor = commentAnchor(c, [group]);
    expect(anchor.x).toBeCloseTo(380, 3);
    expect(anchor.y).toBeCloseTo(70, 3);
    expect(anchor.height).toBe(60);
  });

  it("правка и удаление меняют только свой комментарий", () => {
    const a: SlideComment = { id: "c_a", author: "", created: "", text: "раз", x: 0, y: 0 };
    const b: SlideComment = { ...a, id: "c_b", text: "два" };
    expect(withCommentText([a, b], "c_b", "три").map((c) => c.text)).toEqual(["раз", "три"]);
    expect(withoutComment([a, b], "c_a").map((c) => c.id)).toEqual(["c_b"]);
  });

  it("дата по-русски, как в стикере Keynote: «04 декабря 2026 г. в 05:26»", () => {
    const d = new Date(2026, 11, 4, 5, 26);
    expect(commentDate(d.toISOString())).toBe("04 декабря 2026 г. в 05:26");
    expect(commentDate("не дата")).toBe("");
  });
});

describe("время в заметке", () => {
  it("как у Keynote 14 (пара pD, 04.12): минуты и часы назад, день недели, дата года, дата с годом", async () => {
    const { commentTime } = await import("./comments");
    const now = new Date(2026, 11, 4, 5, 26, 51).getTime();
    const ago = (s: number) => new Date(now - s * 1000).toISOString();
    expect(commentTime("", now)).toBe("Только что");
    expect(commentTime(ago(30), now)).toBe("Только что");
    expect(commentTime(ago(70), now)).toBe("1 мин назад");
    expect(commentTime(ago(300), now)).toBe("5 минут назад");
    expect(commentTime(ago(180), now)).toBe("3 минуты назад");
    expect(commentTime(ago(3600), now)).toBe("1 час назад");
    expect(commentTime(ago(7200), now)).toBe("2 часа назад");
    expect(commentTime(ago(72000), now)).toBe("20 часов назад");
    expect(commentTime(ago(108000), now)).toBe("Ср 23:26");
    expect(commentTime(ago(518400), now)).toBe("Сб 05:26");
    expect(commentTime(ago(691200), now)).toBe("26 нояб., 05:26");
    expect(commentTime(ago(34560000), now)).toBe("30/10/2025");
    // Время из будущего Keynote заменяет временем открытия и пишет полной датой.
    expect(commentTime(ago(-7200), now)).toBe("04 декабря 2026 г. в 05:26");
    expect(commentTime("не дата", now)).toBe("");
  });

  it("«Следующий/Предыдущий комментарий» из меню: по кругу, от открытого или запомненного, иначе от текущего слайда", () => {
    const c = (id: string) => ({ id, author: "", created: "", text: "", x: 0, y: 0 });
    const slides = [{ id: "s1", comments: [c("a")] }, { id: "s2" }, { id: "s3", comments: [c("b"), c("c")] }];
    expect(menuComment(slides, "s1", "b", 1)).toEqual({ slide: "s3", id: "c" });
    expect(menuComment(slides, "s1", "c", 1)).toEqual({ slide: "s1", id: "a" });
    expect(menuComment(slides, "s3", "a", -1)).toEqual({ slide: "s3", id: "c" });
    expect(menuComment(slides, "s2", null, 1)).toEqual({ slide: "s3", id: "b" });
    expect(menuComment(slides, "s2", null, -1)).toEqual({ slide: "s1", id: "a" });
    expect(menuComment(slides, "s3", null, -1)).toEqual({ slide: "s3", id: "c" });
    expect(menuComment([{ id: "s1", comments: [c("a")] }, { id: "s2" }], "s2", null, 1)).toEqual({ slide: "s1", id: "a" });
    expect(menuComment(slides, "s1", "gone", 1)).toEqual({ slide: "s1", id: "a" });
    expect(menuComment([{ id: "s1" }], "s1", null, 1)).toBeNull();
  });

  it("на слайде обход сверху вниз по месту стикера, при равной высоте слева направо, как у Keynote", () => {
    const c = (id: string, at: [number, number], object?: string) => ({ id, author: "", created: "", text: "", x: at[0], y: at[1], ...(object && { object }) });
    const o = (id: string, x: number, y: number) => ({ ...rect, id, frame: { ...rect.frame, x, y } });
    const group = { ...rect, id: "g", frame: { ...rect.frame, x: 0, y: 0 }, content: { type: "group", objects: [o("in", 700, 300)] } } as unknown as SlideObject;
    const slide = {
      id: "s1",
      objects: [o("title", 100, 50), group, o("circle", 400, 600)],
      comments: [c("free", [200, 400]), c("onCircle", [0, 0], "circle"), c("onTitle", [0, 0], "title"), c("inGroup", [0, 0], "in"), c("gone", [900, 400], "x"), c("left", [50, 400])],
    };
    expect(commentsInOrder(slide).map((k) => k.id)).toEqual(["onTitle", "inGroup", "left", "free", "gone", "onCircle"]);
    expect(neighbourComment([slide], "onCircle", -1)).toEqual({ slide: "s1", id: "gone" });
    expect(menuComment([slide], "s1", null, 1)).toEqual({ slide: "s1", id: "onTitle" });
  });

  it("цвета стикера — числа Keynote в Display P3, а не sRGB", () => {
    expect(commentTint("blue")["--comment-accent"]).toBe("color(display-p3 0.2314 0.5216 0.8549)");
  });
});
