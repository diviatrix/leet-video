import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// Порты фиксированы: tauri.conf.json ссылается на devUrl.
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: { target: "es2021", outDir: "dist" },
});
