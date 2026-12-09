/// <reference types="vitest/config" />
import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

// Tauri loads the dev server from a fixed port and the built UI from dist/.
const host = process.env.TAURI_DEV_HOST;

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  envPrefix: ["VITE_", "TAURI_ENV_"],
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host ? { protocol: "ws", host, port: 1421 } : undefined,
    watch: { ignored: ["**/src-tauri/**", "**/target/**"] },
  },
  build: {
    // WebView2 is an evergreen Chromium, so modern output is safe.
    target: "chrome120",
    sourcemap: false,
  },
  test: {
    include: ["src/**/*.test.ts", "scripts/**/*.test.mjs"],
    // The theme's tokens and the app's hint color are read as text by the theme tests (S53, S54);
    // other CSS stays out.
    css: { include: [/\/src\/(theme|app)\.css\?raw$/] },
  },
});
