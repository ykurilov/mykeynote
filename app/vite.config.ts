/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import { configDefaults } from "vitest/config";
import react from "@vitejs/plugin-react";

// Порт и настройки — по рекомендации Tauri: окно грузит devUrl из tauri.conf.json.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  // ../assets — встроенный шрифт Inter (тот же, что у ядра).
  server: { port: 1420, strictPort: true, open: false, watch: { ignored: ["**/src-tauri/**"] }, fs: { allow: [".."] } },
  envPrefix: ["VITE_", "TAURI_ENV_"],
  build: { target: "safari16", sourcemap: true },
  // Тесты в настоящем браузере — отдельно: pnpm test:browser (vitest.browser.config.ts).
  test: { exclude: [...configDefaults.exclude, "**/*.browser.test.*"] },
});
