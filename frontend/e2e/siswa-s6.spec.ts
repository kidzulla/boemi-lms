/// <reference lib="dom" />
import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S6 (docs/TRD.md 14) di viewport HP: koneksi putus → jawaban
 * antre lalu terkirim saat online; tab kedua mengambil alih → tab lama
 * terkunci "Ujian dibuka di tempat lain"; pindah tab sampai batas room → jawaban
 * dikirim dengan alasan pelanggaran fokus. Butuh backend hidup dengan seed
 * `make seed PROFILE=demo` dan dua siswa yang belum mengerjakan room
 * E2E_ROOM_CODE (satu kesempatan per siswa per room).
 */
const PASSWORD = process.env.E2E_STUDENT_PASSWORD ?? "boemi-dev";
const STUDENT_A = process.env.E2E_STUDENT_USERNAME ?? "siswa.7a.03";
const STUDENT_B = process.env.E2E_STUDENT_USERNAME_2 ?? "siswa.7a.04";
const ROOM_CODE = process.env.E2E_ROOM_CODE ?? "J5SQTA";

async function login(page: Page, username: string) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/siswa$/);
}

async function startExam(page: Page) {
  await page.goto(`/siswa/ujian/${ROOM_CODE}`);
  await page.getByRole("link", { name: /Mulai|Lanjutkan/ }).click();
  await expect(page).toHaveURL(new RegExp(`/siswa/ujian/${ROOM_CODE}/kerjakan$`));
  await expect(page.getByRole("main").getByText(/^Soal 1 dari \d+$/)).toBeVisible();
}

/** Simulasikan pindah tab selama `ms` lewat `visibilityState` + `visibilitychange`. */
async function leaveTab(page: Page, ms: number) {
  await page.evaluate((hiddenMs) => {
    const setState = (state: DocumentVisibilityState) =>
      Object.defineProperty(document, "visibilityState", { configurable: true, value: state });
    setState("hidden");
    document.dispatchEvent(new Event("visibilitychange"));
    return new Promise<void>((resolve) =>
      setTimeout(() => {
        setState("visible");
        document.dispatchEvent(new Event("visibilitychange"));
        resolve();
      }, hiddenMs),
    );
  }, ms);
}

test.describe.serial("S6: ketahanan ujian", () => {
  test("putus koneksi → jawaban antre, terkirim saat online; tab kedua mengambil alih", async ({
    browser,
  }) => {
    const context = await browser.newContext();
    const tabA = await context.newPage();
    await login(tabA, STUDENT_A);
    await startExam(tabA);

    // Offline: pilihan tetap bisa, indikator gagal + banner, lalu online lagi.
    await context.setOffline(true);
    await tabA.getByRole("radio").first().click();
    await expect(tabA.getByRole("alert").filter({ hasText: "Koneksi terputus" })).toBeVisible();
    await expect(tabA.getByText("Gagal menyimpan,")).toBeVisible();
    await context.setOffline(false);
    await expect(tabA.getByRole("status").filter({ hasText: "Tersimpan" })).toBeVisible({
      timeout: 15_000,
    });
    await expect(tabA.getByRole("alert").filter({ hasText: "Koneksi terputus" })).toBeHidden();

    // Tab kedua (sesi baru) mengambil alih; jawaban tadi ikut.
    const tabB = await context.newPage();
    await startExam(tabB);
    await expect(tabB.getByRole("radio", { checked: true })).toHaveCount(1);

    // Tab lama terkunci saat menyimpan jawaban berikutnya.
    await tabA.getByRole("radio").nth(1).click();
    await expect(tabA.getByRole("heading", { name: "Ujian dibuka di tempat lain" })).toBeVisible();

    // Ambil alih balik dari tab lama → tab B yang terkunci giliran berikutnya.
    await tabA.getByRole("button", { name: "Lanjutkan di sini" }).click();
    await expect(tabA.getByRole("main").getByText(/^Soal 1 dari \d+$/)).toBeVisible();
    await tabB.getByRole("radio").nth(2).click();
    await expect(tabB.getByRole("heading", { name: "Ujian dibuka di tempat lain" })).toBeVisible();
    await context.close();
  });

  test("pindah tab sampai batas room → peringatan lalu dikirim dengan alasan pelanggaran fokus", async ({
    page,
  }) => {
    await login(page, STUDENT_B);
    await startExam(page);

    // Sebentar (< ambang 2 detik) tidak dihitung.
    await leaveTab(page, 500);
    await expect(page.getByRole("alertdialog")).toBeHidden();

    // Room Aktif di seed demo memakai batas 3 (S15, ADR-19).
    // Pelanggaran ke-1 → peringatan biasa dengan hitungan terhadap batas room.
    await leaveTab(page, 2500);
    const warning = page.getByRole("alertdialog");
    await expect(
      warning.getByText(
        "Kamu meninggalkan halaman ujian. Pelanggaran 1 dari 3. Jika mencapai 3, jawabanmu langsung dikirim.",
      ),
    ).toBeVisible();
    await expect(
      warning.getByText("Waktu tetap berjalan selama peringatan ini terbuka."),
    ).toBeVisible();
    await warning.getByRole("button", { name: "Lanjutkan ujian" }).click();
    await expect(warning).toBeHidden();

    // Pelanggaran ke-2 → peringatan terakhir (kalimat PRD 8.1).
    await leaveTab(page, 2500);
    await expect(warning.getByRole("heading", { name: "Peringatan terakhir" })).toBeVisible();
    await expect(
      warning.getByText(
        "Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim.",
      ),
    ).toBeVisible();
    await warning.getByRole("button", { name: "Lanjutkan ujian" }).click();
    await expect(warning).toBeHidden();

    // Pelanggaran ke-3 (batas room) → halaman selesai dengan alasan pelanggaran fokus.
    await leaveTab(page, 2500);
    await expect(page).toHaveURL(new RegExp(`/siswa/ujian/${ROOM_CODE}/selesai`));
    await expect(page.getByRole("status")).toContainText(
      "Kamu mencapai batas pelanggaran mode fokus",
    );
    await expect(page.getByText("Pelanggaran fokus", { exact: true })).toBeVisible();
  });
});
