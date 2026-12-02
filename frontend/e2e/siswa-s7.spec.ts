import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S7 (docs/TRD.md 14) di viewport HP: siswa membuka beranda,
 * memfilter Riwayat Ujian, membuka detail hasil room Ditutup (nilai, benar
 * dari total), membuka dialog "Menunggu hasil", dan melihat baris "Tidak
 * mengerjakan". Butuh backend hidup
 * dengan seed `make seed PROFILE=demo` (siswa.7a.01 / boemi-dev): room
 * Ditutup seed punya attempt bernilai untuk siswa ini. Baris "Tidak
 * mengerjakan" memakai siswa lain yang melewatkan satu room Ditutup seed
 * (E2E_NOT_TAKEN_USERNAME, bawaan siswa.7a.06).
 */
const STUDENT = {
  username: process.env.E2E_STUDENT_USERNAME ?? "siswa.7a.01",
  password: process.env.E2E_STUDENT_PASSWORD ?? "boemi-dev",
};

const NOT_TAKEN_USERNAME = process.env.E2E_NOT_TAKEN_USERNAME ?? "siswa.7a.06";

async function login(page: Page, username = STUDENT.username) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(STUDENT.password);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/siswa$/);
}

test.describe("S7: riwayat & nilai siswa", () => {
  test("filter Nilai tersedia → detail hasil dengan nilai (FR-36–FR-38)", async ({ page }) => {
    await login(page);
    await expect(page.getByRole("heading", { name: "Riwayat Ujian" })).toBeVisible();

    const filter = page.getByRole("group", { name: "Filter status riwayat" });
    await filter.getByRole("button", { name: "Nilai tersedia" }).click();
    await expect(page).toHaveURL(/status=score_available/);
    const list = page.getByRole("list", { name: "Riwayat Ujian" });
    const first = list.getByRole("listitem").first();
    await expect(first.getByText("Nilai tersedia")).toBeVisible();
    await expect(first.getByLabel("Nilai", { exact: true })).toHaveText(/^\d+$/);

    await first.getByRole("link").first().click();
    await expect(page).toHaveURL(/\/siswa\/riwayat\/[0-9a-f-]+$/);
    // Tunggu halaman detail tampil dulu (daftar lama bisa masih terlihat sesaat).
    await expect(page.getByText(/^\d+ dari \d+ soal benar$/)).toBeVisible();
    await expect(page.getByLabel("Nilai", { exact: true })).toHaveText(/^\d+$/);
    await expect(page.getByText("dari 100", { exact: true })).toBeVisible();
    await expect(page.getByText("Waktu mulai", { exact: true })).toBeVisible();
    await expect(page.getByText("Waktu kirim", { exact: true })).toBeVisible();
    await expect(page.getByText(/^Kunci jawaban dan pembahasan tidak ditampilkan/)).toBeVisible();

    await page.getByRole("link", { name: "Riwayat Ujian" }).click();
    await expect(page).toHaveURL(/\/siswa$/);
  });

  test("filter Tidak mengerjakan → baris tanpa tanggal dan nilai (FR-36)", async ({ page }) => {
    await login(page, NOT_TAKEN_USERNAME);
    await page
      .getByRole("group", { name: "Filter status riwayat" })
      .getByRole("button", { name: "Tidak mengerjakan" })
      .click();
    await expect(page).toHaveURL(/status=not_taken/);
    const first = page.getByRole("list", { name: "Riwayat Ujian" }).getByRole("listitem").first();
    await expect(first.getByText("Tidak mengerjakan")).toBeVisible();
    await expect(first.getByLabel("Nilai belum ada")).toHaveText("–");
    await expect(first.getByText(/ · –$/)).toBeVisible();
    // Baris Tidak mengerjakan tidak bisa dibuka (desain Beranda).
    await expect(first.getByRole("link")).toHaveCount(0);
    await expect(first.getByRole("button")).toHaveCount(0);
  });

  test("filter Menunggu hasil → pesan nilai belum ada (PRD 6.2)", async ({ page }) => {
    await login(page);
    await page
      .getByRole("group", { name: "Filter status riwayat" })
      .getByRole("button", { name: "Menunggu hasil" })
      .click();
    await expect(page).toHaveURL(/status=/);
    // count() tidak menunggu: pastikan daftar hasil filter sudah dimuat dulu.
    await page.waitForLoadState("networkidle");
    const list = page.getByRole("list", { name: "Riwayat Ujian" });
    if ((await list.getByRole("listitem").count()) === 0) {
      test.skip(true, "siswa ini belum punya attempt di room yang masih Aktif");
    }
    // Baris Menunggu hasil membuka dialog di atas beranda (desain MenungguHasil).
    await list.getByRole("listitem").first().getByRole("button").click();
    const dialog = page.getByRole("dialog");
    await expect(dialog.getByText("Nilai akan tampil setelah guru menutup ujian.")).toBeVisible();
    await expect(page.getByLabel("Nilai", { exact: true })).toHaveCount(0);
    await dialog.getByRole("button", { name: "Tutup" }).click();
    await expect(dialog).toBeHidden();
  });
});
