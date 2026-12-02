import { defineConfig, devices } from "@playwright/test";

// E2E di viewport HP (docs/TRD.md 16.5). Jalan lokal: `pnpm e2e` (butuh browser Playwright).
export default defineConfig({
  testDir: "./e2e",
  fullyParallel: true,
  reporter: process.env.CI ? "github" : "list",
  use: {
    baseURL: process.env.E2E_BASE_URL ?? "http://localhost:5173",
    trace: "retain-on-failure",
    // Stack Docker lokal/CI (Caddy, sertifikat internal untuk APP_DOMAIN=localhost).
    ignoreHTTPSErrors: process.env.E2E_IGNORE_HTTPS_ERRORS === "1",
  },
  projects: [{ name: "mobile-chrome", use: { ...devices["Pixel 7"] } }],
  webServer: process.env.E2E_BASE_URL
    ? undefined
    : { command: "pnpm dev", url: "http://localhost:5173/login", reuseExistingServer: true },
});
