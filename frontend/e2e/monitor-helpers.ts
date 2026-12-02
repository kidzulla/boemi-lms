import { expect, request, test, type APIRequestContext, type Page } from "@playwright/test";

/**
 * Bantuan bersama spek mode pengawas (S11, S12): login API, room Aktif baru
 * lewat API, menambah room di pop-up, dan siswa yang mulai mengerjakan.
 */
export const PASSWORD = process.env.E2E_SEED_PASSWORD ?? "boemi-dev";
export const PROCTOR = process.env.E2E_PROCTOR_USERNAME ?? "pengawas.01";
export const TEACHER_A = "guru.mtk";
export const TEACHER_B = "guru.ipa";
export const CLASS = "8A";
export const suffix = Date.now().toString(36).slice(-5);

export async function apiAs(username: string): Promise<APIRequestContext> {
  const ctx = await request.newContext({
    baseURL: test.info().project.use.baseURL,
    ignoreHTTPSErrors: process.env.E2E_IGNORE_HTTPS_ERRORS === "1",
    extraHTTPHeaders: { "X-Requested-With": "XMLHttpRequest" },
  });
  const res = await ctx.post("/api/v1/auth/login", { data: { username, password: PASSWORD } });
  expect(res.ok(), `login ${username}`).toBeTruthy();
  return ctx;
}

/** Room Aktif baru untuk kelas `CLASS` dengan satu soal. */
export async function activeRoom(api: APIRequestContext, title: string) {
  const assignments = await (await api.get("/api/v1/teacher/assignments")).json();
  const item = assignments.items.find((a: { classes: { name: string }[] }) =>
    a.classes.some((c) => c.name === CLASS),
  );
  expect(item, `pengampu ${CLASS}`).toBeTruthy();
  const classId = item.classes.find((c: { name: string }) => c.name === CLASS).id;
  const created = await api.post("/api/v1/teacher/rooms", {
    data: {
      title,
      subject_id: item.subject.id,
      target_class_ids: [classId],
      duration_minutes: 30,
    },
  });
  expect(created.status()).toBe(201);
  const room = await created.json();
  const question = await api.post(`/api/v1/teacher/rooms/${room.id}/questions`, {
    data: {
      body: "2 + 2 = …",
      options: [
        { body: "4", is_correct: true },
        { body: "5", is_correct: false },
      ],
    },
  });
  expect(question.status()).toBe(201);
  expect((await api.post(`/api/v1/teacher/rooms/${room.id}/activate`)).ok()).toBeTruthy();
  return { id: room.id as string, code: room.code as string };
}

export async function addRoom(page: Page, code: string) {
  const dialog = page.getByRole("dialog", { name: "Tambah room" });
  await expect(dialog).toBeVisible();
  await dialog.getByLabel("Room ID").fill(code);
  await dialog.getByRole("button", { name: "Tambah" }).click();
  await expect(dialog).toBeHidden();
}

/** Siswa 8A pertama yang bisa mulai di room ini (attempt baru). */
export async function studentStarting(code: string) {
  for (let i = 1; i <= 30; i++) {
    const api = await apiAs(`siswa.8a.${String(i).padStart(2, "0")}`);
    const me = await (await api.get("/api/v1/me")).json();
    const start = await api.post(`/api/v1/student/rooms/${code}/attempt`);
    if (start.ok()) return { api, name: me.full_name as string, attempt: await start.json() };
  }
  throw new Error("tidak ada siswa 8A yang bisa mulai");
}
