import { describe, expect, it } from "vitest";

import { MISMATCH, canSubmit, confirmError, emptyForm, isWrongPassword, request } from "./logic";

describe("листы пароля", () => {
  it("задать — после ввода пароля; сменить и удалить — сразу, как в Keynote", () => {
    const f = emptyForm();
    expect(canSubmit("set", f)).toBe(false);
    expect(canSubmit("set", { ...f, password: "1" })).toBe(true);
    expect(canSubmit("change", f)).toBe(true);
    expect(canSubmit("remove", f)).toBe(true);
  });

  it("подтверждение должно совпасть", () => {
    expect(confirmError({ ...emptyForm(), password: "abc", confirm: "ab" })).toBe(MISMATCH);
    expect(confirmError({ ...emptyForm(), password: "abc", confirm: "abc" })).toBeNull();
  });

  it("запрос к ядру: задать, сменить, удалить", () => {
    const f = { old: "old", password: "new", confirm: "new", hint: "  кот ", remember: true };
    expect(request("set", f)).toEqual({ current: null, password: "new", hint: "кот", remember: true });
    expect(request("change", f)).toEqual({ current: "old", password: "new", hint: "кот", remember: true });
    expect(request("change", f, true)).toEqual({ current: "old", password: null, hint: null, remember: false });
    expect(request("remove", f)).toEqual({ current: "old", password: null, hint: null, remember: false });
    expect(request("set", { ...f, hint: " " }).hint).toBeNull();
  });

  it("распознаёт ответ «неверный пароль»", () => {
    expect(isWrongPassword({ code: "wrongPassword", message: "x" })).toBe(true);
    expect(isWrongPassword({ code: "format", message: "x" })).toBe(false);
    expect(isWrongPassword("oops")).toBe(false);
  });
});
