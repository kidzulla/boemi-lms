import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S5 (docs/TRD.md 14) di viewport HP: siswa masuk via Room ID
 * dan via link, mengerjakan 5 soal, menekan Kirim (konfirmasi menyebut jumlah
 * soal belum dijawab), lalu melihat "Ujian selesai" + "Jawaban terkirim…". Butuh backend hidup
 * dengan seed `make seed PROFILE=demo` (siswa.7a.01 / boemi-dev) dan sebuah
 * room Aktif yang belum dikerjakan siswa itu (E2E_ROOM_CODE; default = room
 * Aktif Matematika seed demo). Setiap siswa hanya punya satu kesempatan per
 * room, jadi pakai siswa berbeda (E2E_STUDENT_USERNAME) untuk menjalankan ulang.
 */
const STUDENT = {
  username: process.env.E2E_STUDENT_USERNAME ?? "siswa.7a.01",
  password: process.env.E2E_STUDENT_PASSWORD ?? "boemi-dev",
};
const ROOM_CODE = process.env.E2E_ROOM_CODE ?? "J5SQTA";

async function login(page: Page, username: string, password: string) {
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Masuk" }).click();
}

test.describe.serial("S5: siswa mengerjakan", () => {
  test("link saat belum login → login → kembali ke room (FR-17)", async ({ page }) => {
    await page.goto(`/r/${ROOM_CODE}`);
    await expect(page).toHaveURL(new RegExp(`/login\\?next=%2Fr%2F${ROOM_CODE}$`));
    await login(page, STUDENT.username, STUDENT.password);
    await expect(page).toHaveURL(new RegExp(`/siswa/ujian/${ROOM_CODE}/?$`));
    await expect(page.getByRole("heading", { name: "Aturan ujian" })).toBeVisible();
  });

  test("masuk via kode, kerjakan 5 soal, kirim, menunggu hasil", async ({ page }) => {
    await page.goto("/login");
    await login(page, STUDENT.username, STUDENT.password);
    await expect(page).toHaveURL(/\/siswa$/);

    // HP: kartu "Ada ujian dari gurumu?" membuka bottom sheet Kode Ruang Ujian.
    await page.getByRole("button", { name: "Masuk ruang ujian" }).click();
    const sheet = page.getByRole("dialog", { name: "Masuk ruang ujian" });

    // Kode salah → "Room tidak tersedia" di bawah kolom, tetap di beranda (FR-19).
    await sheet.getByLabel("Kode Ruang Ujian").fill("ZZZZZ2");
    await sheet.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(sheet.getByRole("alert")).toHaveText("Room tidak tersedia");
    await expect(page).toHaveURL(/\/siswa$/);

    await sheet.getByLabel("Kode Ruang Ujian").fill(ROOM_CODE.toLowerCase());
    await sheet.getByRole("button", { name: "Masuk", exact: true }).click();
    await expect(page).toHaveURL(new RegExp(`/siswa/ujian/${ROOM_CODE}/?$`));
    await page.getByRole("link", { name: "Mulai" }).click();

    await expect(page).toHaveURL(new RegExp(`/siswa/ujian/${ROOM_CODE}/kerjakan$`));
    await expect(page.getByRole("timer")).toBeVisible();
    await expect(page.getByRole("main").getByText(/^Soal 1 dari \d+$/)).toBeVisible();

    for (let i = 0; i < 5; i++) {
      await page.getByRole("radio").first().click();
      await expect(page.getByRole("status").filter({ hasText: "Tersimpan" })).toBeVisible();
      await page.getByRole("button", { name: "Soal berikutnya" }).click();
    }
    await expect(page.getByRole("main").getByText(/^Soal 6 dari \d+$/)).toBeVisible();

    // Lompat ke soal terakhir lewat navigator, lalu Kirim.
    await page.getByRole("button", { name: /^Buka navigasi soal, soal 6 dari \d+$/ }).click();
    const nav = page.getByRole("dialog", { name: "Navigasi soal" });
    await expect(nav.getByText(/^5 dari \d+ soal sudah dijawab$/)).toBeVisible();
    const buttons = nav.getByRole("button", { name: /^Soal \d+/ });
    await buttons.last().click();
    // Soal terakhir: tombol Berikutnya di bar bawah berganti Kirim Jawaban.
    await expect(page.getByRole("button", { name: "Soal berikutnya" })).toBeHidden();
    await page.getByRole("button", { name: "Kirim Jawaban" }).click();
    const confirm = page.getByRole("dialog", { name: "Kirim jawaban?" });
    await expect(
      confirm.getByText("Setelah dikirim, jawaban tidak bisa diubah lagi."),
    ).toBeVisible();
    await expect(
      confirm.getByText(/Masih ada \d+ soal belum dijawab\. Kirim sekarang\?/),
    ).toBeVisible();
    await confirm.getByRole("button", { name: "Kirim Jawaban" }).click();

    await expect(page).toHaveURL(new RegExp(`/siswa/ujian/${ROOM_CODE}/selesai`));
    await expect(page.getByRole("heading", { name: "Ujian selesai" })).toBeVisible();
    await expect(page.getByRole("status")).toHaveText(
      "Jawaban terkirim. Nilai akan tampil setelah guru menutup ujian.",
    );
    await expect(page.getByText("Dikirim siswa")).toBeVisible();
    await expect(page.getByText("Waktu kirim")).toBeVisible();

    // Link room lagi → beranda dengan "Kamu sudah mengerjakan ujian ini" di bawah kolom kode (FR-20).
    await page.goto(`/siswa/ujian/${ROOM_CODE}`);
    await expect(page).toHaveURL(/\/siswa\?/);
    const again = page.getByRole("dialog", { name: "Masuk ruang ujian" });
    await expect(again.getByRole("alert")).toHaveText("Kamu sudah mengerjakan ujian ini");
    await expect(again.getByLabel("Kode Ruang Ujian")).toHaveValue(ROOM_CODE);
  });
});
