import { expect, test } from "@playwright/test";

/**
 * Skenario S9 (ADR-09) di viewport HP: super admin membuka menu Sistem dan
 * melihat versi terpasang, backup terakhir, dan sisa disk. Dijalankan di
 * stack Docker hasil install.sh (infra/scripts/ci/e2e.sh fase A), setelah
 * login.spec membuat super admin; instalasi baru belum pernah backup.
 */
const ADMIN = {
  username: process.env.E2E_ADMIN_USERNAME ?? "admin",
  password: process.env.E2E_ADMIN_PASSWORD ?? "rahasia-kuat",
};

test("menu Sistem: versi, backup, sisa disk", async ({ page }) => {
  await page.goto("/login");
  await page.getByLabel("Username").fill(ADMIN.username);
  await page.getByLabel("Password", { exact: true }).fill(ADMIN.password);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/admin$/);

  const menuButton = page.getByRole("button", { name: "Buka menu" });
  // Tunggu header selesai dirender: di HP ada "Buka menu", di layar lebar
  // tombol Keluar di menu samping langsung tampil (isVisible() tidak menunggu).
  await expect(menuButton.or(page.getByRole("button", { name: "Keluar" }))).toBeVisible();
  if (await menuButton.isVisible()) await menuButton.click();
  await page.getByRole("link", { name: "Sistem", exact: true }).click();
  await expect(page).toHaveURL(/\/admin\/sistem$/);
  await expect(page.getByRole("heading", { name: "Sistem", level: 1 })).toBeVisible();

  await expect(page.getByText("Versi terpasang")).toBeVisible();
  await expect(page.getByText(/^\d+\.\d+\.\d+/).first()).toBeVisible();
  await expect(
    page.getByText("Belum ada backup. Jalankan ./backup.sh di server", { exact: false }),
  ).toBeVisible();
  await expect(page.getByText(/% terpakai$/)).toBeVisible();
});
