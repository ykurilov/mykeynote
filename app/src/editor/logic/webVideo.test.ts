import { describe, expect, it } from "vitest";

import cases from "./fixtures/webVideoCases.json";
import { buildSafeEmbedUrl, isAllowedEmbedUrl, parseWebVideoUrl } from "./webVideo";

describe("webVideo URL parser & security allowlist", () => {
  it("разбирает все допустимые ссылки YouTube в youtube-nocookie.com/embed", () => {
    const urls = [
      "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
      "https://youtube.com/watch?v=dQw4w9WgXcQ&list=PL99",
      "https://m.youtube.com/watch?v=dQw4w9WgXcQ",
      "https://youtu.be/dQw4w9WgXcQ",
      "https://www.youtube.com/embed/dQw4w9WgXcQ",
      "https://www.youtube.com/shorts/dQw4w9WgXcQ",
      "https://www.youtube.com/live/dQw4w9WgXcQ",
      "https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ",
    ];
    for (const u of urls) {
      const p = parseWebVideoUrl(u);
      expect(p, u).not.toBeNull();
      expect(p!.provider).toBe("youTube");
      expect(p!.videoId).toBe("dQw4w9WgXcQ");
      expect(p!.embedUrl).toBe("https://www.youtube-nocookie.com/embed/dQw4w9WgXcQ?rel=0&modestbranding=1&playsinline=1");
      expect(isAllowedEmbedUrl(p!.embedUrl)).toBe(true);
    }
  });

  it("поддерживает время старта YouTube и скрытый хэш Vimeo", () => {
    const yt = parseWebVideoUrl("https://youtu.be/dQw4w9WgXcQ?t=1m30s");
    expect(yt?.startSec).toBe(90);
    expect(yt?.embedUrl).toContain("&start=90");

    const vm = parseWebVideoUrl("https://vimeo.com/76979871/abcdef1234");
    expect(vm?.provider).toBe("vimeo");
    expect(vm?.videoId).toBe("76979871");
    expect(vm?.hash).toBe("abcdef1234");
    expect(vm?.embedUrl).toBe("https://player.vimeo.com/video/76979871?dnt=1&h=abcdef1234");
    expect(isAllowedEmbedUrl(vm!.embedUrl)).toBe(true);
  });

  it("отклоняет чужие хосты, порты, userinfo и опасные схемы", () => {
    const bad = [
      "",
      "javascript:alert(1)",
      "data:text/html,<script>1</script>",
      "file:///etc/passwd",
      "mkmedia://localhost/doc/m1",
      "https://evil.com/watch?v=dQw4w9WgXcQ",
      "https://youtube.com.evil.com/watch?v=dQw4w9WgXcQ",
      "https://youtube.com@evil.com/watch?v=dQw4w9WgXcQ",
      "https://www.youtube.com:8443/watch?v=dQw4w9WgXcQ",
      "https://www.youtube.com/watch?v=short",
      "https://vimeo.com/abc",
      "https://vimeo.com/76979871/not-hex!",
      "https://player.vimeo.com/76979871",
    ];
    for (const u of bad) {
      expect(parseWebVideoUrl(u), u).toBeNull();
    }
  });

  it("buildSafeEmbedUrl отвергает поддельные поля объекта", () => {
    expect(buildSafeEmbedUrl({ provider: "youTube", videoId: "../../evil" }, true)).toBeNull();
    expect(buildSafeEmbedUrl({ provider: "vimeo", videoId: "76979871", hash: "bad&x=1" }, true)).toBeNull();
    expect(isAllowedEmbedUrl("https://evil.com/embed/dQw4w9WgXcQ?rel=0")).toBe(false);
  });

  it("совпадает с Rust на общем наборе fixtures/webVideoCases.json", () => {
    for (const c of cases.valid) {
      const p = parseWebVideoUrl(c.input);
      expect(p, c.input).not.toBeNull();
      expect(p!.provider, c.input).toBe(c.provider);
      expect(p!.videoId, c.input).toBe(c.videoId);
      expect(p!.hash, c.input).toBe((c as { hash?: string }).hash);
      expect(p!.startSec, c.input).toBe((c as { startSec?: number }).startSec);
      expect(p!.canonicalUrl, c.input).toBe(c.canonicalUrl);
      expect(p!.embedUrl, c.input).toBe(c.embedUrl);
      expect(isAllowedEmbedUrl(p!.embedUrl), c.input).toBe(true);
    }
    for (const raw of cases.invalid) {
      expect(parseWebVideoUrl(raw), raw).toBeNull();
    }
  });
});
