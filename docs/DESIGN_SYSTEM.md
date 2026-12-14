# Design System — Boemi LMS

Sumber kebenaran tampilan untuk frontend. Diturunkan dari `docs/TRD.md` bagian 13 (termasuk 13.3 theming) dan 17; kalau ada perbedaan, perbarui keduanya dalam PR yang sama.

- Token: [`docs/design-system/tokens.css`](design-system/tokens.css) → di S0 disalin ke `frontend/src/styles/tokens.css` dan di-import sekali di entry CSS.
- Komponen: `frontend/src/components/ui/` (basis shadcn/ui, distilisasi ulang dengan token).
- Katalog visual: Storybook, satu story per state komponen.
- Belum ada mockup Figma. Tata letak mengikuti dokumen ini.
- **White-label:** setiap instalasi tampil dengan identitas sekolah pembeli (nama, logo, warna utama, latar login) yang diatur super admin saat runtime. Nilai `--color-primary-*` di `tokens.css` hanya default sebelum setup selesai. Lihat bagian 3.

## 1. Prinsip

1. **HP siswa dulu.** Layar siswa dirancang di lebar 360 px lalu melebar; layar guru dan super admin dirancang untuk desktop (≥ 1280 px) tapi tetap bisa dipakai di HP.
2. **Tenang saat ujian.** Halaman mengerjakan hanya berisi yang dibutuhkan untuk menjawab: soal, opsi, waktu, status simpan. Tanpa menu, tanpa animasi dekoratif.
3. **Status selalu terlihat.** Siswa selalu tahu sisa waktu dan apakah jawabannya sudah tersimpan; guru selalu tahu status room.
4. **Identitas sekolah, bukan identitas produk.** Nama, logo, dan warna di layar guru/siswa selalu milik sekolah; nama produk hanya muncul kecil di footer ("Didukung Boemi LMS vX.Y") dan di wizard setup.
5. **Token, bukan nilai mentah.** Komponen hanya memakai token. Hex, px acak, atau font lain di komponen = ditolak saat review/lint.

## 2. Token

Isi lengkap ada di `tokens.css` (Tailwind CSS v4, blok `@theme`). Ringkasan:

| Kelompok | Token | Catatan |
| --- | --- | --- |
| Warna merek | `--color-primary-50/100/500/600/700` | Placeholder biru; `600` untuk tombol utama, `700` hover |
| Netral | `--color-neutral-0/50/100/300/500/700/900` | Teks utama `900`, teks sekunder `500`, garis `300` |
| Semantik | `--color-success-*`, `--color-warning-*`, `--color-danger-*` (50 & 600) | `50` latar, `600` teks/ikon |
| Alias peran | `--color-surface`, `--color-surface-muted`, `--color-border`, `--color-text`, `--color-text-muted` | Dipakai komponen, bukan warna mentah |
| Tipografi | `--font-sans` (Plus Jakarta Sans), `--text-xs` s.d. `--text-2xl` | Teks soal & opsi minimal `--text-base` (16 px) |
| Spacing | `--spacing: 0.25rem` | Skala 4 px (`p-2` = 8 px, `p-4` = 16 px) |
| Radius | `--radius-sm` 6 px, `--radius-md` 10 px, `--radius-lg` 16 px | Kartu & dialog `lg`, input & tombol `md` |
| Bayangan | `--shadow-card` | Satu-satunya bayangan; dialog boleh memakai yang sama |

**Pemetaan status ke warna** (dipakai `StatusBadge`):

| Status | Warna |
| --- | --- |
| Draf, Belum mulai, Tidak mengerjakan | neutral |
| Aktif, Sedang mengerjakan | primary |
| Ditutup, Sudah mengirim, Nilai tersedia | success |
| Menunggu hasil, sisa waktu < 5 menit | warning |
| Gagal simpan, sisa waktu < 1 menit, pelanggaran fokus | danger |

## 3. Theming per sekolah (white-label)

Sumber data: `GET /public/branding` → `{ name, logo_url, favicon_url, primary_color, login_bg_url, login_welcome_text, app_version }`.

1. `BrandingProvider` memanggil endpoint itu sebelum merender layout; selama menunggu, tampil skeleton netral (tanpa warna merek, tanpa logo produk).
2. Dari `primary_color` dibangkitkan palet `--color-primary-50/100/500/600/700` di ruang warna OKLCH (library `culori`); warna sekolah = `primary-600`. Palet ditulis ke `document.documentElement.style`.
3. `document.title` = "{halaman} · {nama sekolah}", favicon dari `favicon_url`.
4. Respons disimpan di `localStorage` (kunci `boemi.branding`) agar kunjungan berikutnya langsung berwarna sekolah, lalu diperbarui di latar.
5. Warna netral dan semantik (success, warning, danger) **tidak** ikut diubah supaya status ujian tetap konsisten.
6. Logo opsional. Tanpa logo: tampilkan inisial nama sekolah di lingkaran `primary-600`. Nama panjang dipotong satu baris dengan tooltip.

**Halaman login berbranding:** logo + nama sekolah di atas form; jika ada `login_bg_url`, gambar memenuhi panel kiri (desktop) atau jadi latar redup di belakang kartu form (HP); `login_welcome_text` (maks 280 karakter) di bawah nama sekolah.

**Form Profil & Tampilan Sekolah** (`/admin/profil-sekolah`): pemilih warna `BrandColorField` (gradasi, slider rona, input hex, warna populer, skala 50–900; rasio kontras tidak ditampilkan ke pengguna), pratinjau langsung (tombol utama, badge Aktif, header, halaman login mini), dan pesan error `COLOR_CONTRAST_TOO_LOW` di bawah pemilih jika teks putih di atas warna itu < 4,5:1.

## 4. Aksesibilitas & aturan wajib

- Kontras teks minimal WCAG AA (4,5:1); cek ulang saat warna merek final masuk.
- Fokus keyboard selalu terlihat (ring `primary-500`, 2 px).
- Area sentuh minimal 48 × 48 px di halaman ujian, 40 × 40 px di tempat lain.
- Status tidak boleh hanya dibedakan warna: selalu ada teks atau ikon.
- `CountdownTimer` dan `SaveIndicator` memakai `aria-live="polite"`; peringatan < 1 menit dan pelanggaran fokus memakai `aria-live="assertive"`.
- Semua teks UI dalam Bahasa Indonesia; nama kode dan komponen dalam bahasa Inggris.

## 5. Daftar komponen

Basis: shadcn/ui (komponen Radix + Tailwind yang disalin ke repo, bisa diubah bebas), distilisasi ulang dengan token di atas. Setiap komponen punya story di Storybook yang menampilkan semua state-nya.

| Komponen | Dipakai di | State / varian wajib |
| --- | --- | --- |
| `Button` | Semua | primary, secondary, ghost, danger; loading, disabled |
| `TextField`, `Select`, `DateTimeField`, `NumberField` | Form room, akun | default, error + pesan, disabled |
| `DataTable` | Daftar room, rekap, akun | urut kolom, filter, kosong, memuat, paginasi (`Pagination`), satu kolom aksi (`RowActionMenu`); lebar kolom tetap (`table-fixed` + `width` per kolom), lihat 5.1 |
| `StatusBadge` | Room, progres, riwayat | Draf / Aktif / Ditutup; Belum mulai / Sedang mengerjakan / Sudah mengirim; Menunggu hasil / Nilai tersedia / Tidak mengerjakan |
| `StatCard` | Dashboard super admin, rekap | angka, label, memuat |
| `ConfirmDialog` | Kirim jawaban, aktifkan/tutup room, reset password | default, destruktif, memproses |
| `Toast` | Semua | sukses, gagal, info |
| `CopyField` | Room ID & link | tersalin |
| `ImageUploader` | Soal & opsi, logo, latar login | kosong, mengompres di browser, mengunggah (progres), gagal (format/ukuran), terisi + hapus |
| `QuestionEditor` | Guru tulis soal | 2–5 opsi, tandai kunci, urutkan (drag + tombol naik/turun), terkunci |
| `ExamOptionCard` | Siswa mengerjakan | belum dipilih, dipilih, menyimpan, gagal simpan |
| `QuestionNavigator` | Siswa mengerjakan | dijawab, belum, soal aktif |
| `CountdownTimer` | Siswa mengerjakan | normal, < 5 menit (warning), habis |
| `SaveIndicator` | Siswa mengerjakan | Menyimpan…, Tersimpan, Gagal + coba lagi |
| `FocusWarning` | Siswa mengerjakan | peringatan pelanggaran pertama; S15: peringatan biasa dengan hitungan "{n} dari {batas}", peringatan terakhir (warna danger), pemberitahuan amnesti lewat `Toast` info |
| `NumberField` varian stepper (S15) | Form room: Batas pelanggaran fokus | tombol − dan + (tinggi `h-10` seperti field lain, `aria-label` "Kurangi" / "Tambah") mengapit angka; di batas bawah/atas tombolnya disabled; error; disabled. Dipilih daripada slider: 9 nilai diskret lebih presisi di layar sentuh dan angkanya selalu terbaca |
| `AmnestyDialog` (S15) | Tab Progres | pola `ConfirmDialog`: isi reset (siswa masih mengerjakan), isi buka kembali (menyebut sisa waktu), memproses, ditolak (`AMNESTY_NOT_ALLOWED`) |
| `RaiseFocusLimitDialog` (S15) | Halaman room Aktif | `NumberField` stepper dengan batas bawah = nilai sekarang; tidak berubah (tombol simpan disabled), memproses, sudah maksimum |
| `StatusBadge` (tambahan S15) | Dashboard pengawas | kind baru "Kesempatan terakhir" (warna `danger`, ikon segitiga) untuk room dengan batas di atas 2; barisnya berlatar `danger-50`, di atas baris Perlu ditegur (`warning-50`). Room dengan batas bawaan 2 tetap memakai Perlu ditegur |
| `EmptyState` | Daftar kosong | dengan / tanpa aksi |
| `AppShell` | Per peran | sidebar (desktop), menu bawah (HP siswa) |
| `TeacherShell` / `TeacherTopBar` | Area guru | bar atas (logo/inisial + nama sekolah + "Kuis & Ujian"; nama guru, "Guru {mapel}", avatar inisial, Keluar), menu samping Daftar Room / Buat Room (desktop), menu bawah Room / Buat Room / Keluar (HP) |
| `ClassMultiSelect` | Form room | kosong, terpilih (chip), terbuka + cari, tidak ditemukan, belum ada kelas, error, disabled |
| `DateRangePicker` | Form room | kosong, terisi, terbuka (satu hari / beda hari), jam tutup sebelum jam mulai, error server, disabled |
| `ImageUploadSheet` | Tulis Soal | pilih (desktop: seret; HP: bottom sheet galeri/kamera), mengecilkan, mengunggah, ditolak, terunggah + ukuran sebelum → sesudah |
| `RoomShareCard`, `RoomDetailCard` | Room Aktif | default, Room ID tersalin, link tersalin, tanpa kelas sasaran |
| `ActivateRoomDialog`, `CloseRoomDialog` | Tulis Soal, Pratinjau, Room Aktif | default, memproses, ada soal tanpa kunci / tanpa siswa berjalan |
| `ExportQuestionsDialog` + `ExportQuestionsControl` (S21) | Tulis Soal | default (PDF, 1 kolom, kunci ikut), Word dipilih, 2 kolom, tanpa kunci, ada soal tanpa kunci (info), PDF tidak tersedia karena aksara (peringatan + nomor soal, Word terpilih), menyiapkan file (tombol memproses, pilihan terkunci), gagal (banner error + coba lagi), room tanpa soal (tombol pembuka nonaktif + alasan) |
| `BrandingProvider` | Root aplikasi | memuat, siap, gagal (pakai cache atau default) |
| `SchoolLogo` | Header, login, setup | logo, fallback inisial, memuat |
| `BrandColorField` | Profil & Tampilan Sekolah | color picker: area gradasi + slider rona + input hex + 8 warna populer + skala 50–900 dari warna terpilih (tingkat < 4,5:1 dicoret dan disabled); valid + pratinjau, kontras kurang (error) |
| `PasswordField` | Setup, tambah/reset akun | tersembunyi + ikon mata (Tampilkan password), terlihat + ikon mata dicoret (Sembunyikan password), error |
| `Pagination` | Bawah `DataTable` | teks cakupan ("Menampilkan 6 dari 42 guru aktif") + dua tombol ikon panah; disabled di ujung |
| `RowActionMenu` | Kolom aksi `DataTable` | tertutup, terbuka ke bawah, terbuka ke atas (2 baris terbawah), item berbahaya |
| `AccountCreatedDialog` | Tambah guru/siswa/pengawas | data login sekali tampil + Salin data login (tersalin), dua aksi lanjut sama lebar; pengawas: baris Peran, Tambah pengawas lain / Selesai |
| `SetupWizard` | `/setup` | langkah 1–3, token salah, berhasil |
| `ProctorTopBar` | `/pengawas` | pola `TeacherTopBar`: logo/inisial + nama sekolah + "Mode pengawas"; nama pengawas + "Pengawas", avatar, Keluar. Guru di `/guru/pengawas` memakai `TeacherShell` dengan menu "Mode pengawas" aktif |
| `MonitorRoomList` | Dashboard pengawas | kartu seragam (grid min 300 px): Room ID, nama room (1 baris + tooltip), "{n} siswa sudah masuk", tombol × ; tanda "Room milikmu" (guru); tanda Ditutup; HP: daftar bisa dilipat |
| `AddRoomDialog` | Dashboard pengawas | pola `Dialog` + `RoomCodeForm`: kosong, mengetik, Room tidak tersedia; terbuka otomatis saat belum ada room; HP: bottom sheet |
| `RemoveRoomDialog` | Dashboard pengawas | konfirmasi "Berhenti mengawasi room ini?" dengan tombol danger |
| `MonitorTable` | Dashboard pengawas (desktop) | pola `DataTable`; header Kelas/Room ID/Ujian/Status punya popover filter (cari + centang ganda + jumlah); kosong, tidak cocok filter, baris Perlu ditegur (latar `warning-50`), nama ujian 2 baris + tooltip |
| `MonitorFilterSheet` | Dashboard pengawas (HP) | bottom sheet berisi 4 dropdown (pola `ClassMultiSelect`): tertutup, terbuka + cari, ada pilihan; tombol Hapus filter / Tampilkan {n} siswa |
| `MonitorParticipantCard` | Dashboard pengawas (HP) | pola kartu HP `ProgressTable`: per status, Perlu ditegur, sisa < 5 menit, keluar halaman |
| `LiveStatusBadge` | Dashboard pengawas | Langsung (success), Menyambung ulang… (warning), Diperbarui tiap 10 detik (neutral) |
| `AlertSoundToggle` | Dashboard pengawas | Bunyi menyala / Bunyi mati (`aria-pressed`); HP: tombol ikon di bar atas |
| `StatusBadge` (tambahan) | Dashboard pengawas | kind baru "Perlu ditegur" (warna `warning`, ikon segitiga) |
| `StatusBadge` (tambahan S16) | Asisten AI | kind baru "Belum dikonfigurasi" (netral, ikon lingkaran putus-putus) dan "Bermasalah" (warna `warning`); Aktif dan Nonaktif memakai kind yang ada |
| `AiTabs` (S16) | Asisten AI | pola `RoomTabs`: tab = route (Konfigurasi, Pemakaian), terpilih / tidak, navigasi panah |
| `Toast` (tambahan) | Dashboard pengawas | varian `warning` untuk "{nama} perlu ditegur" |

### 5.1 Pola layar admin (super admin & guru)

- **Tombol ikon untuk aksi yang sudah jelas dari ikonnya.** `Pagination` hanya panah kiri/kanan (`aria-label` "Halaman sebelumnya" / "Halaman berikutnya"), jumlah data tetap dalam kata. `PasswordField` memakai ikon mata di dalam field, bukan tombol berlabel. Setiap tombol ikon wajib punya `aria-label`.
- **Lebar kolom tabel tetap.** Semua tabel memakai `table-fixed`: tiap kolom ringkas (status, angka, kelas, waktu, aksi) diberi lebar dari skala spacing (`w-24`, `w-44`, …) lewat `<colgroup>`, dan satu kolom utama (nama) mengisi sisanya. Lebar tidak pernah dihitung dari isi baris, jadi tabel tidak bergeser saat difilter, diurutkan, berganti halaman, atau memuat. Isi yang lebih panjang dari kolomnya membungkus ke baris berikut; tabel punya lebar minimum (`min-w-*`) dan digeser mendatar di layar sempit. Tabel baru wajib mengikuti pola ini.
- **Satu kolom aksi per tabel.** Aksi baris (Ubah, Reset password, Arsipkan, Pulihkan, Nonaktifkan, Hapus) ada di `RowActionMenu` (ikon titik tiga) di kolom terakhir. Aksi berbahaya di bawah pemisah, warna danger, tetap lewat `ConfirmDialog`. Esc / klik di luar menutup menu. Pengecualian: tabel dengan tepat satu aksi yang dipakai saat ujian berjalan (Amnesti di tab Progres, S15) menampilkan tombol langsung di kolom Aksi.
- **Dua pilihan setara sama lebar.** Dialog dengan dua langkah lanjut (mis. "Selesai" + "Tambah siswa lain di 7A") membagi lebar tombol sama rata. `ConfirmDialog` (Batal + aksi) tetap rata kanan.
- **Tambah data:** kelas dan mapel lewat form inline di atas tabel; guru dan siswa lewat dialog. Setelah tersimpan: `Toast`, baris baru disorot, lalu ajakan langkah berikutnya (Atur pengampu). Nama kelas/mapel yang ada di arsip ditawarkan **Pulihkan**.
- **Password akun:** cukup minimal 8 karakter. Form akun yang diisi super admin menampilkan password sejak awal; password tampil sekali di `AccountCreatedDialog`, setelah itu hanya bisa direset.
- **Akun pengawas** (`/admin/pengawas`) memakai pola yang sama dengan halaman guru, tanpa kolom mapel/pengampu.

### 5.2 Dashboard pengawas (`/pengawas`, `/guru/pengawas`, S11–S13)

Desain final: canvas "Quiziz Mode Pengawas" (01–05 desktop pengawas, M0–M8 HP, G1–G5 guru, S1–S5 super admin). Desktop dulu (pengawas memakai laptop), HP tetap didukung. Hanya-baca: tidak ada tombol aksi terhadap siswa atau room.

1. Kepala halaman (pola `PageHead`): judul "Pengawasan ujian" (guru: "Mode pengawas") + badge status koneksi; tombol Bunyi dan Tambah room di kanan.
2. **Room yang diawasi**: `MonitorRoomList` di atas tabel.
3. Baris alat: cari nama siswa, chip filter aktif + "Hapus semua filter", jumlah "{n} dari {total} siswa".
4. `MonitorTable`: kolom Nama siswa, Kelas, Room ID, Ujian, Status, Waktu, Pelanggaran. Urutan: Perlu ditegur → Sedang mengerjakan (sisa waktu terkecil) → Belum mulai → Sudah mengirim → Tidak mengerjakan. Jam pelanggaran ditulis sebagai jam kejadian ("Pindah tab · 09.17"), bukan "x menit lalu".
5. Pelanggaran baru dari siswa yang lolos filter: bunyi + `Toast` warning di kanan bawah.
6. HP: bar atas berisi ikon bunyi + keluar (guru: menu bawah Room / Buat Room / Pengawas / Keluar), daftar room dilipat, cari + tombol Filter menempel di atas, kartu per siswa.
7. Status selalu teks + ikon; nilai, NISN, dan jawaban tidak pernah tampil. Semua nilai dari `tokens.css`.

### 5.3 Batas pelanggaran fokus & amnesti (S15)

Desain: canvas "Quiziz Batas Pelanggaran & Amnesti" (G1–G5 guru, S1–S4 siswa, P1 pengawas), disusun dari token dan komponen yang sudah ada di `frontend/`. Tidak ada token baru.

1. **G1 Form room:** fieldset "Mode fokus" di bawah "Pengacakan", satu baris berpola `ToggleRow` (judul + keterangan di kiri) dengan `NumberField` stepper di kanan, lalu teks bantu berikon info.
2. **G2 Room Aktif:** kartu Detail room, baris Mode fokus + tombol secondary `sm` "Naikkan batas" → `RaiseFocusLimitDialog` (pola `ConfirmDialog` ukuran `sm`, stepper tidak bisa di bawah batas sekarang, `Banner` info, tombol "Naikkan menjadi {n}").
3. **G3 Tab Progres:** kolom Pelanggaran fokus rata kanan "{aktif} dari {batas}" (`warning` bila ≥ 1, `danger` bila tinggal satu atau sudah mencapai batas) dengan keterangan kecil; kolom Aksi berisi tombol "Amnesti" hanya untuk siswa yang memenuhi syarat, selain itu "–". Baris yang baru diberi amnesti disorot `primary-50`.
4. **G4, G5 `AmnestyDialog`:** `ConfirmDialog` ukuran `sm` dengan ringkasan di kotak `surface-muted`; versi buka kembali menambah `Banner` warning berisi Room ID dan tombol "Buka kembali ujian".
5. **S1–S4 siswa:** butir aturan di halaman info; `FocusWarning` yang ada ditambah label hitungan (S2 `warning`, S3 `danger` + judul "Peringatan terakhir"); `Toast` info untuk amnesti (S4).
6. **P1 pengawas:** kolom Pelanggaran "{aktif} dari {batas}", badge "Kesempatan terakhir", tetap tanpa aksi.

Belum ada di canvas dan mengikuti pola di atas saat dikerjakan: kolom **Amnesti** di tabel Rekap, dan kartu HP tab Progres dengan tombol Amnesti.

### 5.4 Asisten AI (`/admin/asisten-ai`, S16)

Desain: canvas "Quiziz M1 · Asisten AI (super admin)" (artboard A–J), disusun dari token dan komponen yang sudah ada. Tidak ada token baru.

1. Urutan halaman: `PageHeader` → `Banner` warning bila Bermasalah atau `AI_SECRET_KEY` kosong → kartu **Status fitur** (badge + keterangan + Nonaktifkan / Aktifkan lagi) → `AiTabs` → isi tab. Kartu status terlihat dari kedua tab.
2. **Konfigurasi:** tata letak `/admin/profil-sekolah` (kolom form 2fr, kolom info 1fr; di HP kolom info turun ke bawah). Kolom kiri: kartu Koneksi, Model, Batas pemakaian, Persetujuan pengiriman data, baris tombol, kartu Hapus konfigurasi. Kolom kanan: kartu Yang dikirim ke penyedia AI.
3. Mengubah Penyedia AI, Alamat endpoint, API key, atau Model membatalkan hasil uji: banner sukses hilang dan Simpan nonaktif sampai diuji ulang. Batas bisa disimpan tanpa uji ulang. Tidak ada isian harga: di bawah Model tampil satu baris keterangan harga bawaan untuk model tersimpan, atau "Tidak ada informasi harga" bila modelnya tidak ada di tabel harga. Batas token per bulan diisi dalam juta token.
4. Mengganti penyedia pada konfigurasi tersimpan membuka `ConfirmDialog` lebih dulu; setelah itu form kembali kosong dengan persetujuan tidak tercentang.
5. API key tersimpan tampil tersamar (`sk-…a1b2`, font mono) dengan tombol Ganti API key (`Dialog`: isi key, uji, dan simpan dalam satu langkah). Key tidak pernah diisi ulang dari server.
6. **Pemakaian:** `FilterChips` periode, rentang tanggal, 4 `StatCard`, `DataTable` per guru (urut Perkiraan biaya menurun), `EmptyState`. `Banner` warning di 80% batas token bulanan, danger di 100%. Bila tidak ada informasi harga untuk model yang dipakai, `Banner` info menjelaskannya, lalu kartu dan kolom Perkiraan biaya tidak tampil (3 `StatCard`, hanya jumlah token).
7. Status selalu teks + ikon. Persetujuan memakai checkbox native (pola `RoomForm`).

### 5.5 Buat soal dengan AI (`/guru/room/:id/soal`, S19)

Desain: canvas "Quiziz M2 · Buat soal dengan AI (guru)" (frame 1A–9D) dan spek desain M2. Tidak ada token baru. Komponen di `frontend/src/components/teacher/ai/`, masing-masing dengan story untuk semua state-nya.

| Komponen | Dipakai di | State / varian wajib |
| --- | --- | --- |
| `AiGenerateButton` | Tulis Soal, `PageHead`, kiri Aktifkan room | aktif + sisa jatah, nonaktif jatah habis, room penuh, batas bulanan, terkunci saat menunggu, draf menunggu ditinjau, tidak tampil (fitur tidak Aktif atau soal terkunci). Ikon lucide `ListPlus`. Keterangan di bawah tombol lewat `aria-describedby` |
| `AiGenerateForm` | Tulis Soal | `Dialog` lg (desktop) / sheet bawah pola `ImageUploadSheet` (HP): terisi otomatis, kosong, galat validasi, hampir penuh, tidak relevan + saran, ditolak saat kirim (jatah, bulanan, fitur) |
| `SegmentedControl` (`ui/`) | Form generate, dialog ekspor soal (S21) | radiogroup, pilihan aktif `primary-50`/`primary-700` + ikon centang, panah kiri/kanan, satu pilihan nonaktif (dilewati panah) |
| `SuggestionChip` (`ui/`) | Form, dialog relevansi | chip `rounded-full` border `border`, ikon `Lightbulb`; tombol "Pakai saran": di form mengisi Bab atau subbab, di dialog relevansi membuka form dengan saran itu; nonaktif selama pilihan lain diproses |
| `AiGenerationStatusCard` | Tulis Soal | `role="status"`: tahap Memeriksa topik / Membuat soal / Memeriksa format soal, Batalkan, alasan editor terkunci, varian dilanjutkan dari tab lain |
| `AiDraftsReadyCard` | Tulis Soal | border `success-600/40`, ikon centang, Tinjau draf (primary) dan Buang draf; menyebut sampai kapan draf tersimpan (K8) |
| `RelevanceDialog` | Tulis Soal | `Dialog` md tanpa X (`alertdialog`), `Banner` warning, kotak topik `surface-muted`, chip saran yang bisa diklik (membatalkan permintaan seperti Ubah topik, lalu membuka form dengan Bab atau subbab berisi saran itu), dua pilihan sama lebar; Escape = Ubah topik; semua pilihan nonaktif selama satu diproses |
| `ReviewDraftCard` | Tinjau draf soal | Belum diputuskan / Diterima / Diubah / Dibuang (dilipat + Kembalikan) / Sedang diubah; kunci = `success-50` + border `success-600` + ikon + teks "Kunci"; teks AI `pre-wrap`, tidak dipotong |
| `ReviewSaveBar` | Tinjau draf soal | menempel di bawah: jumlah + rentang nomor, "Simpan ke room · {n} soal", nonaktif dengan alasan |
| `StatusBadge` (tambahan) | Tinjau draf soal | kind `draft_undecided`, `draft_accepted`, `draft_modified`, `draft_discarded`, `draft_editing` |

1. Tombol di `PageHead` Tulis Soal; keterangan sisa jatah atau alasan nonaktif selalu terbaca di bawahnya. Fitur tidak Aktif: tombol tidak tampil; batas bulanan tercapai: tampil nonaktif dengan alasannya.
2. Form di dialog (desktop) / sheet (HP). Isian lama dipertahankan sampai simpan berhasil atau guru meninggalkan halaman, supaya Ubah topik, Tidak relevan, dan Coba lagi membuka form dengan isian yang sama. Memilih saran di dialog Sebagian relevan membuka form yang sama dengan Bab atau subbab diganti saran itu (isian lain tetap); guru masih harus menekan Buat soal, dan jatah tidak berkurang.
3. Menunggu: kartu status di atas editor; editor, Ubah pengaturan, dan Aktifkan room `inert` dan redup; Pratinjau tetap aktif; satu jalan keluar: Batalkan. Polling mengikuti `poll_after_ms`.
4. Selesai: kartu draf siap di editor, guru memilih kapan meninjau (tidak pindah layar sendiri). Draf yang belum disimpan ditawarkan lagi setelah muat ulang sampai 24 jam (K8), dan bisa dibuang.
5. Tinjauan: layar terpisah di `?tinjau={id}`, kartu per draf, bar simpan menempel. Diubah dihitung diterima; Terima semua hanya mengenai yang belum diputuskan. Meninggalkan layar setelah ada keputusan meminta konfirmasi.
6. Simpan: kembali ke editor, toast, soal pertama yang baru dibuka; soal tersimpan adalah soal biasa tanpa label AI.
7. Teks dari AI (draf, alasan, saran) selalu teks biasa: tanpa `dangerouslySetInnerHTML`, tanpa markdown.
8. Gambar pada draf (S20, ADR-26): pilihan "Sertakan gambar bila perlu" di form hanya tampil bila super admin menyalakan sakelarnya di Asisten AI, dan bawaannya tidak dicentang. Kartu draf bergambar menampilkan gambar soal biasa (WebP dari server, bukan SVG) di bawah teks soal, peringatan tetap berwarna `warning`, dan tombol Hapus gambar; Mode Ubah mempertahankan gambar. Pilihan jawaban tidak pernah bergambar.

## 6. Spesifikasi halaman mengerjakan ujian

Halaman paling kritis (`/siswa/ujian/:code/kerjakan`), jadi tata letaknya dikunci di sini.

**HP (< 768 px), satu kolom:**

1. Header sticky: nama ujian (dipotong satu baris) di kiri, `CountdownTimer` di kanan.
2. Baris status di bawah header: "Soal 3 dari 20" + `SaveIndicator`.
3. Isi soal: teks soal, gambar (lebar penuh, bisa diperbesar dengan ketuk).
4. Opsi: `ExamOptionCard` lebar penuh, bertumpuk, jarak 12 px, label A–E hanya tampilan (ID opsi asli tidak ditampilkan).
5. Bar bawah sticky: tombol Sebelumnya · tombol nomor soal (membuka `QuestionNavigator` sebagai bottom sheet) · Berikutnya. Di soal terakhir, Berikutnya diganti **Kirim Jawaban**.

**Desktop (≥ 1024 px):** isi soal di kolom kiri (maks 720 px), `QuestionNavigator` sebagai grid tetap di kanan berikut tombol Kirim Jawaban.

**Kondisi khusus:**

| Kondisi | Tampilan |
| --- | --- |
| Offline / gagal simpan | Banner danger di bawah header: "Koneksi terputus. Jawaban akan dikirim otomatis saat tersambung." |
| Kembali setelah pelanggaran ke-1 | `FocusWarning` sebagai dialog yang harus ditutup: "Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim." |
| (S15) Kembali setelah pelanggaran di bawah batas, bukan yang terakhir | `FocusWarning` dialog tengah yang harus ditutup (sama dengan yang ada), ikon `warning`, label "Pelanggaran {n} dari {batas}" di kanan ikon, judul "Peringatan mode fokus", tombol "Lanjutkan ujian"; isi: "Kamu meninggalkan halaman ujian. Pelanggaran {n} dari {batas}. Jika mencapai {batas}, jawabanmu langsung dikirim." |
| (S15) Kembali setelah pelanggaran tepat sebelum batas | `FocusWarning` varian terakhir: ikon dan label hitungan berwarna `danger`, judul "Peringatan terakhir", isi kalimat pelanggaran ke-1 di atas. Dengan batas bawaan 2, ini sama dengan tampilan sekarang |
| (S15) Guru memberi amnesti | `Toast` info (bukan `Banner`: halaman ujian dibatasi 150 KB), hilang sendiri: "Gurumu menghapus hitungan pelanggaranmu. Hitungan mulai lagi dari 0." |
| Ujian dibuka di tab lain | Layar terkunci penuh: "Ujian dibuka di tempat lain." |
| Terkirim (apa pun penyebabnya) | Pindah ke `/siswa/ujian/:code/selesai` dengan pesan sesuai cara submit |
| Konfirmasi Kirim | `ConfirmDialog`: "Masih ada 3 soal belum dijawab. Kirim sekarang?" |

## 7. Microcopy standar

Pesan berikut berasal dari PRD; pakai kalimat yang sama persis.

| Situasi | Teks |
| --- | --- |
| Room tidak valid | Room tidak tersedia |
| Sudah mengerjakan | Kamu sudah mengerjakan ujian ini |
| Setelah submit | Jawaban terkirim. Nilai akan tampil setelah guru menutup ujian. |
| Riwayat, nilai belum ada | Nilai akan tampil setelah guru menutup ujian. |
| Riwayat kosong | Belum ada riwayat ujian. / Ujian yang kamu kerjakan akan tampil di sini. |
| Riwayat, tidak mengerjakan | Kamu tidak mengerjakan ujian ini. Hubungi gurumu jika perlu ujian susulan. |
| Room ditutup guru saat mengerjakan | Ujian telah ditutup oleh guru. Jawabanmu sudah dikirim. |
| Pelanggaran fokus ke-1 | Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim. |
| Pelanggaran fokus di bawah batas (S15) | Kamu meninggalkan halaman ujian. Pelanggaran {n} dari {batas}. Jika mencapai {batas}, jawabanmu langsung dikirim. |
| Judul dan tombol peringatan fokus (S15) | Peringatan mode fokus / Peringatan terakhir / Lanjutkan ujian / Waktu tetap berjalan selama peringatan ini terbuka. |
| Hitungan di peringatan (S15) | Pelanggaran {n} dari {batas} |
| Aturan mode fokus di halaman info (S15) | Jangan meninggalkan halaman ujian. Setelah {batas} kali pelanggaran, jawabanmu langsung dikirim. / Jaga layar tetap menyala. Mematikan layar dihitung sebagai pelanggaran. |
| Halaman selesai, terkirim karena pelanggaran (S15) | Kamu mencapai batas pelanggaran mode fokus, jadi jawabanmu langsung dikirim. Nilai akan tampil setelah guru menutup ujian. |
| Batas tercapai, sedang mengirim (S15) | Batas pelanggaran mode fokus tercapai: jawabanmu sedang dikirim. |
| Amnesti, pemberitahuan ke siswa (S15) | Gurumu menghapus hitungan pelanggaranmu. Hitungan mulai lagi dari 0. |
| Batas pelanggaran di form room (S15) | Mode fokus / Batas pelanggaran fokus / Jawaban siswa dikirim otomatis pada pelanggaran ke-{n}. / 2–10 kali, bawaan 2. Pelanggaran dihitung saat siswa pindah tab atau keluar dari halaman ujian lebih dari 2 detik. Setelah room aktif, batas hanya bisa dinaikkan. / Isi antara 2 dan 10 |
| Mode fokus di kartu Detail room (S15) | Aktif · {batas}x pelanggaran = terkirim |
| Naikkan batas saat room Aktif (S15) | Naikkan batas / Naikkan batas pelanggaran? / Berlaku langsung untuk siswa yang sedang mengerjakan. Setelah room aktif, batas hanya bisa dinaikkan. / Batas baru / Batas sekarang {n} / Siswa yang ujiannya sudah terkirim karena pelanggaran tidak ikut terbuka. Pakai Amnesti di tab Progres. / Naikkan menjadi {n} / Batas pelanggaran dinaikkan menjadi {n} |
| Pelanggaran di tab Progres (S15) | {aktif} dari {batas} / Satu lagi, jawaban dikirim / Terkirim otomatis / Total {n} · Amnesti ×{k} |
| Amnesti, tombol dan dialog (S15) | Amnesti / Beri amnesti ke {nama}? / Beri amnesti / Buka kembali ujian / Memberi amnesti… / Amnesti diberikan ke {nama} |
| Amnesti, siswa masih mengerjakan (S15) | Hitungan pelanggaran kembali ke 0. Riwayat pelanggaran tetap tercatat di rekap. / Hitungan sekarang / Setelah amnesti |
| Amnesti, ujian sudah terkirim karena pelanggaran (S15) | Ujian {nama} dibuka kembali dengan jawaban yang sudah tersimpan dan sisa waktu {mm:ss}. Waktu tidak ditambah. / Sisa waktu / Hitungan pelanggaran / Minta {nama} masuk lagi lewat Room ID {kode}. Halaman siswa tidak terbuka sendiri. |
| Amnesti ditolak (S15) | Amnesti tidak bisa diberikan. Waktu siswa ini sudah habis atau ujiannya sudah dikirim. |
| Kolom rekap (S15) | Pelanggaran / Amnesti |
| Kesempatan terakhir, dashboard pengawas (S15) | Kesempatan terakhir / {nama}: kesempatan terakhir / {aktif} dari {batas} / Amnesti ×{k} · total {n} |
| Sesi diambil alih | Ujian dibuka di tempat lain |
| Status simpan | Menyimpan… / Tersimpan / Gagal menyimpan, coba lagi |
| Soal terkunci | Soal tidak bisa diubah setelah ujian diaktifkan |
| Kode setup salah | Kode setup tidak cocok. Lihat output install.sh di server. |
| Warna kurang kontras | Warna ini terlalu terang/gelap untuk dibaca. Pilih warna lain. |
| Password terlalu pendek | Password minimal 8 karakter. |
| Username sudah dipakai | Username sudah dipakai. Pilih username lain. |
| Akun dibuat | Sampaikan data login ini langsung ke {nama}. |
| Kelas/mapel masih dipakai | Kelas ini sudah dipakai. Arsipkan saja supaya riwayat nilai tetap aman. |
| Nonaktifkan diri sendiri | Akun super admin tidak bisa dinonaktifkan. |
| Nonaktifkan guru dengan room Aktif | Guru ini masih punya {n} room aktif. Room tersebut akan ditutup dan jawaban siswa dikirim. Lanjutkan? |
| Pembukaan room (form) | Pembukaan · {n} / 1.000 karakter · Penjelasan untuk siswa. Tampil di halaman pembukaan bersama nama room, mata pelajaran, kelas, dan jadwal, sebelum siswa klik Mulai. |
| Pembukaan terlalu panjang | Maksimal 1.000 karakter |
| Pembukaan di halaman info siswa / pratinjau | Pembukaan dari guru |
| Jadwal room | Tanggal mulai dan tutup hanya penanda. Room tetap diaktifkan dan ditutup manual. / Jam tutup harus setelah jam mulai. |
| Kesiapan soal | Semua {n} soal sudah punya kunci jawaban / Room siap diaktifkan. Setelah aktif, soal terkunci dan tidak bisa diubah. |
| Aktifkan room | Aktifkan room? / Setelah aktif, soal terkunci dan tidak bisa diubah lagi. Siswa yang punya Room ID atau link bisa langsung masuk. / Mengaktifkan… |
| Tutup room | Tutup room? / {n} siswa masih mengerjakan. Jawaban tersimpan mereka langsung dikirim dengan cara submit Room ditutup, lalu nilai tampil ke semua siswa. / Menutup room… |
| Gambar ditolak | Gambar tidak bisa dipakai / {file}. Format HEIC belum didukung. Pakai JPG, PNG, atau WebP. |
| Gambar dikecilkan | {ukuran asal} → {ukuran akhir} setelah dikecilkan otomatis · Terunggah |
| Nilai saat room Aktif | Nilai sementara, belum terlihat siswa / Dihitung dari {n} siswa yang sudah mengirim. Siswa melihat nilai setelah room ditutup. |
| Unduh rekap (`.xlsx`) | Unduh rekap / Menyiapkan rekap… / Rekap diunduh / Rekap gagal diunduh |
| Ekspor soal (S21), tombol dan dialog | Ekspor soal / Unduh naskah soal siap cetak ukuran A4. / Format file: PDF · Word (.docx) / Tata letak: 1 kolom · 2 kolom / Sertakan kunci jawaban / Kunci dicetak di halaman terakhir yang terpisah, khusus guru. / Batal / Ekspor / Menyiapkan file… |
| Ekspor soal (S21), keterangan pilihan | PDF: Siap cetak, tampilan sama di semua perangkat. / Word: Bisa disunting dulu di Word, WPS, atau Google Docs. / 2 kolom: Hemat kertas, cocok untuk soal pendek. |
| Ekspor soal (S21), hasil dan kendala | Soal diekspor / Soal gagal diekspor. Coba lagi. / Gambar soal gagal dimuat. Periksa koneksi, lalu coba lagi. / Belum ada soal untuk diekspor. / PDF belum mendukung sebagian aksara di {tempat}. Pakai format Word (.docx). (`{tempat}`: "soal nomor 3, 7", "judul atau kop", atau keduanya digabung "dan") / {n} soal belum punya kunci jawaban. Di lembar kunci ditulis tanda strip. |
| Mode pengawas, tambah room | Tambah room / Masukkan Room ID ujian yang kamu awasi. / Hanya room yang sedang Aktif yang bisa diawasi. / Tambah |
| Room yang diawasi | Room yang diawasi / {n} siswa sudah masuk / Belum ada room yang diawasi / Berhenti mengawasi room ini? |
| Mode pengawas, room tidak valid | Room tidak tersedia |
| Status siswa di dashboard pengawas | Belum mulai / Sedang mengerjakan · sisa {mm:ss} / Sudah mengirim · {cara submit} |
| Perlu ditegur | Perlu ditegur / {nama} perlu ditegur / Pindah tab · {jam} |
| Catatan keluar halaman | Tutup halaman ×{n} |
| Status koneksi | Langsung / Menyambung ulang… / Diperbarui tiap 10 detik |
| Bunyi peringatan | Bunyi menyala / Bunyi mati |
| Mode pengawas guru | Bertugas mengawasi ujian? / Pantau siswa dari room guru lain lewat Room ID, tanpa akun tambahan. / Masuk mode pengawas / Room milikmu · Buka halaman room |
| Room ditutup saat dipantau | Ditutup guru {jam} · tidak diperbarui lagi / Room ditutup / Tidak mengerjakan |
| Filter pengawas | Filter {kolom} / Cari {kolom} / Tampilkan semua / Selesai / Hapus semua filter / Tidak ada siswa yang cocok |
| Akun pengawas dibuat | Sampaikan data login ini langsung ke {nama}. |
| Asisten AI, menu dan kepala halaman (S16) | Asisten AI / Asisten AI untuk membuat soal / Hubungkan layanan AI milik sekolah supaya guru bisa membuat draf soal dengan bantuan AI. Biaya pemakaian ditagih penyedia AI ke akun sekolah. |
| Asisten AI, tab dan judul kartu (S16) | Konfigurasi / Pemakaian / Status fitur / Koneksi / Model / Batas pemakaian / Persetujuan pengiriman data / Hapus konfigurasi / Yang dikirim ke penyedia AI |
| Asisten AI, label field (S16) | Penyedia AI / API key / Alamat endpoint / Model / Batas buat soal per guru per hari / Batas jumlah soal sekali buat / Batas token per bulan (opsional) |
| Asisten AI, pilihan penyedia (S16) | Claude (Anthropic) / OpenAI / Gemini (Google) / Custom (kompatibel OpenAI) |
| Asisten AI, bantuan endpoint Custom (S16) | Isi alamat endpoint yang kompatibel dengan OpenAI, misalnya https://ai.contoh.com/v1. |
| Asisten AI, tombol (S16) | Uji koneksi / Simpan dan aktifkan / Simpan perubahan / Batal / Nonaktifkan / Aktifkan lagi / Ganti API key / Hapus konfigurasi / Uji dan simpan |
| Asisten AI, status (S16) | Belum dikonfigurasi / Aktif / Nonaktif / Bermasalah |
| Asisten AI, keterangan status (S16) | Guru belum melihat opsi Buat soal dengan AI. Pilih penyedia, uji koneksi, lalu simpan dan aktifkan. / Guru bisa membuat soal dengan AI dari editor soal room Draf. Uji koneksi terakhir berhasil {waktu}. / Konfigurasi tetap tersimpan. Opsi Buat soal dengan AI tidak tampil di editor soal guru, dan server menolak permintaan baru. / Panggilan terakhir gagal {waktu}. Guru melihat pesan Fitur AI sedang tidak tersedia. Uji koneksi terakhir berhasil {waktu}. |
| Asisten AI, banner bermasalah (S16) | Fitur AI bermasalah / API key tidak bisa dibaca di server ini. Isi ulang key, lalu uji koneksi. / Kunci enkripsi AI_SECRET_KEY belum diatur di .env server. Jalankan ./upgrade.sh atau lihat docs/INSTALL.md. |
| Asisten AI, uji koneksi berhasil (S16) | Terhubung. Pilih model yang akan dipakai guru. / Penyedia ini tidak memberikan daftar model. Ketik nama model, lalu uji koneksi lagi. / Terakhir berhasil {waktu} |
| Asisten AI, uji koneksi gagal (S16) | API key tidak diterima penyedia. Periksa lagi key-nya. / Saldo atau kuota di akun penyedia AI habis. Isi ulang di situs penyedia. / Endpoint tidak bisa dihubungi. Periksa alamatnya dan koneksi internet server. / Endpoint ini tidak memakai format yang kompatibel dengan OpenAI. / Penyedia AI tidak menjawab dalam 15 detik. Coba lagi sebentar lagi. / Model tidak ditemukan di penyedia ini. Periksa nama modelnya. / Model ini tidak bisa dipakai untuk membuat soal. Pilih model lain. |
| Asisten AI, simpan tanpa uji (S16) | Uji koneksi dulu sebelum menyimpan. |
| Asisten AI, teks bantu form (S16) | Konfigurasi baru bisa disimpan setelah uji koneksi berhasil. / Mengganti penyedia menghapus key dan persetujuan yang tersimpan. / disimpan terenkripsi / Key tidak bisa dilihat lagi. Mengganti key berarti mengisi ulang seluruh key, lalu uji koneksi. / Mengganti model wajib uji koneksi ulang. / Nama model persis seperti di dokumentasi penyedia. Setelah mengetik, uji koneksi lagi. / Tampilkan API key |
| Asisten AI, alasan simpan nonaktif (S16) | Uji koneksi dan centang persetujuan untuk mengaktifkan. / Centang persetujuan untuk mengaktifkan. |
| Asisten AI, batas pemakaian (S16) | kali per hari / 1 sampai 50. Hari dihitung menurut zona waktu sekolah dan perubahan berlaku segera. Permintaan yang gagal tidak memotong jatah guru. / soal / 1 sampai 50. Berlaku untuk setiap permintaan guru dan perubahan berlaku segera. Makin banyak soal, makin lama guru menunggu dan makin banyak token terpakai. / juta token / Dalam juta token: isi 1 untuk 1 juta token. Kosongkan bila tanpa batas. Token masuk dan keluar semua guru dijumlah per bulan kalender. / Isi antara 1 dan 50 |
| Asisten AI, harga (S16) | Perkiraan biaya memakai harga bawaan aplikasi: US${harga masuk} per 1 juta token masuk dan US${harga keluar} per 1 juta token keluar. / Tidak ada informasi harga untuk model ini. Halaman Pemakaian hanya menampilkan jumlah token. / Tidak ada informasi harga untuk model yang dipakai, jadi hanya jumlah token yang ditampilkan. |
| Asisten AI, persetujuan (S16) | Saya memahami bahwa kelas, mata pelajaran, topik, dan pengaturan soal akan dikirim ke penyedia AI yang dipilih untuk membuat soal. Data siswa dan nilai tidak dikirim. Biaya pemakaian ditagih penyedia AI ke akun sekolah. / Disetujui {nama} pada {waktu} untuk penyedia {penyedia}. Tercatat di audit log. / Centang persetujuan ini untuk menyimpan. |
| Asisten AI, kartu Yang dikirim (S16) | Dikirim saat guru membuat soal / Kelas (7, 8, atau 9) / Mata pelajaran / Bab atau subbab yang diketik guru / Tingkat kesulitan, jumlah opsi, jumlah soal / Tidak pernah dikirim / Nama dan data siswa, guru, sekolah / NISN, nilai, dan jawaban siswa / Soal lain di room dan gambar / Identitas instalasi / API key disimpan terenkripsi di server sekolah ini dan tidak pernah dikirim ke browser maupun ke Boemi LMS. |
| Asisten AI, dialog ganti penyedia (S16) | Ganti penyedia AI? / Konfigurasi {penyedia lama} akan dihapus dan perlu persetujuan ulang. / Ganti penyedia |
| Asisten AI, dialog nonaktifkan (S16) | Nonaktifkan Asisten AI? / Opsi Buat soal dengan AI hilang dari editor soal semua guru. Permintaan yang sedang berjalan tetap diselesaikan. Konfigurasi tetap tersimpan. |
| Asisten AI, hapus konfigurasi (S16) | Menghapus penyedia, model, key terenkripsi, persetujuan, dan batas pemakaian. Catatan pemakaian tetap tersimpan. / Hapus konfigurasi AI? / Penyedia, model, key, dan persetujuan dihapus. Opsi Buat soal dengan AI hilang dari editor soal semua guru. Catatan pemakaian tetap tersimpan. |
| Asisten AI, dialog ganti API key (S16) | Ganti API key / Isi seluruh key baru. Key lama tetap dipakai sampai key baru lolos uji koneksi dan disimpan. |
| Asisten AI, toast (S16) | Asisten AI aktif / Perubahan disimpan / Asisten AI dinonaktifkan / Asisten AI aktif lagi / Konfigurasi AI dihapus / API key diganti |
| Asisten AI, Pemakaian (S16) | Hari ini / 7 hari / 30 hari / Bulan ini / {tanggal} sampai {tanggal} / Permintaan berhasil / {n} gagal · {n} diblokir relevansi / Soal dihasilkan / dari {n} guru / Token masuk / keluar / termasuk permintaan gagal / Perkiraan biaya / Perkiraan biaya. Tagihan sebenarnya mengikuti penyedia AI. |
| Asisten AI, tabel Pemakaian (S16) | Guru / Berhasil / Gagal / Diblokir relevansi / Soal dihasilkan / Token masuk / keluar / Perkiraan biaya / "–" berarti tidak ada informasi harga untuk model yang dipakai; token tetap dihitung. Hanya guru yang pernah mengirim permintaan pada periode ini yang tampil. |
| Asisten AI, Pemakaian kosong (S16) | Belum ada pemakaian pada periode ini / Pemakaian muncul setelah guru membuat soal dengan AI dari editor soal room Draf. Coba pilih periode yang lebih panjang. |
| Asisten AI, batas token bulanan (S16) | Pemakaian bulan ini sudah {persen}% dari batas token sekolah. / Batas pemakaian AI sekolah bulan ini sudah tercapai. Guru tidak bisa membuat soal dengan AI sampai bulan depan atau batas dinaikkan. |
| Fitur AI tidak tersedia, pesan ke guru (S16) | Fitur AI sedang tidak tersedia. Hubungi admin sekolah. / Batas pemakaian AI sekolah bulan ini sudah tercapai. Hubungi admin sekolah. |
| Buat soal dengan AI, tombol dan keterangannya (S19) | Buat soal dengan AI / Sisa {n} dari {batas} hari ini / Batas buat soal dengan AI hari ini sudah tercapai. Coba lagi besok. Jatah pulih pukul {jam}. / Room ini sudah berisi {batas} soal. / Terkunci selama soal dibuat / Tinjau draf yang ada dulu sebelum membuat soal lagi. |
| Buat soal dengan AI, form (S19) | Buat soal dengan AI / Sisa {n} dari {batas} hari ini · Room ini masih bisa menampung {n} soal. / Kelas / Mata pelajaran / Bab atau subbab / Tingkat kesulitan / Jumlah opsi jawaban / Jumlah soal / Pilih kelas / Pilih mata pelajaran / Kelas 7 / Kelas 8 / Kelas 9 / Mudah / Sedang / Sulit / Contoh: Bab 3 Sistem Persamaan Linear Dua Variabel, metode substitusi dan eliminasi / 3–5 opsi / 1–{batas} soal sekali buat. ({batas} = batas yang diatur super admin, bawaan 30, paling tinggi 50) / Maksimal {n} soal karena room hampir penuh. / Hanya kelas, mapel, topik, dan pengaturan soal yang dikirim ke penyedia AI. / Batal / Buat soal |
| Buat soal dengan AI, hint isian otomatis (S19) | Terisi dari kelas sasaran room / Terisi dari mata pelajaran room / Kelas sasaran room berbeda tingkat. Pilih salah satu. / Mapel room tidak ada di daftar kurikulum. Pilih yang paling sesuai. |
| Buat soal dengan AI, galat form (S19) | Pilih kelas. / Pilih mata pelajaran. / Isi bab atau subbab minimal 5 karakter. / Bab atau subbab maksimal 500 karakter. / Isi antara 3 dan 5 / Isi antara 1 dan {maks} / Room ini sudah penuh. |
| Buat soal dengan AI, menunggu (S19) | Sedang membuat soal… Ini bisa memakan waktu beberapa menit, lebih lama untuk soal yang banyak. / Memeriksa topik / Membuat soal / Memeriksa format soal / {mapel} · Kelas {kelas} · {kesulitan} · {n} soal · {k} opsi / Topik: {topik} / Editor soal dikunci sampai soal selesai dibuat. Pilih Batalkan untuk kembali mengedit. / Batalkan / Membatalkan… / Pembuatan soal dibatalkan. Jatah hari ini tidak berkurang. / Permintaan buat soal dengan AI yang kamu mulai sebelumnya masih berjalan. Hasilnya akan tampil di sini. |
| Buat soal dengan AI, relevansi topik (S19) | Periksa topik dulu / Topik ini hanya sebagian sesuai dengan {mapel} kelas {kelas}. {alasan} / Topik yang kamu tulis / Saran topik / Jatah hari ini belum berkurang. Jatah baru berkurang bila soal berhasil dibuat. / Tetap buat soal / Ubah topik / Topik ini tidak sesuai dengan {mapel} kelas {kelas}. {alasan} / Pakai saran / Peringatan topik tidak dijawab dalam 10 menit, jadi permintaan dibatalkan. Jatah hari ini tidak berkurang. |
| Buat soal dengan AI, gagal (S19) | Soal belum berhasil dibuat. Coba lagi sebentar lagi. Jatah hari ini tidak berkurang. / AI tidak menjawab tepat waktu. Kurangi jumlah soal atau coba lagi sebentar lagi. Jatah hari ini tidak berkurang. / Soal dari AI belum sesuai format. Coba lagi sebentar lagi. Jatah hari ini tidak berkurang. / Soalnya terlalu banyak untuk sekali buat. Kurangi jumlah soal lalu coba lagi. Jatah hari ini tidak berkurang. / Soal belum bisa dibuat karena pengaturan AI sekolah perlu diperiksa. Hubungi admin sekolah. Jatah hari ini tidak berkurang. (tanpa tombol Coba lagi) / Coba lagi / Bisa dipakai lagi mulai {tanggal}. |
| Buat soal dengan AI, draf siap (S19) | {n} draf soal siap ditinjau / Belum ada soal yang masuk ke room. Tinjau dan pilih soal yang ingin disimpan. / bisa ditinjau sampai {tanggal}, {jam} / Tinjau draf / Buang draf / Buang draf soal? / {n} draf ini dihapus dan tidak bisa dikembalikan. / Draf soal dibuang. |
| Tinjau draf soal (S19) | Tinjau draf soal / Periksa setiap soal dan kunci jawabannya sebelum disimpan. AI bisa keliru. / Kembali ke editor / Terima semua / {a} diterima · {b} belum diputuskan · {c} dibuang / draf tersimpan sampai {tanggal}, {jam} / Draf {n} / Belum diputuskan / Diterima / Diubah / Dibuang / Sedang diubah / Kunci / Terima / Ubah / Buang / Kembalikan / Teks soal / Pilihan jawaban / Kunci jawaban / Jadikan kunci / Tambah opsi / Batal / Pakai perubahan / {n} dari {diminta} soal berhasil dibuat / {n} soal dibuang karena formatnya tidak lengkap. / Butuh soal tambahan? Buat soal lagi dari editor; itu memakai jatah baru. |
| Asisten AI, gambar soal (S20) | Izinkan AI membuat gambar soal / Gambar berupa diagram sederhana, misalnya bangun datar atau grafik. Soal bergambar memakai lebih banyak token. Guru tetap memilih sendiri di setiap permintaan. |
| Buat soal dengan AI, gambar (S20) | Sertakan gambar bila perlu / Gambar hanya dibuat untuk soal yang memang membutuhkannya, dan hanya pada soal, bukan pada pilihan jawaban. |
| Tinjau draf soal, gambar (S20) | Periksa gambarnya: ukuran, sudut, dan label bisa keliru. / Hapus gambar / Gambar draf {n} |
| Buat soal dengan AI, gambar ditolak server (S20) | Gambar soal belum diizinkan admin sekolah. |
| Tinjau draf soal, simpan (S19) | Simpan ke room / Simpan ke room · {n} soal / {n} soal ditambahkan di akhir daftar (soal {a}–{b}). Draf yang belum diterima tidak ikut disimpan. / Terima minimal satu soal untuk menyimpan. / Selesaikan dulu soal yang sedang diubah. / {n} soal ditambahkan ke room. / Soal belum tersimpan / Room ini hanya bisa menampung {n} soal lagi. Buang {k} soal yang diterima agar bisa disimpan. / Room ini sudah diaktifkan di tab atau perangkat lain, jadi draf tidak bisa disimpan ke room ini. / Kembali ke room / Draf tidak bisa disimpan karena room sudah aktif. / Draf ini sudah disimpan atau tidak berlaku lagi. / Kembali ke editor soal |
| Tinjau draf soal, meninggalkan layar (S19) | Tinggalkan halaman ini? / Pilihan dan perubahan di layar ini akan hilang. Draf masih bisa ditinjau lagi sampai {tanggal}, {jam}. / Tetap di sini / Tinggalkan |

## 8. Daftar halaman (routes)

Frontend punya 24 halaman MVP di bawah empat area, ditambah 3 halaman pengawas pasca-MVP (S10–S12); layar siswa dirancang untuk HP lebih dulu, layar guru dan super admin untuk desktop lebih dulu. Belum ada mockup Figma, jadi tata letak mengikuti komponen bagian 13 dan isi di tabel ini.

| Route | Peran | Isi utama | FR |
| --- | --- | --- | --- |
| `/login` | Semua | Logo, nama sekolah, latar & teks sambutan dari pengaturan; form username + password; setelah login diarahkan sesuai peran atau ke `?next=` | – |
| `/r/:code` | Siswa | Link room dari guru; belum login → `/login?next=/r/:code`; lalu ke halaman info ujian | FR-17 |
| `/siswa` | Siswa | Kolom Kode Ruang Ujian di atas, Riwayat Ujian + filter status di bawah | FR-16, FR-31, FR-36–37 |
| `/siswa/ujian/:code` | Siswa | Halaman info: nama ujian, mapel, jumlah soal, durasi, "Pembukaan dari guru" (bila diisi), aturan mode fokus, tombol Mulai | FR-18–21 |
| `/siswa/ujian/:code/kerjakan` | Siswa | Layar penuh tanpa menu: timer, soal, opsi, navigasi nomor, indikator simpan, tombol Kirim | FR-22–27, PRD 8.1 |
| `/siswa/ujian/:code/selesai` | Siswa | "Jawaban terkirim. Nilai akan tampil setelah guru menutup ujian." + cara submit | FR-27 |
| `/siswa/riwayat/:roomId` | Siswa | Detail hasil: nilai, benar dari total, waktu mulai & kirim (tanpa kunci) | FR-38 |
| `/guru/room` | Guru | Daftar room + filter status & mapel, progres, rata-rata; tombol Buat Room | FR-39 |
| `/guru/room/baru` | Guru | Desain 03: kartu Detail ujian (kelas sasaran `ClassMultiSelect`, jadwal `DateRangePicker`, durasi, Pembukaan, pengacakan, batas pelanggaran fokus dengan `NumberField` stepper di S15) + kolom Langkah membuat ujian; Simpan dan tulis soal → Tulis Soal | FR-01–04, FR-68 |
| `/guru/room/:id` | Guru | Desain 07 (Aktif): `RoomShareCard` + `RoomDetailCard`, 4 kartu angka, tab Progres/Nilai, Duplikat / Tutup room (dialog 08). Desain 09 (Ditutup): banner ditutup, 4 kartu, tab Nilai, Unduh rekap, Duplikat untuk susulan. Draf → `/soal` | FR-05–10 |
| `/guru/room/:id/soal` | Guru | Desain 04: `QuestionList` (seret) / `QuestionNumberGrid` (HP) + `QuestionEditor` satu soal, gambar lewat `ImageUploadSheet` (04b), banner kesiapan, Pratinjau + Ekspor soal (S21, semua status room) + Aktifkan room (dialog 06); terkunci setelah aktif | FR-05–07, FR-11–14, FR-107–113 |
| `/guru/room/:id/soal?tinjau={id}` | Guru | (S19) Tinjau draf soal dari AI (5.5): kartu Terima / Ubah / Buang, Terima semua, Simpan ke room; konfirmasi saat meninggalkan setelah ada keputusan | FR-95–FR-98 |
| `/guru/room/:id/pratinjau` | Guru | Desain 05: tab 1. Halaman pembukaan / 2. Pengerjaan soal, seperti tampilan siswa, tanpa timer berjalan dan tanpa menyimpan jawaban | FR-15 |
| `/guru/room/:id/progres` | Guru | Halaman room, tab Progres: filter status + jumlah, sisa waktu / waktu kirim, pelanggaran fokus, refresh 30 detik; S15: pelanggaran "{aktif} dari {batas}" + tombol Amnesti di kolom Aksi | FR-40, FR-71, FR-72 |
| `/guru/room/:id/nilai` | Guru | Halaman room, tab Nilai: nilai sementara (Aktif) atau rekap lengkap + filter + urut nilai (Ditutup) | FR-32–35 |
| `/admin` | Super admin | Kartu angka: guru aktif, siswa aktif, kelas, room aktif | FR-41 |
| `/admin/kelas` | Super admin | CRUD kelas | FR-42 |
| `/admin/mapel` | Super admin | CRUD mata pelajaran | FR-42 |
| `/admin/pengampu` | Super admin | Tetapkan guru pengampu per mapel & kelas | FR-42 |
| `/admin/guru` | Super admin | Daftar + tambah/ubah/nonaktifkan guru, reset password (password diisi super admin) | FR-43, FR-45 |
| `/admin/siswa` | Super admin | Daftar + filter kelas, tambah/ubah/pindah kelas/nonaktifkan siswa, reset password | FR-44–45 |
| `/akun-nonaktif`, `*` (404) | Semua | Pesan akun nonaktif; halaman tidak ditemukan | FR-47 |
| /setup | Operator (sekali) | Wizard 3 langkah: kode setup → nama sekolah (logo opsional) → akun super admin; setelah selesai diarahkan ke /login | ADR-08 |
| /admin/profil-sekolah | Super admin | Profil (nama, NPSN, alamat, kontak, kepala sekolah) dan tampilan (logo, warna utama + pratinjau, latar & teks sambutan login) | ADR-10 |
| /admin/sistem | Super admin | Versi terpasang, notifikasi versi baru, waktu backup terakhir, sisa disk | ADR-09 |
| `/admin/pengawas` | Super admin | Daftar + tambah/ubah/nonaktifkan pengawas, reset password (S10) | FR-54 |
| `/pengawas` | Pengawas | Dashboard pengawas (bagian 5.2); halaman awal setelah login | FR-55–62, FR-64 |
| `/guru/pengawas` | Guru | Mode pengawas di dalam `TeacherShell` (bagian 5.2) | FR-63 |
| `/admin/asisten-ai` | Super admin | Asisten AI, tab Konfigurasi (bagian 5.4): penyedia, API key tersamar, endpoint Custom, uji koneksi, model, batas, persetujuan, status, aktif/nonaktif, hapus (S16) | FR-75–83, FR-86–87 |
| `/admin/asisten-ai/pemakaian` | Super admin | Asisten AI, tab Pemakaian (bagian 5.4): per guru dan periode, total, perkiraan biaya, peringatan batas token bulanan (S16) | FR-84–85 |

**Aturan tata letak:** halaman `kerjakan` tidak memuat menu apa pun agar siswa tidak keluar tanpa sengaja; tab di `/guru/room/:id` adalah route sendiri (bisa di-bookmark dan di-refresh); semua route peran dilindungi guard yang mengecek `GET /me`. `/pengawas` memakai `ProctorTopBar`; `/guru/pengawas` memakai `TeacherShell`.
