import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vitest/config";

export default defineConfig({
  plugins: [react(), tailwindcss()],
  // Tauri expects exactly this port and shows its own build output.
  server: { port: 1420, strictPort: true },
  clearScreen: false,
  build: { target: ["safari16", "chrome120"] },
  test: { environment: "jsdom", setupFiles: ["./src/test/setup.ts"] },
});
