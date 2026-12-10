import { describe, expect, test } from "vitest";
import { isExternalLink, linkUrl } from "./objectLinkUrl";

describe("адрес внешней ссылки объекта: браузер, почта, телефон", () => {
  test("веб‑страница: без схемы — http://, с http(s) — как есть", () => {
    expect(linkUrl({ type: "webPage", url: "example.com" })).toBe("http://example.com");
    expect(linkUrl({ type: "webPage", url: "  https://a.ru/x?y=1 " })).toBe("https://a.ru/x?y=1");
    expect(linkUrl({ type: "webPage", url: "www.apple.com/ru" })).toBe("http://www.apple.com/ru");
    expect(linkUrl({ type: "webPage", url: "localhost:8080/x" })).toBe("http://localhost:8080/x");
    expect(linkUrl({ type: "webPage", url: "example.com:8080" })).toBe("http://example.com:8080");
  });

  test("пустой адрес и опасные схемы ничего не открывают", () => {
    expect(linkUrl({ type: "webPage", url: "  " })).toBeNull();
    expect(linkUrl({ type: "webPage", url: "javascript:alert(1)" })).toBeNull();
    expect(linkUrl({ type: "webPage", url: "file:///etc/passwd" })).toBeNull();
    expect(linkUrl({ type: "email", to: "", subject: "x" })).toBeNull();
    expect(linkUrl({ type: "phone", number: " " })).toBeNull();
  });

  test("e‑mail: mailto с темой, если она есть", () => {
    expect(linkUrl({ type: "email", to: "a@b.ru", subject: "" })).toBe("mailto:a@b.ru");
    expect(linkUrl({ type: "email", to: " a@b.ru ", subject: "Привет мир" })).toBe("mailto:a@b.ru?subject=%D0%9F%D1%80%D0%B8%D0%B2%D0%B5%D1%82%20%D0%BC%D0%B8%D1%80");
    // Адрес не может подмешать свои поля письма: «?» и «=» кодируются, «@» остаётся.
    expect(linkUrl({ type: "email", to: "a@b.ru?cc=x@y.ru", subject: "" })).toBe("mailto:a@b.ru%3Fcc%3Dx@y.ru");
  });

  test("телефон: tel без пробелов", () => {
    expect(linkUrl({ type: "phone", number: "8-123 456-78-90" })).toBe("tel:8-123456-78-90");
    expect(linkUrl({ type: "phone", number: "+7 (900) 1" })).toBe("tel:+7(900)1");
  });

  test("ссылки на слайды не внешние", () => {
    expect(linkUrl({ type: "nextSlide" })).toBeNull();
    expect(isExternalLink({ type: "endShow" })).toBe(false);
    expect(isExternalLink({ type: "phone", number: "" })).toBe(true);
  });
});
