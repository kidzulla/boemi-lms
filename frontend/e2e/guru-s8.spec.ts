import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S8 (docs/TRD.md 14): guru memantau progres room Aktif, lalu
 * membuka rekap room Ditutup dan mengunduh rekap .xlsx. Butuh backend hidup dengan
 * seed `make seed PROFILE=demo` (guru.mtk / boemi-dev): satu room Aktif
 * dengan attempt berjalan dan satu room Ditutup berisi nilai.
 */
const TEACHER = {
  username: process.env.E2E_TEACHER_USERNAME ?? "guru.mtk",
  password: process.env.E2E_TEACHER_PASSWORD ?? "boemi-dev",
};

async function login(page: Page) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(TEACHER.username);
  await page.getByLabel("Password", { exact: true }).fill(TEACHER.password);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/guru\/room$/);
}

async function openRoom(page: Page, status: "Aktif" | "Ditutup") {
  await page
    .getByRole("group", { name: "Filter status" })
    .getByRole("button", { name: status })
    .click();
  // HP: daftar room tampil sebagai kartu (desain 02 mobile).
  const card = page.getByRole("list", { name: "Daftar room" }).getByRole("link").first();
  await expect(card).toContainText(status);
  await card.click();
  await expect(page).toHaveURL(/\/guru\/room\/[0-9a-f-]+$/);
}

test.describe("S8: progres, rekap & unduhan Excel guru", () => {
  test("tab Progres menampilkan status dan sisa waktu (FR-40)", async ({ page }) => {
    await login(page);
    await openRoom(page, "Aktif");
    await page.getByRole("tab", { name: "Progres" }).click();
    await expect(page).toHaveURL(/\/progres$/);
    await expect(page.getByRole("tab", { name: "Progres" })).toHaveAttribute(
      "aria-selected",
      "true",
    );
    await expect(page.getByText(/otomatis tiap 30 detik/)).toBeVisible();
    const list = page.getByRole("list", { name: "Progres peserta" });
    await expect(list.getByText("Sedang mengerjakan").first()).toBeVisible();
    await expect(list.getByText(/^Sisa \d{2}:\d{2}$/).first()).toBeVisible();
  });

  test("tab Nilai: ringkasan, urut nilai, unduh rekap (FR-32–FR-35)", async ({ page }) => {
    await login(page);
    await openRoom(page, "Ditutup");
    await page.getByRole("tab", { name: "Nilai" }).click();
    await expect(page).toHaveURL(/\/nilai$/);
    await expect(page.getByText("Rata-rata nilai")).toBeVisible();
    await expect(page.getByText(/^Room ditutup /)).toBeVisible();
    const list = page.getByRole("list", { name: "Tabel nilai" });
    await page.getByRole("button", { name: /^Tidak mengerjakan/ }).click();
    await expect(list.getByText("Tidak mengerjakan").first()).toBeVisible();

    const download = page.waitForEvent("download");
    await page.getByRole("button", { name: "Unduh rekap" }).click();
    const file = await download;
    expect(file.suggestedFilename()).toMatch(/^nilai-[A-Z0-9]{6}-.+-\d{8}\.xlsx$/);
    await expect(page.getByText("Rekap diunduh")).toBeVisible();
  });
});
