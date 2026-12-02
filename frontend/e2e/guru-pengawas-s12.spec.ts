import { expect, test } from "@playwright/test";

import {
  PASSWORD,
  TEACHER_A,
  TEACHER_B,
  activeRoom,
  addRoom,
  apiAs,
  studentStarting,
  suffix,
} from "./monitor-helpers";

/**
 * Skenario demo S12 (docs/TRD.md 14) di viewport HP: guru membuka Daftar Room,
 * klik "Masuk mode pengawas", menambah Room ID guru lain dan room miliknya,
 * lalu melihat dashboard yang sama dengan pengawas tanpa nilai; room miliknya
 * bertanda "Room milikmu · Buka halaman room". Butuh seed `demo`.
 */
test("S12: guru masuk mode pengawas dan mengawasi room guru lain", async ({ page }) => {
  test.setTimeout(60_000);
  const guruA = await apiAs(TEACHER_A);
  const guruB = await apiAs(TEACHER_B);
  const own = await activeRoom(guruA, `PTS Guru Sendiri ${suffix}`);
  const other = await activeRoom(guruB, `PTS Guru Lain ${suffix}`);
  const taker = await studentStarting(other.code);

  await page.goto("/login");
  await page.getByLabel("Username").fill(TEACHER_A);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/guru\/room$/);

  // Banner di Daftar Room → mode pengawas di dalam shell guru.
  const banner = page.getByRole("region", { name: "Mode pengawas" });
  await expect(banner.getByText("Bertugas mengawasi ujian?")).toBeVisible();
  await banner.getByRole("link", { name: "Masuk mode pengawas" }).click();
  await expect(page).toHaveURL(/\/guru\/pengawas$/);
  await expect(page.getByRole("heading", { name: "Mode pengawas" })).toBeVisible();
  const bottomNav = page.getByRole("navigation", { name: "Menu guru" }).last();
  await expect(bottomNav.getByRole("link", { name: "Pengawas" })).toHaveAttribute(
    "aria-current",
    "page",
  );

  // Pop-up Tambah room terbuka otomatis: room guru lain lalu room sendiri.
  await addRoom(page, other.code);
  const list = page.getByRole("button", { name: /Room yang diawasi · 1/ });
  await list.click();
  await page.getByRole("button", { name: "Tambah room" }).click();
  await addRoom(page, own.code);
  await expect(page.getByRole("button", { name: /Room yang diawasi · 2/ })).toBeVisible();

  // Siswa di room guru lain tampil tanpa nilai atau NISN (FR-57).
  const students = page.getByRole("list", { name: "Siswa yang diawasi" });
  const card = students.getByRole("article", { name: taker.name }).first();
  await expect(card.getByText("Sedang mengerjakan")).toBeVisible({ timeout: 15_000 });
  await expect(page.getByText(/NISN|Nilai/)).toHaveCount(0);

  // Hanya room milik sendiri yang bertanda, dan tautannya membuka halaman room.
  const ownLinks = page.getByRole("link", { name: "Room milikmu · Buka halaman room" });
  await expect(ownLinks).toHaveCount(1);
  await ownLinks.click();
  await expect(page).toHaveURL(new RegExp(`/guru/room/${own.id}$`));

  expect((await guruA.post(`/api/v1/teacher/rooms/${own.id}/close`)).ok()).toBeTruthy();
  expect((await guruB.post(`/api/v1/teacher/rooms/${other.id}/close`)).ok()).toBeTruthy();
});
