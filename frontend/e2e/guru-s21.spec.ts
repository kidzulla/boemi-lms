import { readFile } from "node:fs/promises";

import { expect, test, type Page } from "@playwright/test";
import JSZip from "jszip";

/**
 * Skenario demo S21 (docs/TRD.md 14) di viewport HP: guru mengekspor soal
 * room menjadi PDF, lalu menjadi Word dua kolom tanpa kunci; tombolnya juga
 * ada di room yang sudah aktif. Butuh backend hidup dengan seed
 * `make seed PROFILE=demo` (guru.mtk / boemi-dev).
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

/** Tekan Ekspor di dialog dan kembalikan nama file serta isinya. */
async function exportFile(page: Page) {
  const pending = page.waitForEvent("download");
  await page
    .getByRole("dialog", { name: "Ekspor soal" })
    .getByRole("button", { name: "Ekspor" })
    .click();
  const download = await pending;
  // Toast "Soal diekspor" menyebut nama filenya.
  await expect(page.getByText(download.suggestedFilename())).toBeVisible();
  const path = await download.path();
  return { name: download.suggestedFilename(), bytes: await readFile(path) };
}

test.describe("S21: ekspor soal ke kertas", () => {
  test("PDF bawaan, lalu Word dua kolom tanpa kunci", async ({ page }) => {
    await login(page, TEACHER.username, TEACHER.password);
    await expect(page).toHaveURL(/\/guru\/room\/?$/);
    // Daftar room di HP berupa kartu: nama tautannya diawali judul room.
    await page
      .getByRole("link", { name: /^Ulangan Harian 1 Matematika/ })
      .first()
      .click();
    await expect(page).toHaveURL(/\/guru\/room\/[0-9a-f-]+\/soal$/);

    // Bawaan: PDF, 1 kolom, kunci ikut (FR-108, FR-111).
    await page.getByRole("button", { name: "Ekspor soal" }).click();
    const dialog = page.getByRole("dialog", { name: "Ekspor soal" });
    await expect(dialog.getByRole("radio", { name: "PDF" })).toBeChecked();
    await expect(dialog.getByRole("radio", { name: "1 kolom" })).toBeChecked();
    await expect(dialog.getByRole("switch", { name: "Sertakan kunci jawaban" })).toBeChecked();
    const pdf = await exportFile(page);
    expect(pdf.name).toMatch(/^soal-[A-HJ-NP-Z2-9]{6}-ulangan-harian-1-matematika\.pdf$/);
    expect(pdf.bytes.subarray(0, 5).toString("latin1")).toBe("%PDF-");
    await expect(dialog).toBeHidden();

    // Word, 2 kolom, tanpa kunci.
    await page.getByRole("button", { name: "Ekspor soal" }).click();
    await dialog.getByRole("radio", { name: "Word (.docx)" }).click();
    await dialog.getByRole("radio", { name: "2 kolom" }).click();
    await dialog.getByRole("switch", { name: "Sertakan kunci jawaban" }).uncheck({ force: true });
    const docx = await exportFile(page);
    expect(docx.name).toMatch(/^soal-[A-HJ-NP-Z2-9]{6}-ulangan-harian-1-matematika\.docx$/);
    expect(docx.bytes.subarray(0, 2).toString("latin1")).toBe("PK");
    const zip = await JSZip.loadAsync(docx.bytes);
    const xml = (await zip.file("word/document.xml")?.async("string")) ?? "";
    expect(xml).toContain("ULANGAN HARIAN 1 MATEMATIKA");
    expect(xml).toMatch(/<w:cols[^>]*w:num="2"/);
    expect(xml).not.toContain("KUNCI JAWABAN");
  });

  test("room Aktif yang soalnya terkunci tetap bisa diekspor", async ({ page }) => {
    await login(page, TEACHER.username, TEACHER.password);
    await expect(page).toHaveURL(/\/guru\/room\/?$/);
    await page
      .getByRole("link", { name: /^Penilaian Tengah Semester Matematika/ })
      .first()
      .click();
    await expect(page).toHaveURL(/\/guru\/room\/[0-9a-f-]+$/);
    await page.goto(`${page.url()}/soal`);

    await page.getByRole("button", { name: "Ekspor soal" }).click();
    const pdf = await exportFile(page);
    expect(pdf.name).toMatch(/^soal-[A-HJ-NP-Z2-9]{6}-[a-z0-9-]+\.pdf$/);
    expect(pdf.bytes.subarray(0, 5).toString("latin1")).toBe("%PDF-");
  });
});
