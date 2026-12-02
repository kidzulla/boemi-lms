import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S4 (docs/TRD.md 14) di viewport HP: guru mencoba mengaktifkan
 * room yang belum lengkap (ditolak), melengkapinya, mengaktifkan, menyalin
 * Room ID dan link, menonaktifkan, lalu menduplikasi. Butuh backend hidup
 * dengan seed `make seed PROFILE=demo` (guru.mtk / boemi-dev).
 */
const TEACHER = {
  username: process.env.E2E_TEACHER_USERNAME ?? "guru.mtk",
  password: process.env.E2E_TEACHER_PASSWORD ?? "boemi-dev",
};

async function login(page: Page, username: string, password: string) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Masuk" }).click();
}

/** Isi editor soal yang sedang terbuka lalu simpan (desain 04). */
async function fillQuestion(page: Page, body: string, options: string[], key: number) {
  await page.getByLabel("Teks soal").fill(body);
  for (const [j, text] of options.entries()) {
    if (j >= 2) await page.getByRole("button", { name: /^Tambah opsi/ }).click();
    await page.getByLabel(`Opsi ${"ABCDE"[j]}`, { exact: true }).fill(text);
  }
  await page.getByRole("radio").nth(key).check();
  await page.getByRole("button", { name: "Simpan soal" }).click();
  await expect(page.getByText(/Soal \d+ ditambahkan/)).toBeVisible();
}

const ROOM_ID = /^[A-HJ-NP-Z2-9]{6}$/;

test.describe.serial("S4: aktivasi, bagikan, duplikasi", () => {
  test("aktivasi ditolak saat kosong, lalu aktif, salin, nonaktifkan, duplikat", async ({
    page,
    context,
  }) => {
    await context.grantPermissions(["clipboard-read", "clipboard-write"]);
    await login(page, TEACHER.username, TEACHER.password);
    await expect(page).toHaveURL(/\/guru\/room\/?$/);

    // Room baru tanpa soal: tombol Aktifkan room nonaktif (FR-06).
    await page.getByRole("link", { name: "Buat Room" }).first().click();
    await page.getByLabel("Nama ujian").fill("Aktivasi (E2E)");
    await page.getByLabel("Durasi (menit)").fill("30");
    await page.getByRole("button", { name: "Simpan dan tulis soal" }).click();
    await expect(page).toHaveURL(/\/guru\/room\/[0-9a-f-]+\/soal$/);
    await expect(page.getByRole("button", { name: "Aktifkan room" })).toBeDisabled();

    // Satu soal lengkap, lalu aktifkan lewat dialog (desain 06).
    await fillQuestion(page, "2 + 2 = …", ["4", "5"], 0);
    await page.getByRole("button", { name: "Aktifkan room" }).click();
    const activate = page.getByRole("dialog", { name: "Aktifkan room?" });
    await expect(activate.getByText("1, semua punya kunci")).toBeVisible();
    await activate.getByRole("button", { name: "Aktifkan room" }).click();
    await expect(page).toHaveURL(/\/guru\/room\/[0-9a-f-]+$/);
    await expect(page.getByText("Room aktif")).toBeVisible();
    await expect(page.getByRole("button", { name: "Tutup room" })).toBeVisible();
    const roomUrl = page.url();

    // Salin Room ID dan link dari kartu "Bagikan ke siswa" (FR-09, desain 07).
    const share = page.getByRole("region", { name: "Bagikan ke siswa" });
    const roomId = (await share.getByText(ROOM_ID).textContent())?.trim() ?? "";
    expect(roomId).toMatch(ROOM_ID);
    await share.getByRole("button", { name: "Salin Room ID" }).click();
    await expect(share.getByRole("button", { name: "Tersalin" })).toBeVisible();
    await expect(share.getByText(new RegExp(`/r/${roomId}$`))).toBeVisible();

    // Soal terkunci (FR-07).
    await page.goto(`${roomUrl}/soal`);
    await expect(page.getByText("Soal tidak bisa diubah setelah ujian diaktifkan")).toBeVisible();
    await expect(page.getByRole("button", { name: "Tambah soal" })).toHaveCount(0);
    await page.goto(roomUrl);

    // Nonaktifkan (belum ada attempt) → Draf, soal tetap terkunci.
    await page.getByRole("button", { name: "Nonaktifkan" }).click();
    await page
      .getByRole("dialog", { name: "Kembalikan ke Draf?" })
      .getByRole("button", { name: "Nonaktifkan" })
      .click();
    await expect(page.getByText("Room kembali ke Draf")).toBeVisible();
    await expect(page.getByText(/Room ini pernah aktif/)).toBeVisible();

    // Duplikat → Draf baru dengan Room ID baru (FR-10).
    await page.getByRole("button", { name: "Duplikat" }).click();
    await page
      .getByRole("dialog", { name: "Duplikat room?" })
      .getByRole("button", { name: "Duplikat" })
      .click();
    await expect(page.getByText("Room disalin")).toBeVisible();
    await expect(page.getByRole("heading", { name: "Aktivasi (E2E) (salinan)" })).toBeVisible();
    await expect(page.getByText(roomId, { exact: true })).toHaveCount(0);
    await expect(page.getByRole("button", { name: "Simpan soal" })).toBeEnabled();
  });
});
