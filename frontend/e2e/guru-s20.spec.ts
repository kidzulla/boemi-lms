import { readFile } from "node:fs/promises";

import {
  expect,
  request as playwrightRequest,
  test,
  type APIRequestContext,
  type Page,
} from "@playwright/test";

/**
 * Skenario demo S20 (ADR-26, docs/TRD.md 6.16) di viewport HP: gambar pada
 * draf soal AI. Sakelarnya dua tingkat: selama super admin belum mengizinkan,
 * form guru tidak menawarkan gambar; setelah diizinkan, guru mencentang
 * "Sertakan gambar bila perlu", meninjau draf bergambar, menghapus satu
 * gambar, dan menyimpan ke room.
 *
 * Butuh aplikasi dengan `APP_ENV=development` dan `AI_FAKE_PROVIDER=true`
 * (provider tiruan menggambar setiap soal bernomor ganjil). Tidak pernah
 * memanggil API berbayar. Dijalankan setelah login.spec membuat super admin.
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

async function adminContext(baseURL: string) {
  const admin = await playwrightRequest.newContext({ baseURL, ignoreHTTPSErrors: true });
  await json(await admin.post("/api/v1/auth/login", { headers: MUTATE, data: ADMIN }));
  return admin;
}

/** Sambungkan provider tiruan dan atur izin gambar soal. */
async function configureAi(admin: APIRequestContext, figuresEnabled: boolean) {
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
        figures_enabled: figuresEnabled,
      },
    }),
  );
}

/** Guru Matematika dengan satu kelas 8 yang diampunya. */
async function createTeacher(admin: APIRequestContext) {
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
  const username = `guru.s20.${tag}`;
  const teacher = await json<{ id: string }>(
    await admin.post("/api/v1/admin/teachers", {
      headers: MUTATE,
      data: { full_name: "Guru Uji S20", username, password: TEACHER_PASSWORD },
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

type Teacher = Awaited<ReturnType<typeof createTeacher>>;

async function loginAndOpenRoom(page: Page, teacher: Teacher) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(teacher.username);
  await page.getByLabel("Password", { exact: true }).fill(TEACHER_PASSWORD);
  await page.getByRole("button", { name: "Masuk" }).click();
  await expect(page).toHaveURL(/\/guru\/room$/);
  const room = await json<{ id: string }>(
    await page.request.post("/api/v1/teacher/rooms", {
      headers: MUTATE,
      data: {
        title: `Ulangan bergambar ${Date.now().toString(36)}`,
        subject_id: teacher.subjectId,
        duration_minutes: 30,
        target_class_ids: [teacher.classId],
      },
    }),
  );
  await page.goto(`/guru/room/${room.id}/soal`);
  return room.id;
}

async function openForm(page: Page) {
  await page.getByRole("button", { name: "Buat soal dengan AI" }).click();
  const form = page.getByRole("dialog", { name: "Buat soal dengan AI" });
  await expect(form.getByText("Terisi dari mata pelajaran room")).toBeVisible();
  return form;
}

test.describe("gambar pada draf soal AI", () => {
  // Izin gambar adalah pengaturan seinstalasi, jadi kedua tes berurutan.
  test.describe.configure({ mode: "serial" });
  let base: string;
  let teacher: Teacher;

  test.beforeAll(async ({ baseURL }) => {
    base = baseURL ?? "http://localhost:5173";
    const admin = await adminContext(base);
    await configureAi(admin, false);
    teacher = await createTeacher(admin);
    await admin.dispose();
  });

  test.afterAll(async () => {
    // Kembali ke bawaan supaya spec lain tidak terpengaruh.
    const admin = await adminContext(base);
    await configureAi(admin, false);
    await admin.dispose();
  });

  test("selama super admin belum mengizinkan, form tidak menawarkan gambar", async ({ page }) => {
    const roomId = await loginAndOpenRoom(page, teacher);
    const form = await openForm(page);
    await expect(form.getByLabel("Bab atau subbab")).toBeVisible();
    await expect(form.getByLabel("Sertakan gambar bila perlu")).toHaveCount(0);

    // Server juga menolak permintaan bergambar yang dikirim langsung.
    const refused = await page.request.post(`/api/v1/teacher/rooms/${roomId}/ai-generations`, {
      headers: MUTATE,
      data: {
        level: "smp",
        grade: 8,
        difficulty: "medium",
        subject: "Matematika",
        topic: "Segitiga dan sudut",
        option_count: 4,
        question_count: 2,
        include_figures: true,
      },
    });
    expect(refused.status()).toBe(422);
  });

  test("diizinkan → draf bergambar → hapus satu gambar → simpan ke room", async ({ page }) => {
    const admin = await adminContext(base);
    await configureAi(admin, true);
    await admin.dispose();

    const roomId = await loginAndOpenRoom(page, teacher);
    const form = await openForm(page);
    const figures = form.getByLabel("Sertakan gambar bila perlu");
    // Mati secara bawaan walau sekolah mengizinkan.
    await expect(figures).not.toBeChecked();
    await figures.check();
    await form.getByLabel("Bab atau subbab").fill("Segitiga dan sudut");
    await form.getByLabel("Jumlah soal").fill("4");
    await form.getByRole("button", { name: "Buat soal", exact: true }).click();

    const ready = page.getByRole("status").filter({ hasText: "4 draf soal siap ditinjau" });
    await expect(ready).toBeVisible({ timeout: 30_000 });
    await ready.getByRole("button", { name: "Tinjau draf" }).click();
    await expect(page.getByRole("heading", { level: 1, name: "Tinjau draf soal" })).toBeVisible();

    // Provider tiruan menggambar soal 1 dan 3; soal 2 dan 4 tanpa gambar.
    const draft = (n: number) => page.getByRole("article", { name: `Draf ${n}` });
    for (const n of [1, 3]) {
      const image = draft(n).getByRole("img", { name: `Gambar draf ${n}` });
      await expect(image).toBeVisible();
      // Benar-benar termuat, dan yang sampai ke browser WebP hasil raster, bukan SVG.
      await expect
        .poll(() => image.evaluate((el: HTMLImageElement) => el.complete && el.naturalWidth))
        .toBeGreaterThan(0);
      const src = await image.getAttribute("src");
      const fetched = await page.request.get(src ?? "");
      expect(fetched.headers()["content-type"]).toContain("image/webp");
      await expect(
        draft(n).getByText("Periksa gambarnya: ukuran, sudut, dan label bisa keliru."),
      ).toBeVisible();
    }
    for (const n of [2, 4]) {
      await expect(draft(n).getByRole("img")).toHaveCount(0);
    }
    // Pilihan jawaban tidak pernah bergambar: satu gambar per draf bergambar.
    await expect(draft(1).getByRole("img")).toHaveCount(1);

    // Guru menghapus gambar draf 3: soalnya tetap, gambarnya tidak ikut disimpan.
    await draft(3).getByRole("button", { name: "Hapus gambar" }).click();
    await expect(draft(3).getByRole("img")).toHaveCount(0);

    await page.getByRole("button", { name: "Terima semua" }).click();
    await page.getByRole("button", { name: "Simpan ke room · 4 soal" }).click();
    await expect(page.getByText("4 soal ditambahkan ke room.")).toBeVisible();
    await expect(page.getByText("Soal (4 dari maks.")).toBeVisible();

    // Yang tersimpan: hanya soal pertama yang bergambar, dan gambarnya bisa diambil.
    const saved = await json<{ items: { image_url?: string | null }[] }>(
      await page.request.get(`/api/v1/teacher/rooms/${roomId}/questions`),
    );
    expect(saved.items.map((q) => Boolean(q.image_url))).toEqual([true, false, false, false]);
    const stored = await page.request.get(saved.items[0]?.image_url ?? "");
    expect(stored.ok()).toBeTruthy();
    expect(stored.headers()["content-type"]).toContain("image/webp");

    // Gambar dari AI ikut ke naskah cetak (S21): PDF hasil ekspor memuat satu gambar.
    await page.getByRole("button", { name: "Ekspor soal" }).click();
    const pending = page.waitForEvent("download");
    await page
      .getByRole("dialog", { name: "Ekspor soal" })
      .getByRole("button", { name: "Ekspor" })
      .click();
    const download = await pending;
    expect(download.suggestedFilename()).toMatch(/\.pdf$/);
    const pdf = (await readFile(await download.path())).toString("latin1");
    expect(pdf.startsWith("%PDF-")).toBeTruthy();
    expect(pdf.match(/\/Subtype\s*\/Image/g) ?? []).toHaveLength(1);
  });
});
