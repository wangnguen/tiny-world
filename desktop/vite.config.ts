import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

const page = (file: string) => fileURLToPath(new URL(file, import.meta.url));

// https://v2.tauri.app/start/frontend/vite/
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  resolve: {
    dedupe: ["react", "react-dom"],
  },
  server: {
    port: 1420,
    strictPort: true,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
  envPrefix: ["VITE_", "TAURI_ENV_*"],
  build: {
    target: "chrome105",
    outDir: "dist",
    // Ba trang: cửa sổ cài đặt, cửa sổ chat và cửa sổ Nhập pet (React). Pet vẽ bằng overlay native (native/).
    rollupOptions: {
      input: {
        settings: page("settings.html"),
        chat: page("chat.html"),
        import: page("import.html"),
      },
    },
  },
  worker: {
    // Cửa sổ Nhập pet dựng pack trong Web Worker (src/importer/worker.ts).
    format: "es",
  },
});
