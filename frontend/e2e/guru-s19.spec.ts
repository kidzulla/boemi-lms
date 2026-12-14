import {
  expect,
  request as playwrightRequest,
  test,
  type APIRequestContext,
  type Page,
} from "@playwright/test";

/**
 * Skenario demo S19 (ADR-22, docs/TRD.md 14) di viewport HP: super admin
 * menyambungkan provider tiruan, lalu guru membuat soal dengan AI dari editor
 * soal room Draf, meninjau draf, dan menyimpannya ke room.
 *
 * Butuh aplikasi dengan `APP_ENV=development` dan `AI_FAKE_PROVIDER=true`
 * (provider tiruan di dalam proses; hasilnya dipilih kata penanda di topik:
 * "sebagian", "tidak relevan", "lambat"). Tidak pernah memanggil API berbayar.
 * Dijalankan setelah login.spec membuat super admin.
 */
const ADMIN = {
  username: process.env.E2E_ADMIN_USERNAME ?? "admin",
  password: process.env.E2E_ADMIN_PASSWORD ?? "rahasia-kuat",
};
const MUTATE = { "x-requested-with": "e2e" };
const KEY = "kunci-tiruan-e2e-0123456789abcdef";
const TEACHER_PASSWORD = "guru-e2e-rahasia";

async function json<T>(response: { ok(): boolean; status(): number; json(): Promise<unknown> }) {
  expect(response.ok(), `status ${response.status()}`).toBeTruthy();
  return (await response.json()) as T;
}

/** Fitur AI aktif dengan provider tiruan, plus guru Matematika dengan satu room Draf kelas 8. */
async function prepare(baseURL: string) {
  const admin = await playwrightRequest.newContext({ baseURL, ignoreHTTPSErrors: true });
  await json(await admin.post("/api/v1/auth/login", { headers: MUTATE, data: ADMIN }));
  await json(
    await admin.post("/api/v1/admin/ai/test", {
      headers: MUTATE,
      data: { provider: "anthropic", api_key: KEY },
    }),
  );
  await json(
    await admin.put("/api/v1/admin/ai", {
      headers: MUTATE,
      data: {
        provider: "anthropic",
        model: "tiruan-pintar",
        api_key: KEY,
        daily_limit: 50,
        consent: true,
      },
    }),
  );
  const room = await teacherWithRoom(admin);
  await admin.dispose();
  return room;
}

async function teacherWithRoom(admin: APIRequestContext) {
  const tag = `${Date.now().toString(36)}${Math.floor(Math.random() * 1296).toString(36)}`;
  const subjects = await json<{ items: { id: string; name: string }[] }>(
    await admin.get("/api/v1/admin/subjects?per_page=100"),
  );
  const subject =
    subjects.items.find((s) => s.name === "Matematika") ??
    (await json<{ id: string }>(
      await admin.post("/api/v1/admin/subjects", { headers: MUTATE, data: { name: "Matematika" } }),
    ));
  const klass = await json<{ id: string }>(
    await admin.post("/api/v1/admin/classes", {
      headers: MUTATE,
      data: { name: `8-${tag}`.slice(0, 20), academic_year: "2026/2027" },
    }),
  );
  const username = `guru.s19.${tag}`;
  const teacher = await json<{ id: string }>(
    await admin.post("/api/v1/admin/teachers", {
      headers: MUTATE,
      data: { full_name: "Guru Uji S19", username, password: TEACHER_PASSWORD },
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
  return { username, subjectId: subject.id, classId: klass.id };
}

async function loginAndOpenRoom(
  page: Page,
  teacher: { username: string; subjectId: string; classId: string },
) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(teacher.username);
  await page.getByLabel("Password", { exact: true }).fill(TEACHER_PASSWORD);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/guru\/room$/);
  const room = await json<{ id: string }>(
    await page.request.post("/api/v1/teacher/rooms", {
      headers: MUTATE,
      data: {
        title: `Ulangan AI ${Date.now().toString(36)}`,
        subject_id: teacher.subjectId,
        duration_minutes: 30,
        target_class_ids: [teacher.classId],
      },
    }),
  );
  await page.goto(`/guru/room/${room.id}/soal`);
  return room.id;
}

async function submitForm(page: Page, topic: string, count: number) {
  await page.getByRole("button", { name: "Buat soal dengan AI" }).click();
  const form = page.getByRole("dialog", { name: "Buat soal dengan AI" });
  // Kelas 8 dan Matematika terisi dari kelas sasaran dan mapel room.
  await expect(form.getByText("Terisi dari kelas sasaran room")).toBeVisible();
  await expect(form.getByText("Terisi dari mata pelajaran room")).toBeVisible();
  await form.getByLabel("Bab atau subbab").fill(topic);
  await form.getByLabel("Jumlah soal").fill(String(count));
  await form.getByRole("button", { name: "Buat soal", exact: true }).click();
}

test.describe("guru membuat soal dengan AI", () => {
  // Satu guru dipakai bergantian: satu permintaan berjalan per guru (FR-93).
  test.describe.configure({ mode: "serial" });
  let teacher: Awaited<ReturnType<typeof prepare>>;

  test.beforeAll(async ({ baseURL }) => {
    teacher = await prepare(baseURL ?? "http://localhost:5173");
  });

  test("form → draf siap → tinjau (ubah, buang, terima semua) → simpan ke room", async ({
    page,
  }) => {
    await loginAndOpenRoom(page, teacher);
    await expect(page.getByText("Sisa 50 dari 50 hari ini")).toBeVisible();
    await submitForm(page, "Sistem persamaan linear dua variabel", 4);

    // Hasil tidak langsung pindah layar: kartu draf siap muncul di editor.
    const ready = page.getByRole("status").filter({ hasText: "4 draf soal siap ditinjau" });
    await expect(ready).toBeVisible({ timeout: 20_000 });
    await expect(
      page.getByText("Tinjau draf yang ada dulu sebelum membuat soal lagi."),
    ).toBeVisible();
    await expect(page.getByText("Soal (0 dari maks.")).toBeVisible();
    await ready.getByRole("button", { name: "Tinjau draf" }).click();

    await expect(page.getByRole("heading", { level: 1, name: "Tinjau draf soal" })).toBeVisible();
    await expect(page.getByText("0 diterima · 4 belum diputuskan · 0 dibuang")).toBeVisible();
    await expect(page.getByRole("button", { name: "Simpan ke room" })).toBeDisabled();

    // Buang draf 2, ubah draf 1 (teks dan kunci), lalu terima sisanya.
    const draft = (n: number) => page.getByRole("article", { name: `Draf ${n}` });
    await draft(2).getByRole("button", { name: "Buang" }).click();
    await draft(1).getByRole("button", { name: "Ubah" }).click();
    await draft(1).getByLabel("Teks soal").fill("Nilai x pada x + 2 = 5 adalah …");
    await draft(1).getByRole("radio", { name: "Jadikan kunci" }).first().check();
    await draft(1).getByRole("button", { name: "Pakai perubahan" }).click();
    await expect(draft(1).getByText("Diubah")).toBeVisible();
    await page.getByRole("button", { name: "Terima semua" }).click();
    await expect(page.getByText("3 diterima · 0 belum diputuskan · 1 dibuang")).toBeVisible();

    await page.getByRole("button", { name: "Simpan ke room · 3 soal" }).click();
    await expect(page.getByText("3 soal ditambahkan ke room.")).toBeVisible();
    await expect(page).toHaveURL(/\/soal\?soal=/);
    await expect(page.getByLabel("Teks soal")).toHaveValue("Nilai x pada x + 2 = 5 adalah …");
    await expect(page.getByText("Soal (3 dari maks.")).toBeVisible();
    // Jatah berkurang satu; soal tersimpan adalah soal biasa tanpa label AI.
    await expect(page.getByText("Sisa 49 dari 50 hari ini")).toBeVisible();
  });

  test("editor terkunci selama menunggu; Batalkan membukanya lagi tanpa memakai jatah", async ({
    page,
  }) => {
    await loginAndOpenRoom(page, teacher);
    const hint = page.getByText(/^Sisa \d+ dari 50 hari ini$/);
    const before = await hint.textContent();
    await submitForm(page, "Topik lambat tentang aljabar", 3);

    const waiting = page.getByRole("status").filter({ hasText: "Sedang membuat soal" });
    await expect(waiting).toBeVisible();
    await expect(page.getByText("Terkunci selama soal dibuat")).toBeVisible();
    await expect(page.getByRole("button", { name: "Buat soal dengan AI" })).toBeDisabled();
    await expect(page.getByRole("button", { name: "Ubah pengaturan" })).toBeDisabled();

    // Muat ulang: permintaan yang berjalan muncul lagi dari server.
    await page.reload();
    await expect(page.getByText(/kamu mulai sebelumnya masih berjalan/)).toBeVisible();

    await page.getByRole("button", { name: "Batalkan" }).click();
    await expect(
      page.getByText("Pembuatan soal dibatalkan. Jatah hari ini tidak berkurang."),
    ).toBeVisible();
    await expect(page.getByText(before ?? "")).toBeVisible();
    await expect(page.getByRole("button", { name: "Buat soal dengan AI" })).toBeEnabled();
  });

  test("Sebagian relevan meminta keputusan; Tidak relevan kembali ke form dengan isian lama", async ({
    page,
  }) => {
    await loginAndOpenRoom(page, teacher);
    await submitForm(page, "Materi sebagian dari kelas lain", 3);
    const warning = page.getByRole("alertdialog", { name: "Periksa topik dulu" });
    await expect(warning).toContainText("hanya sebagian sesuai dengan Matematika kelas 8");
    await warning.getByRole("button", { name: "Ubah topik" }).click();

    // Form terbuka lagi dengan isian lama; topik diganti menjadi yang tidak relevan.
    const form = page.getByRole("dialog", { name: "Buat soal dengan AI" });
    await expect(form.getByLabel("Bab atau subbab")).toHaveValue("Materi sebagian dari kelas lain");
    await form.getByLabel("Bab atau subbab").fill("Topik tidak relevan untuk mapel ini");
    await form.getByRole("button", { name: "Buat soal", exact: true }).click();

    await expect(form.getByRole("alert")).toContainText(
      "Topik ini tidak sesuai dengan Matematika kelas 8.",
      { timeout: 20_000 },
    );
    await expect(form.getByLabel("Bab atau subbab")).toHaveValue(
      "Topik tidak relevan untuk mapel ini",
    );
    // Saran topik mengisi Bab atau subbab.
    await form
      .getByRole("button", { name: /^Pakai saran:/ })
      .first()
      .click();
    await expect(form.getByLabel("Bab atau subbab")).toHaveValue("Topik contoh pertama");
  });

  test("saran di peringatan Sebagian relevan membuka form dengan topik saran itu", async ({
    page,
  }) => {
    await loginAndOpenRoom(page, teacher);
    const hint = page.getByText(/^Sisa \d+ dari 50 hari ini$/);
    const before = await hint.textContent();
    await submitForm(page, "Materi sebagian dari kelas lain", 3);
    const warning = page.getByRole("alertdialog", { name: "Periksa topik dulu" });
    await warning.getByRole("button", { name: "Pakai saran: Topik contoh kedua" }).click();

    // Permintaan dibatalkan dan form terbuka lagi: topik diganti saran, isian lain tetap.
    const form = page.getByRole("dialog", { name: "Buat soal dengan AI" });
    await expect(form.getByLabel("Bab atau subbab")).toHaveValue("Topik contoh kedua");
    await expect(form.getByLabel("Jumlah soal")).toHaveValue("3");
    await expect(warning).toBeHidden();

    // Jatah tidak berkurang, dan editor tidak tertinggal terkunci.
    await form.getByRole("button", { name: "Batal" }).click();
    await expect(page.getByText(before ?? "")).toBeVisible();
    await expect(page.getByRole("button", { name: "Buat soal dengan AI" })).toBeEnabled();
  });
});
