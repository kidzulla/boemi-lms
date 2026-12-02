import { devices, expect, test, type Page } from "@playwright/test";

import {
  PASSWORD,
  PROCTOR,
  TEACHER_A,
  TEACHER_B,
  activeRoom,
  apiAs,
  studentStarting,
  suffix,
} from "./monitor-helpers";

/**
 * Skenario demo S13 (docs/TRD.md 14, FR-59, FR-60) di viewport HP: siswa
 * pindah tab, dan baris siswa itu berubah di dashboard pengawas **dan** guru
 * dalam ≤ 2 detik lewat SSE (bukan polling 10 detik). Lalu jaringan pemantau
 * mati 30 detik: badge "Menyambung ulang…", siswa mengirim jawaban selama
 * itu, dan setelah online lagi dashboard tersambung ulang ("Langsung") dan
 * akurat tanpa memuat ulang halaman.
 *
 * Di CI spek ini berjalan lewat Caddy (stack Docker, infra/scripts/ci/e2e.sh),
 * jadi sekaligus membuktikan Caddy tidak menahan atau mengompres
 * `text/event-stream`. Butuh seed `demo` (password semua akun `boemi-dev`).
 */

/** FR-59: target ≤ 2 detik; sedikit kelonggaran untuk runner CI yang lambat. */
const LIVE_WITHIN_MS = 2_500;

async function login(page: Page, username: string, landing: RegExp) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(PASSWORD);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(landing);
}

function badge(page: Page, label: string) {
  return page.getByRole("status").filter({ hasText: label });
}

test("S13: perubahan siswa tampil ≤ 2 detik di dashboard pengawas dan guru", async ({
  page,
  browser,
}) => {
  test.setTimeout(150_000);
  const guruA = await apiAs(TEACHER_A);
  const room = await activeRoom(guruA, `PTS Real-time ${suffix}`);
  const taker = await studentStarting(room.code);

  // Pengawas.
  await login(page, PROCTOR, /\/pengawas$/);
  await page.goto(`/pengawas?room=${room.code}`);
  await expect(badge(page, "Langsung")).toBeVisible({ timeout: 10_000 });

  // Guru lain dalam mode pengawas (perangkat kedua).
  const { baseURL, ignoreHTTPSErrors } = test.info().project.use;
  const teacherContext = await browser.newContext({
    ...devices["Pixel 7"],
    baseURL,
    ignoreHTTPSErrors,
  });
  const teacher = await teacherContext.newPage();
  await login(teacher, TEACHER_B, /\/guru\/room$/);
  await teacher.goto(`/guru/pengawas?room=${room.code}`);
  await expect(badge(teacher, "Langsung")).toBeVisible({ timeout: 10_000 });

  const cardOn = (p: Page) =>
    p
      .getByRole("list", { name: "Siswa yang diawasi" })
      .getByRole("article", { name: taker.name })
      .first();
  await expect(cardOn(page).getByText("Sedang mengerjakan")).toBeVisible();
  await expect(cardOn(teacher).getByText("Sedang mengerjakan")).toBeVisible();

  // Siswa pindah tab → "Perlu ditegur" di kedua dashboard dalam ≤ 2 detik.
  const violation = await taker.api.post(
    `/api/v1/student/attempts/${taker.attempt.attempt_id}/violations`,
    {
      headers: { "X-Attempt-Session": taker.attempt.session_id },
      data: { kind: "tab_hidden", duration_ms: 3000 },
    },
  );
  expect((await violation.json()).violation_count).toBe(1);
  await expect(cardOn(page).getByText("Perlu ditegur")).toBeVisible({ timeout: LIVE_WITHIN_MS });
  await expect(cardOn(teacher).getByText("Perlu ditegur")).toBeVisible({
    timeout: LIVE_WITHIN_MS,
  });
  await expect(page.getByText(`${taker.name} perlu ditegur`)).toBeVisible();
  await expect(page.getByText(/NISN|Nilai/)).toHaveCount(0);

  // Jaringan pengawas mati 30 detik; siswa mengirim jawaban selama itu.
  await page.context().setOffline(true);
  await expect(badge(page, "Menyambung ulang…")).toBeVisible({ timeout: 10_000 });
  const submit = await taker.api.post(
    `/api/v1/student/attempts/${taker.attempt.attempt_id}/submit`,
    { headers: { "X-Attempt-Session": taker.attempt.session_id } },
  );
  expect(submit.ok()).toBeTruthy();
  // Guru yang tetap online melihatnya seketika.
  await expect(cardOn(teacher).getByText("Sudah mengirim")).toBeVisible({
    timeout: LIVE_WITHIN_MS,
  });
  // Emulasi offline Playwright tidak selalu memutus stream yang sudah terbuka,
  // jadi isi kartu selama offline tidak diperiksa; yang diuji adalah badge dan
  // keadaan akhir setelah online lagi.
  await page.waitForTimeout(30_000);

  // Online lagi: tersambung ulang dan akurat tanpa memuat ulang halaman.
  await page.context().setOffline(false);
  await expect(badge(page, "Langsung")).toBeVisible({ timeout: 10_000 });
  await expect(cardOn(page).getByText("Sudah mengirim")).toBeVisible();

  await teacherContext.close();
  expect((await guruA.post(`/api/v1/teacher/rooms/${room.id}/close`)).ok()).toBeTruthy();
});
