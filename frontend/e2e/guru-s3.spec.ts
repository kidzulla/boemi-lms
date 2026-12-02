import { expect, test, type Page } from "@playwright/test";
import { fileURLToPath } from "node:url";

/**
 * Skenario demo S3 (docs/TRD.md 14) di viewport HP: guru membuat room Draf,
 * menulis 5 soal (satu bergambar), mengurutkan ulang, dan melihat pratinjau
 * seperti siswa. Butuh backend hidup dengan seed `make seed PROFILE=demo`
 * (guru.mtk / boemi-dev mengampu Matematika di 7A, 7B, 8A).
 */
const TEACHER = {
  username: process.env.E2E_TEACHER_USERNAME ?? "guru.mtk",
  password: process.env.E2E_TEACHER_PASSWORD ?? "boemi-dev",
};
const IMAGE = fileURLToPath(new URL("./fixtures/segitiga.png", import.meta.url));

const QUESTIONS = [
  { body: "Hasil dari 3/4 + 1/2 adalah …", options: ["5/4", "4/6", "1"], key: 0 },
  { body: "Bilangan prima antara 10 dan 20 ada sebanyak …", options: ["3", "4", "5"], key: 1 },
  { body: "KPK dari 4 dan 6 adalah …", options: ["12", "24", "2"], key: 0 },
  {
    body: "Perhatikan gambar segitiga siku-siku. Sisi miringnya …",
    options: ["5 cm", "6 cm"],
    key: 0,
    image: true,
  },
  { body: "Nilai x pada 2x + 3 = 11 adalah …", options: ["4", "7", "8"], key: 0 },
];

async function login(page: Page, username: string, password: string) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Masuk" }).click();
}

test.describe.serial("S3: guru menyusun room & soal", () => {
  test("buat room, 5 soal, urutkan, pratinjau", async ({ page }) => {
    await login(page, TEACHER.username, TEACHER.password);
    await expect(page).toHaveURL(/\/guru\/room\/?$/);

    // Desain 03: Buat Room dari menu bawah (HP).
    await page.getByRole("link", { name: "Buat Room" }).first().click();
    await expect(page).toHaveURL(/\/guru\/room\/baru$/);
    await page.getByLabel("Nama ujian").fill("Ulangan Harian 1 (E2E)");
    await page.getByRole("button", { name: /Kelas sasaran/ }).click();
    await page.getByRole("checkbox", { name: /7A/ }).check();
    await page.getByRole("button", { name: "Selesai" }).click();
    await page.getByLabel("Durasi (menit)").fill("45");
    await page.getByLabel("Pembukaan").fill("Kerjakan dengan teliti. Selamat mengerjakan.");
    await page.getByRole("button", { name: "Simpan dan tulis soal" }).click();
    await expect(page).toHaveURL(/\/guru\/room\/[0-9a-f-]+\/soal$/);

    // Desain 04: editor langsung membuka soal baru; berikutnya lewat "Tambah soal".
    for (const [i, q] of QUESTIONS.entries()) {
      if (i > 0) await page.getByRole("button", { name: "Tambah soal" }).click();
      await expect(
        page.getByRole("heading", { name: `Soal ${i + 1} dari ${i + 1}` }),
      ).toBeVisible();
      await page.getByLabel("Teks soal").fill(q.body);
      if (q.image) {
        await page
          .getByRole("button", { name: /Tambah gambar/ })
          .first()
          .click();
        const sheet = page.getByRole("dialog", { name: "Gambar soal" });
        await sheet.locator('input[type="file"]').setInputFiles(IMAGE);
        await expect(sheet.getByText("Terunggah")).toBeVisible();
        await sheet.getByRole("button", { name: "Pakai gambar" }).click();
        await expect(page.getByRole("img", { name: "Gambar soal" })).toBeVisible();
      }
      for (const [j, text] of q.options.entries()) {
        if (j >= 2) await page.getByRole("button", { name: /^Tambah opsi/ }).click();
        await page.getByLabel(`Opsi ${"ABCDE"[j]}`, { exact: true }).fill(text);
      }
      await page.getByRole("radio").nth(q.key).check();
      await page.getByRole("button", { name: "Simpan soal" }).click();
      await expect(page.getByText(`Soal ${i + 1} ditambahkan`)).toBeVisible();
    }
    await expect(page.getByText("Soal (5 dari maks. 100)")).toBeVisible();
    await expect(page.getByText("Semua 5 soal sudah punya kunci jawaban")).toBeVisible();

    // Urutkan: soal 5 naik ke posisi 4 (tombol di editor; drag hanya desktop).
    await page.getByRole("button", { name: /^Soal 5,/ }).click();
    await page.getByRole("button", { name: "Naikkan soal" }).click();
    // Soal yang dibuka ikut pindah ke nomor 4.
    await expect(page.getByRole("heading", { name: "Soal 4 dari 5" })).toBeVisible();
    await expect(page.getByLabel("Teks soal")).toHaveValue(/Nilai x pada 2x \+ 3 = 11/);

    // Desain 05: pratinjau halaman pembukaan lalu soal, tanpa tanda kunci.
    await page.getByRole("link", { name: "Pratinjau" }).click();
    await expect(page).toHaveURL(/\/pratinjau$/);
    await expect(page.getByText("Tampilan seperti yang dilihat siswa")).toBeVisible();
    await expect(page.getByText("Pembukaan dari guru")).toBeVisible();
    await expect(page.getByText("Kerjakan dengan teliti. Selamat mengerjakan.")).toBeVisible();
    await page.getByRole("tab", { name: "2. Pengerjaan soal" }).click();
    await expect(page.getByText("Soal 1", { exact: true })).toBeVisible();
    await expect(page.getByText(/^Kunci [A-E]$/)).toHaveCount(0);
    await page.getByRole("radio").first().click();
  });
});
