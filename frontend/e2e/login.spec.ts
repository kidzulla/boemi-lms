import { expect, test } from "@playwright/test";

/**
 * Skenario demo S1 (docs/TRD.md 14) di viewport HP, terhadap instalasi baru:
 * dibuka → diarahkan ke /setup → isi kode setup, nama sekolah, akun super
 * admin → login sebagai super admin. Butuh backend hidup dengan database
 * kosong dan SETUP_TOKEN=E2E_SETUP_TOKEN (default "test-setup-token").
 */
const SETUP_TOKEN = process.env.E2E_SETUP_TOKEN ?? "test-setup-token";

test("instalasi baru: setup lalu login super admin", async ({ page }) => {
  await page.goto("/login");
  await expect(page).toHaveURL(/\/setup$/);
  await expect(page.getByRole("heading", { name: "Kode setup" })).toBeVisible();

  await page.getByLabel("Kode setup").fill(SETUP_TOKEN);
  await page.getByRole("button", { name: "Lanjut" }).click();
  await page.getByLabel("Nama sekolah").fill("SMP Nusantara 1");
  await page.getByRole("button", { name: "Lanjut" }).click();
  await page.getByLabel("Nama lengkap").fill("Operator Sekolah");
  await page.getByLabel("Username").fill("admin");
  await page.getByLabel("Password", { exact: true }).fill("rahasia-kuat");
  await page.getByRole("button", { name: "Selesaikan setup" }).click();

  await expect(page.getByRole("heading", { name: "Setup selesai" })).toBeVisible();
  await page.getByRole("button", { name: "Ke halaman login" }).click();
  await expect(page).toHaveURL(/\/login$/);
  await expect(page.getByRole("heading", { name: "SMP Nusantara 1" })).toBeVisible();

  await page.getByLabel("Username").fill("admin");
  await page.getByLabel("Password", { exact: true }).fill("rahasia-kuat");
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/admin$/);
  await expect(page.getByRole("heading", { name: "Dashboard", level: 1 })).toBeVisible();

  // Setup tidak bisa dibuka lagi (ADR-08).
  await page.goto("/setup");
  await expect(page).not.toHaveURL(/\/setup$/);
});
