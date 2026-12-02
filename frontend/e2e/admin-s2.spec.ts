import { expect, test, type Page } from "@playwright/test";

/**
 * Skenario demo S2 (docs/TRD.md 14) di viewport HP: super admin membuat kelas
 * 7A, mapel Matematika, satu guru pengampu, dan 3 siswa, lalu guru dan siswa
 * itu bisa login. Butuh backend hidup yang sudah melewati setup dengan akun
 * super admin `E2E_ADMIN_USERNAME`/`E2E_ADMIN_PASSWORD` (default admin /
 * rahasia-kuat, sama seperti login.spec.ts) dan database tanpa data S2.
 */
const ADMIN = {
  username: process.env.E2E_ADMIN_USERNAME ?? "admin",
  password: process.env.E2E_ADMIN_PASSWORD ?? "rahasia-kuat",
};
const TEACHER = { name: "Budi Santoso", username: "budi.santoso", password: "guru-7a-2026" };
const STUDENTS = [
  { name: "Adinda Putri", nisn: "0051234567", username: "adinda.putri", password: "siswa7a2026" },
  { name: "Bayu Pratama", nisn: "0051234568", username: "bayu.pratama", password: "siswa7a2026" },
  { name: "Citra Lestari", nisn: "0051234569", username: "citra.lestari", password: "siswa7a2026" },
];

async function login(page: Page, username: string, password: string) {
  await page.goto("/login");
  await page.getByLabel("Username").fill(username);
  await page.getByLabel("Password", { exact: true }).fill(password);
  await page.getByRole("button", { name: "Masuk" }).click();
}

async function logout(page: Page) {
  // Di HP menu sidebar terlipat di balik tombol "Buka menu".
  const menuButton = page.getByRole("button", { name: "Buka menu" });
  // Tunggu header selesai dirender: di HP ada "Buka menu", di layar lebar
  // tombol Keluar di menu samping langsung tampil (isVisible() tidak menunggu).
  await expect(menuButton.or(page.getByRole("button", { name: "Keluar" }))).toBeVisible();
  if (await menuButton.isVisible()) await menuButton.click();
  await page.getByRole("button", { name: "Keluar" }).click();
  await expect(page).toHaveURL(/\/login$/);
}

async function openAdminPage(page: Page, label: string, pathPattern: RegExp) {
  const menuButton = page.getByRole("button", { name: "Buka menu" });
  // Tunggu header selesai dirender: di HP ada "Buka menu", di layar lebar
  // tombol Keluar di menu samping langsung tampil (isVisible() tidak menunggu).
  await expect(menuButton.or(page.getByRole("button", { name: "Keluar" }))).toBeVisible();
  if (await menuButton.isVisible()) await menuButton.click();
  await page.getByRole("link", { name: label, exact: true }).click();
  await expect(page).toHaveURL(pathPattern);
}

test.describe.serial("S2: super admin menyiapkan sekolah", () => {
  test("login super admin dan buat kelas, mapel, guru, pengampu, siswa", async ({ page }) => {
    await login(page, ADMIN.username, ADMIN.password);
    await expect(page).toHaveURL(/\/admin$/);
    await expect(page.getByRole("heading", { name: "Dashboard" })).toBeVisible();
    await expect(page.getByText("Persiapan sekolah")).toBeVisible();

    // Kelas 7A
    await openAdminPage(page, "Kelas", /\/admin\/kelas$/);
    await page.getByLabel("Nama kelas baru").fill("7A");
    await page.getByRole("button", { name: "Tambah kelas" }).click();
    await expect(page.getByText("Kelas 7A ditambahkan").first()).toBeVisible();
    await expect(page.getByRole("cell", { name: "7A", exact: true })).toBeVisible();
    await expect(page.getByText("Berikutnya: guru pengampu 7A")).toBeVisible();

    // Mapel Matematika
    await openAdminPage(page, "Mata pelajaran", /\/admin\/mapel$/);
    await page.getByLabel("Nama mata pelajaran baru").fill("Matematika");
    await page.getByRole("button", { name: "Tambah mata pelajaran" }).click();
    await expect(page.getByText("Matematika ditambahkan").first()).toBeVisible();
    await expect(page.getByRole("cell", { name: "Matematika", exact: true })).toBeVisible();

    // Guru
    await openAdminPage(page, "Guru", /\/admin\/guru$/);
    await page.getByRole("button", { name: "Tambah guru" }).first().click();
    const teacherDialog = page.getByRole("dialog", { name: "Tambah guru" });
    await teacherDialog.getByLabel("Nama lengkap").fill(TEACHER.name);
    await expect(teacherDialog.getByLabel("Username")).toHaveValue(TEACHER.username);
    await teacherDialog.getByLabel("Password", { exact: true }).fill(TEACHER.password);
    await teacherDialog.getByRole("button", { name: "Simpan guru" }).click();

    const created = page.getByRole("dialog", { name: "Akun guru dibuat" });
    await expect(created).toBeVisible();
    await expect(
      created.getByText(`Sampaikan data login ini langsung ke ${TEACHER.name}.`),
    ).toBeVisible();
    await expect(created.getByText(TEACHER.password)).toBeVisible();
    await created.getByRole("button", { name: "Atur pengampu" }).click();
    await expect(page).toHaveURL(/\/admin\/pengampu$/);

    // Pengampu Matematika / 7A
    await expect(page.getByRole("button", { name: /Matematika/ })).toHaveAttribute(
      "aria-pressed",
      "true",
    );
    await page.getByRole("combobox", { name: "Guru Matematika kelas 7A" }).click();
    await page.getByRole("option", { name: TEACHER.name }).click();
    await expect(page.getByText("Terisi")).toBeVisible();
    await page.getByRole("button", { name: "Simpan pengampu" }).click();
    await expect(page.getByText("Pengampu Matematika disimpan").first()).toBeVisible();

    // 3 siswa di 7A
    await openAdminPage(page, "Siswa", /\/admin\/siswa/);
    await page.getByRole("button", { name: "Tambah siswa" }).first().click();
    for (const [i, s] of STUDENTS.entries()) {
      const dialog = page.getByRole("dialog", { name: "Tambah siswa" });
      await expect(dialog).toBeVisible();
      await dialog.getByLabel("Nama lengkap").fill(s.name);
      await dialog.getByLabel("NISN").fill(s.nisn);
      await expect(dialog.getByRole("combobox", { name: "Kelas" })).toHaveText(/7A/);
      await expect(dialog.getByLabel("Username")).toHaveValue(s.username);
      await dialog.getByLabel("Password", { exact: true }).fill(s.password);
      await dialog.getByRole("button", { name: "Simpan siswa" }).click();

      const done = page.getByRole("dialog", { name: "Akun siswa dibuat" });
      await expect(done).toBeVisible();
      await expect(
        done.getByText(`Sampaikan data login ini ke ${s.name} atau wali kelas 7A.`),
      ).toBeVisible();
      if (i < STUDENTS.length - 1) {
        await done.getByRole("button", { name: "Tambah siswa lain di 7A" }).click();
      } else {
        await done.getByRole("button", { name: "Selesai" }).click();
      }
    }
    await expect(page.getByText("Menampilkan 3 dari 3 siswa aktif di 7A")).toBeVisible();

    // Dashboard: angka ikut berubah. Profil & tampilan belum diubah di skenario
    // ini (hanya nama dari wizard), jadi langkah itu tetap belum selesai.
    await openAdminPage(page, "Dashboard", /\/admin$/);
    await expect(page.getByText("4 dari 5 selesai")).toBeVisible();
    await logout(page);
  });

  test("guru dan siswa yang dibuat bisa login", async ({ page }) => {
    await login(page, TEACHER.username, TEACHER.password);
    await expect(page).toHaveURL(/\/guru\/room$/);
    await logout(page);

    const student = STUDENTS[0];
    await login(page, student.username, student.password);
    await expect(page).toHaveURL(/\/siswa$/);
    await logout(page);
  });
});
