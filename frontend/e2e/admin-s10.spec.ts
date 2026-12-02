import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S10 (docs/TRD.md 14) di viewport HP: super admin membuka
 * Akun › Pengawas, menambah pengawas, melihat data login sekali, lalu
 * pengawas bisa login dan mendarat di /pengawas. Butuh backend hidup yang
 * sudah melewati setup dengan akun super admin `E2E_ADMIN_USERNAME` /
 * `E2E_ADMIN_PASSWORD` (default admin / rahasia-kuat). Username pengawas
 * diberi akhiran unik supaya spek bisa diulang di database yang sama.
 */
const ADMIN = {
  username: process.env.E2E_ADMIN_USERNAME ?? "admin",
  password: process.env.E2E_ADMIN_PASSWORD ?? "rahasia-kuat",
};
const suffix = Date.now().toString(36).slice(-5);
const PROCTOR = {
  name: `Agus Wibowo ${suffix}`,
  username: `agus.wibowo.${suffix}`,
  password: "awas-ujian-27",
};

async function login(page: Page, username: string, password: string) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Masuk" }).click();
}

async function openMenu(page: Page) {
  const menuButton = page.getByRole("button", { name: "Buka menu" });
  await expect(menuButton.or(page.getByRole("button", { name: "Keluar" }))).toBeVisible();
  if (await menuButton.isVisible()) await menuButton.click();
}

test("S10: super admin mendaftarkan pengawas, pengawas login ke /pengawas", async ({ page }) => {
  await login(page, ADMIN.username, ADMIN.password);
  await expect(page).toHaveURL(/\/admin$/);
  await expect(page.getByText("Pengawas aktif")).toBeVisible();

  await openMenu(page);
  await page.getByRole("link", { name: "Pengawas", exact: true }).click();
  await expect(page).toHaveURL(/\/admin\/pengawas$/);
  await expect(page.getByRole("heading", { name: "Akun pengawas" })).toBeVisible();

  await page.getByRole("button", { name: "Tambah pengawas" }).first().click();
  const form = page.getByRole("dialog", { name: "Tambah pengawas" });
  await form.getByLabel("Password", { exact: true }).fill("pendek");
  await form.getByRole("button", { name: "Simpan pengawas" }).click();
  await expect(form.getByText("Wajib diisi")).toHaveCount(2);
  await expect(form.getByText("Password minimal 8 karakter.").first()).toBeVisible();

  await form.getByLabel("Nama lengkap").fill(PROCTOR.name);
  await form.getByLabel("Username").fill(PROCTOR.username);
  await form.getByLabel("Password", { exact: true }).fill(PROCTOR.password);
  await form.getByRole("button", { name: "Simpan pengawas" }).click();

  const created = page.getByRole("dialog", { name: "Akun pengawas dibuat" });
  await expect(created).toBeVisible();
  await expect(
    created.getByText(`Sampaikan data login ini langsung ke ${PROCTOR.name}.`),
  ).toBeVisible();
  await expect(created.getByText(PROCTOR.password)).toBeVisible();
  await created.getByRole("button", { name: "Selesai" }).click();
  await expect(page.getByText(`Akun pengawas ${PROCTOR.name} dibuat`).first()).toBeVisible();

  await page.getByLabel("Cari pengawas").fill(suffix);
  await expect(page.getByText(PROCTOR.username)).toBeVisible();
  await expect(page.getByText("Belum pernah login").first()).toBeVisible();

  await openMenu(page);
  await page.getByRole("button", { name: "Keluar" }).click();
  await expect(page).toHaveURL(/\/login$/);

  await login(page, PROCTOR.username, PROCTOR.password);
  await expect(page).toHaveURL(/\/pengawas$/);
  // Dashboard pengawas (S11): pertama kali, pop-up Tambah room langsung terbuka.
  await expect(page.getByRole("heading", { name: "Pengawasan ujian" })).toBeVisible();
  await expect(page.getByRole("dialog", { name: "Tambah room" })).toBeVisible();
  await expect(page.getByText(`Mode pengawas · ${PROCTOR.name}`)).toBeVisible();

  // Pengawas tidak bisa membuka area peran lain.
  await page.goto("/admin/pengawas");
  await expect(page).toHaveURL(/\/pengawas$/);
  await page.goto("/guru/room");
  await expect(page).toHaveURL(/\/pengawas$/);
});
