import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: { port: 5173, strictPort: true },
  build: {
    target: "es2021",
    outDir: "dist",
    rollupOptions: {
      input: {
        main: "index.html",
        chat: "chat.html",
      },
    },
  },
});
