import { expect, test } from "@playwright/test";

import {
  CLASS,
  PASSWORD,
  PROCTOR,
  TEACHER_A,
  TEACHER_B,
  activeRoom,
  addRoom,
  apiAs,
  studentStarting,
  suffix,
} from "./monitor-helpers";

/**
 * Skenario demo S11 (docs/TRD.md 14) di viewport HP: pengawas menambah dua
 * Room ID, melihat semua siswanya, memfilter kelas, melihat siswa yang
 * pindah tab naik ke "Perlu ditegur" dalam ≤ 10 detik (toast; bunyi tidak
 * bisa diuji di headless), lalu guru menutup satu room dan room itu bertanda
 * Ditutup. Butuh backend hidup dengan seed `make seed PROFILE=demo`
 * (password semua akun `boemi-dev`). Spek membuat room sendiri lewat API,
 * jadi room seed tidak berubah dan spek bisa diulang.
 */
test("S11: pengawas mengawasi dua room, memfilter kelas, melihat Perlu ditegur", async ({
  page,
}) => {
  // Dua kali menunggu polling 10 detik (pelanggaran, room ditutup).
  test.setTimeout(90_000);
  const guruA = await apiAs(TEACHER_A);
  const guruB = await apiAs(TEACHER_B);
  const roomA = await activeRoom(guruA, `PTS Pengawasan A ${suffix}`);
  const roomB = await activeRoom(guruB, `PTS Pengawasan B ${suffix}`);

  await page.goto("/login");
  await page.getByLabel("Username").fill(PROCTOR);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/pengawas$/);
  await expect(page.getByRole("heading", { name: "Pengawasan ujian" })).toBeVisible();

  // Kode yang bukan room Aktif → "Room tidak tersedia" (pop-up terbuka otomatis).
  const dialog = page.getByRole("dialog", { name: "Tambah room" });
  await dialog.getByLabel("Room ID").fill("ZZZZZZ");
  await dialog.getByRole("button", { name: "Tambah" }).click();
  await expect(dialog.getByText("Room tidak tersedia")).toBeVisible();
  await addRoom(page, roomA.code.toLowerCase());

  await page.getByRole("button", { name: /Room yang diawasi · 1/ }).click();
  await page.getByRole("button", { name: "Tambah room" }).click();
  await addRoom(page, roomB.code);
  await expect(page.getByRole("button", { name: /Room yang diawasi · 2/ })).toBeVisible();

  const students = page.getByRole("list", { name: "Siswa yang diawasi" });
  await expect(students.getByText(roomA.code).first()).toBeVisible();
  await expect(students.getByText(roomB.code).first()).toBeVisible();

  // Filter kelas lewat bottom sheet.
  await page.getByRole("button", { name: "Filter", exact: true }).click();
  const sheet = page.getByRole("dialog", { name: "Filter siswa" });
  await sheet.getByRole("button", { name: "Kelas" }).click();
  await sheet.getByRole("option", { name: new RegExp(`^${CLASS}`) }).click();
  await sheet.getByRole("button", { name: /^Tampilkan \d+ siswa$/ }).click();
  await expect(page.getByText(`Kelas: ${CLASS}`)).toBeVisible();

  // Seorang siswa 8A mulai di room A lalu pindah tab (pelanggaran ke-1).
  const taker = await studentStarting(roomA.code);
  const card = students.getByRole("article", { name: taker.name }).first();
  await expect(card.getByText("Sedang mengerjakan")).toBeVisible({ timeout: 15_000 });
  const violation = await taker.api.post(
    `/api/v1/student/attempts/${taker.attempt.attempt_id}/violations`,
    {
      headers: { "X-Attempt-Session": taker.attempt.session_id },
      data: { kind: "tab_hidden", duration_ms: 3000 },
    },
  );
  expect((await violation.json()).violation_count).toBe(1);
  await expect(page.getByText(`${taker.name} perlu ditegur`)).toBeVisible({ timeout: 12_000 });
  await expect(card.getByText("Perlu ditegur")).toBeVisible();
  await expect(card.getByText(/Pindah tab · \d{2}\.\d{2}/)).toBeVisible();

  // Tidak ada nilai atau NISN di dashboard pengawas (FR-57).
  await expect(page.getByText(/NISN/)).toHaveCount(0);

  // Guru B menutup room-nya: room bertanda Ditutup dan tidak diperbarui lagi.
  expect((await guruB.post(`/api/v1/teacher/rooms/${roomB.id}/close`)).ok()).toBeTruthy();
  const list = page.getByRole("button", { name: /Room yang diawasi · 2/ });
  await expect(list).toContainText(`${roomB.code} (ditutup)`, { timeout: 12_000 });
  // Daftar room masih terbuka sejak menambah room B.
  await expect(page.getByText(/Ditutup guru \d{2}\.\d{2} · tidak diperbarui lagi/)).toBeVisible();

  // Room A selesai dipakai: tutup supaya tidak tertinggal Aktif.
  expect((await guruA.post(`/api/v1/teacher/rooms/${roomA.id}/close`)).ok()).toBeTruthy();
});
