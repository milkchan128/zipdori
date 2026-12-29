import { svelte } from "@sveltejs/vite-plugin-svelte";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [svelte()],
  clearScreen: false,
  server: { port: 1420, strictPort: true },
  // Tauri renders with an evergreen WebView2, so no legacy output is needed.
  build: { target: "chrome120", modulePreload: false },
});
