// Тесты, которым нужна настоящая вёрстка браузера (положение строк текста).
// WebKit — движок окна приложения на macOS, Chromium — для сравнения.
// Пиксельные замеры Keynote и сверка поля в WebKit идут только на macOS (macOS): на Linux они
// пропускаются, поэтому зелёный прогон там — не полный; полный прогон перед выпуском — на Mac.
import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
import { playwright } from "@vitest/browser-playwright";

export default defineConfig({
  plugins: [react()],
  // На какой системе идут тесты: браузер WebKit на Linux в строке о себе называет Macintosh, по ней не определить.
  define: { __HOST_IS_MACOS__: JSON.stringify(process.platform === "darwin") },
  server: { fs: { allow: [".."] } },
  test: {
    include: ["src/**/*.browser.test.{ts,tsx}"],
    setupFiles: ["./src/browserTestStorage.ts"],
    browser: {
      enabled: true,
      headless: true,
      provider: playwright(),
      instances: [
        { browser: "webkit" },
        // Chromium на Linux без этого флага подгоняет буквы к целым пикселям, и они расходятся с ядром на доли пикселя.
        { browser: "chromium", provider: playwright({ launchOptions: { args: ["--font-render-hinting=none"] } }) },
      ],
    },
  },
});
