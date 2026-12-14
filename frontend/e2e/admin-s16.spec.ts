import {
  expect,
  request as playwrightRequest,
  test,
  type APIRequestContext,
} from "@playwright/test";

/**
 * Skenario demo S16 (ADR-20, docs/TRD.md 14) di viewport HP: super admin
 * menyambungkan provider tiruan, mengaktifkan, menonaktifkan, dan menghapus
 * konfigurasi; `GET /teacher/rooms/{id}/ai-status` mengikuti.
 *
 * Butuh aplikasi dengan `APP_ENV=development` dan `AI_FAKE_PROVIDER=true`
 * (provider tiruan di dalam proses, tanpa jaringan): lihat langkah S16 di
 * infra/scripts/ci/e2e.sh. Tidak pernah memanggil API berbayar. Dijalankan
 * setelah login.spec membuat super admin.
 */
const ADMIN = {
  username: process.env.E2E_ADMIN_USERNAME ?? "admin",
  password: process.env.E2E_ADMIN_PASSWORD ?? "rahasia-kuat",
};
const MUTATE = { "x-requested-with": "e2e" };
/** Kunci tiruan; provider tiruan menerima apa pun kecuali penanda salah/saldo/lambat. */
const KEY = "kunci-tiruan-e2e-0123456789abcdef";
const KEY_HINT = "kun…cdef";
const TEACHER_PASSWORD = "guru-e2e-rahasia";

async function json<T>(response: { ok(): boolean; status(): number; json(): Promise<unknown> }) {
  expect(response.ok(), `status ${response.status()}`).toBeTruthy();
  return (await response.json()) as T;
}

/** Guru dengan satu mapel dan kelas, lalu satu room Draf miliknya. */
async function teacherWithRoom(admin: APIRequestContext, baseURL: string) {
  const tag = Date.now().toString(36);
  const subject = await json<{ id: string }>(
    await admin.post("/api/v1/admin/subjects", {
      headers: MUTATE,
      data: { name: `Mapel AI ${tag}` },
    }),
  );
  const klass = await json<{ id: string }>(
    await admin.post("/api/v1/admin/classes", {
      headers: MUTATE,
      data: { name: `AI-${tag}`.slice(0, 20), academic_year: "2026/2027" },
    }),
  );
  const username = `guru.ai.${tag}`;
  const teacher = await json<{ id: string }>(
    await admin.post("/api/v1/admin/teachers", {
      headers: MUTATE,
      data: { full_name: "Guru Uji AI", username, password: TEACHER_PASSWORD },
    }),
  );
  await json(
    await admin.put("/api/v1/admin/teaching-assignments", {
      headers: MUTATE,
      data: {
        subject_id: subject.id,
        assignments: [{ class_id: klass.id, teacher_ids: [teacher.id] }],
      },
    }),
  );

  const api = await playwrightRequest.newContext({ baseURL, ignoreHTTPSErrors: true });
  await json(
    await api.post("/api/v1/auth/login", {
      headers: MUTATE,
      data: { username, password: TEACHER_PASSWORD },
    }),
  );
  const room = await json<{ id: string }>(
    await api.post("/api/v1/teacher/rooms", {
      headers: MUTATE,
      data: { title: "Ulangan uji AI", subject_id: subject.id, duration_minutes: 30 },
    }),
  );
  const available = async () => {
    const status = await json<Record<string, unknown>>(
      await api.get(`/api/v1/teacher/rooms/${room.id}/ai-status`),
    );
    // Guru tidak pernah menerima penyedia, model, atau key.
    expect(JSON.stringify(status)).not.toMatch(/custom|model-sekolah|kunci|kun…/);
    return status.available;
  };
  return { available, dispose: () => api.dispose() };
}

test("super admin menyambungkan Asisten AI; status guru mengikuti", async ({ page, baseURL }) => {
  await page.goto("/login");
  await page.getByLabel("Username").fill(ADMIN.username);
  await page.getByLabel("Password", { exact: true }).fill(ADMIN.password);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/admin$/);

  // Mulai dari keadaan bersih supaya spek bisa diulang.
  await page.request.delete("/api/v1/admin/ai", { headers: MUTATE });
  const teacher = await teacherWithRoom(page.request, baseURL ?? "http://localhost:5173");
  expect(await teacher.available()).toBe(false);

  const menuButton = page.getByRole("button", { name: "Buka menu" });
  await expect(menuButton.or(page.getByRole("button", { name: "Keluar" }))).toBeVisible();
  if (await menuButton.isVisible()) await menuButton.click();
  await page.getByRole("link", { name: "Asisten AI", exact: true }).click();
  await expect(page).toHaveURL(/\/admin\/asisten-ai$/);
  await expect(
    page.getByRole("heading", { name: "Asisten AI untuk membuat soal", level: 1 }),
  ).toBeVisible();

  const status = page.getByRole("region", { name: "Status fitur" });
  await expect(status.getByText("Belum dikonfigurasi")).toBeVisible();
  const save = page.getByRole("button", { name: "Simpan dan aktifkan" });
  await expect(save).toBeDisabled();

  // Custom tanpa daftar model: uji, ketik model, uji lagi (FR-79).
  await page.getByRole("combobox", { name: "Penyedia AI" }).click();
  await page.getByRole("option", { name: "Custom (kompatibel OpenAI)" }).click();
  await page.getByLabel("Alamat endpoint").fill("https://ai.contoh.com/v1");
  await page.getByLabel("API key").fill(KEY);
  await page.getByRole("button", { name: "Uji koneksi" }).click();
  await expect(
    page.getByText(
      "Penyedia ini tidak memberikan daftar model. Ketik nama model, lalu uji koneksi lagi.",
    ),
  ).toBeVisible();
  await expect(save).toBeDisabled();

  const model = page.getByRole("textbox", { name: "Model" });
  // Model yang tidak ada ditolak dengan pesan tetap, bukan teks penyedia.
  await model.fill("model-tidak-ada");
  await page.getByRole("button", { name: "Uji koneksi" }).click();
  await expect(
    page.getByText("Model tidak ditemukan di penyedia ini. Periksa nama modelnya."),
  ).toBeVisible();

  await model.fill("model-sekolah");
  await page.getByRole("button", { name: "Uji koneksi" }).click();
  await expect(page.getByText("Terhubung. Pilih model yang akan dipakai guru.")).toBeVisible();
  await expect(page.getByText("Centang persetujuan untuk mengaktifkan.")).toBeVisible();
  await expect(save).toBeDisabled();

  await page.getByRole("checkbox", { name: /^Saya memahami/ }).check();
  await save.click();
  // Toast: "Berhasil: Asisten AI aktif".
  await expect(page.getByText(/Asisten AI aktif$/)).toBeVisible();
  await expect(status.getByText("Aktif", { exact: true })).toBeVisible();
  // Key hanya tampil tersamar dan tidak pernah kembali ke halaman.
  await expect(page.getByText(KEY_HINT)).toBeVisible();
  await expect(page.getByText(KEY)).toHaveCount(0);
  expect(await page.content()).not.toContain(KEY);
  expect(await teacher.available()).toBe(true);

  // Tidak ada yang melebar keluar layar HP.
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(1);

  // Ganti key dengan key yang ditolak: key lama tetap dipakai.
  await page.getByRole("button", { name: "Ganti API key" }).click();
  const dialog = page.getByRole("dialog");
  await dialog.getByLabel("API key").fill("kunci-salah-e2e-0123456789abcdef");
  await dialog.getByRole("button", { name: "Uji dan simpan" }).click();
  await expect(
    dialog.getByText("API key tidak diterima penyedia. Periksa lagi key-nya."),
  ).toBeVisible();
  await dialog.getByRole("button", { name: "Batal" }).click();
  await expect(page.getByText(KEY_HINT)).toBeVisible();

  // Nonaktifkan lalu aktifkan lagi (FR-83).
  await status.getByRole("button", { name: "Nonaktifkan" }).click();
  await page.getByRole("dialog").getByRole("button", { name: "Nonaktifkan" }).click();
  await expect(status.getByText("Nonaktif", { exact: true })).toBeVisible();
  expect(await teacher.available()).toBe(false);
  await status.getByRole("button", { name: "Aktifkan lagi" }).click();
  await expect(status.getByText("Aktif", { exact: true })).toBeVisible();
  expect(await teacher.available()).toBe(true);

  // Tab Pemakaian: route sendiri, masih kosong sebelum S18.
  await page.getByRole("tab", { name: "Pemakaian" }).click();
  await expect(page).toHaveURL(/\/admin\/asisten-ai\/pemakaian$/);
  await expect(page.getByText("Belum ada pemakaian pada periode ini")).toBeVisible();
  await page.getByRole("button", { name: "Bulan ini" }).click();
  await expect(page).toHaveURL(/periode=month/);
  await expect(status.getByText("Aktif", { exact: true })).toBeVisible();

  // Hapus konfigurasi: kembali ke Belum dikonfigurasi.
  await page.getByRole("tab", { name: "Konfigurasi" }).click();
  await page.getByRole("button", { name: "Hapus konfigurasi" }).click();
  await page.getByRole("alertdialog").getByRole("button", { name: "Hapus konfigurasi" }).click();
  await expect(page.getByText("Konfigurasi AI dihapus")).toBeVisible();
  await expect(status.getByText("Belum dikonfigurasi")).toBeVisible();
  expect(await teacher.available()).toBe(false);
  await teacher.dispose();
});
