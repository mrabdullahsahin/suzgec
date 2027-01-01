import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 5173, strictPort: true, watch: { ignored: ["**/src-tauri/**", "**/target/**"] } },
  build: { // macOS 14 ile gelen WebKit: popover ve <dialog> için alt sınır.
    target: "safari17", sourcemap: false },
  test: { include: ["src/**/*.test.ts"], environment: "jsdom" },
});
