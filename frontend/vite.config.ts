/// <reference types="vitest/config" />
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";
import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import { fileURLToPath, URL } from "node:url";

export default defineConfig({
  plugins: [tanstackRouter({ target: "react", autoCodeSplitting: true }), react(), tailwindcss()],
  resolve: {
    alias: { "@": fileURLToPath(new URL("./src", import.meta.url)) },
  },
  server: {
    port: 5173,
    // Saat `make dev-local`, API Rust jalan di :8080 tanpa Caddy.
    // API_PROXY_TARGET: pakai port lain saat stack dev lain masih memegang 8080.
    proxy: {
      "/api": process.env.API_PROXY_TARGET ?? "http://localhost:8080",
      "/health": process.env.API_PROXY_TARGET ?? "http://localhost:8080",
    },
  },
  build: {
    sourcemap: false,
  },
  test: {
    environment: "jsdom",
    globals: true,
    setupFiles: ["./src/test/setup.ts"],
    include: ["src/**/*.test.{ts,tsx}"],
    css: false,
  },
});
