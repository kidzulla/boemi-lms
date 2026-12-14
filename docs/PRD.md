# PRD Modul Kuis & Ujian LMS

2026-11-16 · @Yasa Aulia Natasha · Status: Draft v0.1

> **Catatan repo:** salinan dari Claude Doc [PRD Modul Kuis & Ujian LMS](https://claude.ai/artifact/4Pj1WbuuQc39yRMUTPb1yo), diekspor 2026-11-17. Detail teknis ada di `docs/TRD.md`. **Jika PRD dan TRD berbeda, TRD yang berlaku.**

## 1. Ringkasan

Modul Kuis & Ujian memungkinkan guru membuat room ujian pilihan ganda per mata pelajaran, membagikannya lewat Room ID atau link, lalu mendapat nilai siswa yang dihitung otomatis. Modul ini bagian dari LMS yang dijual sebagai produk self-hosted dan white-label: pembeli memasang source code di VPS atau layanan cloud miliknya sendiri, lalu super admin mengatur identitas sekolah (nama, logo, dan lainnya) yang tampil ke guru dan siswa. Satu instalasi dipakai oleh satu sekolah.

**Masalah yang diselesaikan**

- Guru masih mengoreksi ujian pilihan ganda secara manual, makan waktu dan rawan salah hitung.
- Rekap nilai per kelas harus disalin ulang ke spreadsheet.
- Sekolah butuh ujian daring yang cukup terkontrol (satu kali kesempatan, mode fokus) yang bisa dipasang di server sendiri dan tampil dengan identitas sekolahnya.

**Solusi singkat**: guru membuat room, mengisi soal dan kunci jawaban, lalu mengaktifkan room. Siswa yang sudah login masuk dengan Room ID atau link dan mengerjakan dalam batas waktu. Sistem menghitung nilai 0–100 otomatis, dan guru mengunduh rekap sebagai file Excel (`.xlsx`).

## 2. Tujuan & metrik keberhasilan

Tujuan MVP: guru bisa menjalankan satu ujian pilihan ganda dari awal sampai rekap nilai tanpa koreksi manual.

| Metrik (usulan) | Definisi | Target |
| --- | --- | --- |
| Room selesai dijalankan | Room yang diaktifkan, dikerjakan ≥1 siswa, lalu ditutup | Belum ditentukan |
| Tingkat penyelesaian siswa | Siswa yang submit ÷ siswa yang klik Mulai | Belum ditentukan |
| Waktu guru membuat room | Dari klik Buat Room sampai room siap diaktifkan | Belum ditentukan |
| Ujian berakhir karena masalah teknis | Sesi yang terkirim otomatis karena putus koneksi lalu tidak kembali | Belum ditentukan |
| Unduh rekap (Excel) | Room tertutup yang rekapnya diunduh guru | Belum ditentukan |

**Non-goals (di luar MVP)**

- Tipe soal selain pilihan ganda (esai, benar/salah, menjodohkan).
- Buka/tutup room otomatis berdasarkan jadwal.
- Analisis per soal (persentase benar per butir).
- Pembahasan soal untuk siswa.
- Mekanisme remedial atau pengulangan di dalam room yang sama.
- Proctoring berbasis kamera, lockdown browser, atau aplikasi khusus.
- Daftar room aktif yang belum dimulai di dashboard siswa; siswa masuk room hanya lewat Room ID atau link dari guru.
- Lupa password dan ganti password mandiri; semua perubahan password lewat super admin.
- Pembaruan versi otomatis dari dalam aplikasi. Update tetap bisa dilakukan operator sekolah lewat skrip upgrade manual di server (detail di TRD).

## 3. Pengguna & peran

Satu instalasi = satu sekolah. Semua pengguna di instalasi itu milik sekolah tersebut, dan datanya tersimpan di server milik pembeli.

| Peran | Yang dilakukan di modul ini | Akses |
| --- | --- | --- |
| Super admin | Satu-satunya yang membuat dan mengubah akun guru dan siswa (username + password yang ditentukan super admin), mereset password, mengelola kelas dan mata pelajaran, serta mengatur identitas sekolah (nama, logo) lewat dashboard super admin | Seluruh data sekolahnya |
| Guru | Membuat room, menulis soal, mengaktifkan/menonaktifkan room, melihat dan mengunduh rekap | Room miliknya sendiri |
| Siswa | Masuk room lewat Room ID atau link, mengerjakan ujian, melihat nilai setelah room ditutup | Room Aktif mana pun yang Room ID atau link-nya dia ketahui |
| Pengawas (pasca-MVP) | Mengawasi ujian di ruangan: menambahkan satu atau beberapa Room ID, melihat semua siswanya di satu tabel (siapa yang belum mulai, sedang mengerjakan, sudah mengirim, dan siapa yang melanggar mode fokus), lalu menegur langsung di ruangan. Tidak bisa mengubah, menutup, atau melihat nilai | Room Aktif mana pun yang Room ID-nya dia ketahui, hanya-baca |

**Mode pengawas** (pasca-MVP): guru yang bertugas mengawasi ujian memakai akun gurunya sendiri lewat menu Mode pengawas (dan banner di Daftar Room), dengan dashboard dan batasan yang sama seperti pengawas. Akun pengawas terpisah tetap ada untuk staf yang bukan guru. Super admin tidak memantau ujian.

**Akun ****guru dan ****siswa**: dibuat dan diubah hanya oleh super admin sekolah, berupa username dan password yang ditentukan super admin. Hanya ada satu akun super admin per instalasi. Tidak ada fitur lupa password maupun ganti password mandiri; kebutuhan ubah password diajukan langsung ke super admin.

**Siswa yang berhak masuk room**: semua siswa aktif di instalasi yang mengetahui Room ID atau link; room tidak dibatasi kelas. Guru boleh memilih **kelas sasaran** (opsional, boleh lebih dari satu) yang hanya dipakai untuk progres, rekap, dan status "Tidak mengerjakan".

## 4. Ruang lingkup

| Area | MVP | Nanti |
| --- | --- | --- |
| Tipe soal | Pilihan ganda, satu jawaban benar | Esai, benar/salah, menjodohkan, jawaban ganda |
| Media | Gambar di soal dan di opsi jawaban | Audio, video, rumus (LaTeX) |
| Jadwal | Tanggal mulai dan tutup sebagai penanda saja | Buka/tutup otomatis sesuai jadwal |
| Aktivasi room | Manual oleh guru (aktif/nonaktif) | Otomatis |
| Akses siswa | Login akun, lalu Room ID atau link | Notifikasi ujian baru ke siswa |
| Pengerjaan | 1x per room, timer per siswa, mode fokus | Remedial di room yang sama, tambahan waktu per siswa |
| Pengacakan | Opsi acak urutan soal dan opsi jawaban | Bank soal, ambil N soal acak dari bank |
| Penilaian | Otomatis, bobot sama, skala 0–100 | Bobot per soal, nilai minimum (KKM) |
| Hasil siswa | Nilai tampil setelah guru menutup room; riwayat ujian dan nilai di dashboard | Pembahasan per soal |
| Rekap guru | Rata-rata per room, daftar nama dan nilai, unduh rekap Excel (`.xlsx`) | Analisis per soal, ekspor ke rapor |

## 5. User flow guru

### 5.1 Membuat dan menjalankan ujian

```mermaid
flowchart LR
  A[Login] --> B[Buat room<br/>status Draf + Room ID]
  B --> C[Tulis soal + kunci]
  C --> D[Pratinjau]
  D --> E{Semua soal<br/>punya kunci?}
  E -- belum --> C
  E -- ya --> F[Aktifkan room<br/>soal terkunci]
  F --> G[Bagikan Room ID / link]
  G --> H[Pantau progres]
  H --> I[Tutup room<br/>auto-submit sisa siswa]
  I --> J[Rekap + unduh Excel]
```

Room baru bisa diaktifkan setelah semua soal punya kunci; nilai baru terlihat siswa setelah guru menutup room.

1. **Login**: guru masuk ke LMS dengan username dan password yang dibuat super admin sekolah.
2. **Buat room**: isi nama ujian, mata pelajaran, kelas sasaran (opsional), tanggal-jam mulai dan tutup (penanda saja), durasi dalam menit, serta opsi acak soal dan acak opsi jawaban. Room tersimpan sebagai Draf dan mendapat Room ID.
3. **Tulis soal**: untuk setiap soal, isi teks soal, gambar (opsional), 2–5 opsi jawaban (teks dan/atau gambar), lalu tandai satu kunci jawaban. Soal bisa diurutkan ulang.
4. **Pratinjau**: guru melihat room seperti tampilan siswa.
5. **Aktifkan room**: tombol aktif hanya bisa dipakai jika semua soal punya kunci. Setelah aktif, soal terkunci.
6. **Bagikan**: guru menyalin Room ID atau link room dan membagikannya ke siswa.
7. **Pantau**: selama room aktif, guru melihat siapa yang sudah mulai, sudah mengirim, dan jumlah pelanggaran fokus. Sejak S15 guru juga bisa menaikkan batas pelanggaran room dan memberi amnesti ke siswa (FR-69, FR-71, FR-72).
8. **Tutup room**: guru menutup room secara manual. Siswa yang masih mengerjakan otomatis terkirim jawabannya, dan nilai tampil ke semua siswa.
9. **Rekap**: guru melihat rata-rata, nilai tertinggi dan terendah, daftar nama dan nilai, lalu mengunduh rekap sebagai file Excel (`.xlsx`).

### 5.2 Memantau room dan melihat nilai

Guru bisa memantau progres dan nilai kapan saja, termasuk saat room masih Aktif; siswa baru melihat nilai setelah room ditutup.

1. **Daftar Room**: dari dashboard, guru membuka daftar semua room miliknya. Setiap baris berisi nama ujian, mata pelajaran, kelas, status (Draf / Aktif / Ditutup), progres (mis. 24 dari 32 siswa sudah mengirim), dan rata-rata nilai. Bisa difilter berdasarkan status dan mata pelajaran.
2. **Detail room**: klik salah satu room untuk melihat ringkasan: status, Room ID, jadwal, durasi, jumlah soal, dan tombol aksi (Aktifkan / Tutup room / Duplikat).
3. **Tab Progres** (terutama saat room Aktif): daftar siswa peserta dengan status Belum mulai, Sedang mengerjakan (beserta sisa waktu), atau Sudah mengirim, plus jumlah pelanggaran fokus. Data diperbarui otomatis secara berkala. Sejak S15 pelanggaran tampil sebagai hitungan terhadap batas room ("3 dari 4") dan tiap siswa yang memenuhi syarat punya tombol **Amnesti** (FR-71, FR-72).
4. **Tab Nilai**: rata-rata, nilai tertinggi, nilai terendah, dan tabel nama + nilai yang bisa diurutkan. Siswa yang tidak mengerjakan tercantum dengan status Tidak mengerjakan.
5. **Unduh rekap** (file Excel `.xlsx`) dari Tab Nilai.

### 5.3 Mengawasi ujian (pengawas dan guru, pasca-MVP)

Pengawas hanya melihat; semua tindakan di ruangan (menegur siswa) dilakukan langsung, bukan lewat sistem.

```mermaid
flowchart LR
  A[Login sebagai pengawas<br/>atau guru → Mode pengawas] --> B[Tambah room<br/>pop-up Room ID]
  B --> C{Room Aktif?}
  C -- tidak --> D[Room tidak tersedia]
  C -- ya --> E[Semua siswa dari room<br/>yang diawasi di satu tabel]
  E --> F[Filter kelas / room / ujian / status]
  E --> G[Pelanggaran baru:<br/>baris naik + bunyi + notifikasi]
  G --> H[Pengawas menegur<br/>langsung di ruangan]
  E --> I[Guru menutup room]
  I --> J[Room bertanda Ditutup<br/>tidak diperbarui lagi]
```

1. **Masuk**: pengawas login dan langsung masuk dashboard pengawasan; guru membuka menu **Mode pengawas** atau banner "Bertugas mengawasi ujian?" di Daftar Room. Pertama kali, pop-up **Tambah room** langsung terbuka.
2. **Tambah room**: masukkan Room ID; bisa beberapa room sekaligus. Room yang diawasi tampil sebagai kartu (nama room + jumlah siswa yang sudah masuk) dan tersimpan di perangkat itu. Menghapus room dari daftar meminta konfirmasi.
3. **Tabel siswa**: satu tabel untuk semua room: nama, kelas, Room ID, ujian, status, sisa waktu atau waktu kirim, dan pelanggaran (jumlah, jenis, jam kejadian, catatan keluar halaman). Header Kelas, Room ID, Ujian, dan Status bisa difilter, misalnya hanya kelas yang duduk di ruangan itu.
4. **Menegur**: siswa dengan satu pelanggaran ditandai **Perlu ditegur** dan ditampilkan paling atas, disertai bunyi dan notifikasi bila bunyi dinyalakan, karena pelanggaran berikutnya langsung mengirim jawaban siswa. Sejak S15 batasnya per room: setiap siswa yang sedang mengerjakan dan punya pelanggaran ditandai Perlu ditegur, dan yang tinggal satu pelanggaran lagi ditandai **Kesempatan terakhir** di urutan teratas (FR-74).
5. **Room ditutup**: saat guru menutup room, room itu bertanda Ditutup, siswa yang masih mengerjakan tercatat "Sudah mengirim · Room ditutup", yang belum mulai "Tidak mengerjakan", dan room itu berhenti diperbarui. Nilai dan rekap tetap hanya dilihat guru pemilik room.
6. **HP**: tampilan utama dirancang untuk laptop; di HP tabel menjadi kartu per siswa dan filter dibuka lewat tombol Filter.

## 6. User flow siswa

### 6.1 Mengerjakan ujian

```mermaid
flowchart LR
  A[Login] --> B[Input Room ID<br/>atau buka link]
  B --> C{Valid?}
  C -- tidak --> X[Room tidak tersedia /<br/>Kamu sudah mengerjakan]
  C -- ya --> D[Halaman info]
  D --> E[Mulai: timer server berjalan]
  E --> F[Mengerjakan<br/>autosave per jawaban]
  F --> G{Terkirim karena}
  G -->|Kirim manual| H[Menunggu hasil]
  G -->|Waktu habis| H
  G -->|Pelanggaran fokus mencapai batas room| H
  G -->|Guru menutup room| H
  H --> I[Room ditutup:<br/>nilai tampil di Riwayat]
```

Siswa hanya punya satu kesempatan per room; gangguan kecil diberi kesempatan lanjut, dan nilai baru tampil setelah room ditutup.

1. **Login**: siswa masuk dengan username dan password yang dibuat super admin sekolah.
2. **Masuk room**: input Room ID di kolom Kode Ruang Ujian pada dashboard, atau buka link dari guru. Jika belum login, siswa diarahkan ke login lalu kembali ke room.
3. **Validasi**: room harus ada, Aktif, dan belum pernah dikerjakan siswa. Jika tidak, tampil "Room tidak tersedia" atau "Kamu sudah mengerjakan ujian ini".
4. **Halaman info**: nama ujian, mata pelajaran, jumlah soal, durasi, dan aturan mode fokus (termasuk batas pelanggaran room, FR-70). Klik **Mulai** untuk memulai timer.
5. **Mengerjakan**: siswa bebas pindah soal dan mengubah jawaban; setiap pilihan tersimpan ke server.
6. **Gangguan**: keluar tab pertama kali memunculkan peringatan. Jika koneksi putus, siswa bisa masuk lagi dan lanjut dengan sisa waktu.
7. **Terkirim**: jawaban terkirim saat siswa klik Kirim (dengan konfirmasi), waktu habis, pelanggaran fokus mencapai batas room (bawaan: kedua), atau guru menutup room.
8. **Menunggu hasil**: di dashboard, ujian berstatus Menunggu hasil.
9. **Lihat nilai**: setelah guru menutup room, nilai 0–100 tampil untuk semua siswa sekaligus dan tersimpan di Riwayat Ujian pada dashboard, sehingga siswa bisa melihat kembali semua ujian dan nilainya kapan saja.

### 6.2 Melihat riwayat ujian dan nilai

Siswa melihat semua ujiannya di satu tempat, dan langsung tahu mana yang sudah ada nilainya.

1. **Dashboard**: kolom Kode Ruang Ujian di bagian atas, Riwayat Ujian di bawahnya.
2. **Filter status**: Semua, Nilai tersedia, Menunggu hasil, Tidak mengerjakan.
3. **Baris riwayat**: nama ujian, mata pelajaran, guru, tanggal dikerjakan, status, dan nilai.
4. **Nilai tersedia**: klik baris untuk melihat detail hasil: nilai, jumlah benar dari total soal, waktu mulai, dan waktu kirim. Kunci jawaban dan pembahasan tidak ditampilkan (di luar MVP).
5. **Menunggu hasil**: klik baris menampilkan pesan "Nilai akan tampil setelah guru menutup ujian."
6. **Tidak mengerjakan**: baris tampil tanpa tanggal dan nilai; siswa menghubungi guru jika perlu ujian susulan.

## 6A. User flow super admin

Super admin adalah pengelola instalasi LMS di sekolahnya: identitas sekolah, akun guru dan siswa, kelas, dan mata pelajaran semuanya diatur dari dashboard-nya. Guru dan siswa hanya mengikuti pengaturan tersebut.

```mermaid
flowchart TB
  subgraph Awal["Sekali di awal · urutan wajib"]
    A1[Setup awal<br/>kode setup, nama sekolah, akun super admin] --> A2[Login sebagai super admin]
    A2 --> A3[Atur profil & tampilan sekolah<br/>logo opsional]
    A3 --> A4[Buat kelas & mata pelajaran]
    A4 --> A5[Buat akun guru<br/>username + password dari super admin]
    A5 --> A6[Tetapkan guru pengampu]
    A6 --> A7[Buat akun siswa]
    A7 --> A8[Sekolah siap memakai LMS]
  end
  subgraph Rutin["Rutin · setelah sekolah berjalan"]
    R1[Guru/siswa minta ubah password] --> R2[Super admin mengisi password baru] --> R3[Sampaikan password baru ke pengguna]
    R4[Perubahan data:<br/>siswa baru/pindah kelas, guru baru,<br/>akun keluar dinonaktifkan,<br/>kelas/mapel lama diarsipkan]
  end
```

Urutan setup awal wajib diikuti: akun siswa butuh kelas, dan pengampu butuh akun guru serta mapel.

### 6A.1 Setup awal (sekali, berurutan)

1. **Setup awal**: saat LMS pertama kali dibuka setelah dipasang, operator memasukkan kode setup, nama sekolah, dan data akun super admin pertama (FR-51).
2. **Login**: super admin masuk dengan akun tersebut dan melihat dashboard: jumlah guru aktif, siswa aktif, kelas, dan room yang sedang aktif (FR-41).
3. **Profil dan tampilan sekolah**: isi logo (opsional), warna utama, profil sekolah, serta latar dan teks sambutan halaman login. Semuanya langsung tampil di layar guru dan siswa (FR-49, FR-50).
4. **Kelas dan mata pelajaran**: buat kelas (mis. 7A) dan mata pelajaran (FR-42).
5. **Akun guru**: tambah guru dengan nama, username, dan password yang ditentukan super admin, lalu sampaikan ke guru (FR-43).
6. **Guru pengampu**: tetapkan guru untuk tiap mata pelajaran dan kelas, supaya guru hanya bisa membuat room untuk kelas yang dia ajar (FR-42).
7. **Akun siswa**: tambah siswa dengan nama, NISN (opsional, bisa diisi kemudian), kelas, username, dan password yang ditentukan super admin (FR-44).
8. **Siap dipakai**: guru bisa membuat room, siswa bisa login.

### 6A.2 Pekerjaan rutin

1. **Permintaan ubah password**: guru atau siswa menghubungi super admin di luar sistem. Super admin mencari akunnya, klik Reset Password, mengisi password baru, lalu menyampaikannya (FR-45).
2. **Siswa baru atau pindah kelas**: tambah akun baru, atau ubah kelas siswa; hasil ujian lama tetap tercatat dengan kelas saat mengerjakan.
3. **Guru baru atau pengampu berubah**: tambah akun guru, lalu atur ulang pengampu. Kelas atau mapel yang sudah tidak dipakai diarsipkan, bukan dihapus, supaya riwayat nilai tetap utuh.
4. **Akun keluar** (lulus, pindah sekolah, guru berhenti): nonaktifkan akun. Akun tidak bisa login, tetapi riwayat dan nilainya tetap tersimpan (FR-47). Jika guru masih punya room Aktif, room itu ditutup otomatis setelah super admin mengonfirmasi.
5. **Pantau dashboard** untuk melihat jumlah pengguna aktif dan room yang sedang berjalan.
6. **Akun pengawas** (pasca-MVP): untuk staf yang bukan guru, tambah akun pengawas dengan nama, username, dan password yang ditentukan super admin (FR-54). Guru yang bertugas mengawasi tidak perlu akun tambahan.

## 7. Kebutuhan fungsional

### 7.1 Room ujian (guru)

| ID | Kebutuhan |
| --- | --- |
| FR-01 | Guru membuat room dengan: nama ujian, mata pelajaran, kelas sasaran (opsional, boleh lebih dari satu; tidak membatasi akses), tanggal-jam mulai, tanggal-jam tutup, durasi pengerjaan (menit), dan **Pembukaan** (opsional, maks 1.000 karakter): penjelasan untuk siswa yang tampil di halaman info sebelum Mulai, ikut tersalin saat room diduplikat. |
| FR-02 | Tanggal mulai dan tutup hanya ditampilkan sebagai informasi; tidak membuka atau menutup room secara otomatis. |
| FR-03 | Durasi dihitung per siswa sejak siswa klik **Mulai**. |
| FR-04 | Guru memilih opsi pengacakan: acak urutan soal (on/off) dan acak urutan opsi jawaban (on/off). |
| FR-05 | Status room: **Draf** → **Aktif** → **Ditutup**. Guru mengubah status secara manual. |
| FR-06 | Room hanya bisa diaktifkan jika berisi minimal 1 soal dan setiap soal punya kunci jawaban. |
| FR-07 | Soal tidak bisa diubah setelah room pernah aktif, supaya nilai antarsiswa tetap adil (asumsi). |
| FR-08 | Saat room disimpan pertama kali, sistem membuat Room ID unik (usulan: 6 karakter huruf kapital dan angka, tanpa karakter mirip seperti O/0 dan I/1) dan link room. |
| FR-09 | Guru bisa menyalin Room ID dan link room dengan satu klik. |
| FR-10 | Guru bisa menduplikasi room (untuk remedial atau kelas lain) menjadi room Draf baru dengan Room ID baru. |
| FR-68 | (Pasca-MVP, S15) Guru menentukan **batas pelanggaran fokus** per room: 2 sampai 10, bawaan 2. Jawaban siswa dikirim otomatis saat pelanggarannya mencapai batas itu. Batas ikut tersalin saat room diduplikat. |
| FR-69 | (Pasca-MVP, S15) Saat room Aktif, guru bisa **menaikkan** batas pelanggaran dan langsung berlaku untuk siswa yang sedang mengerjakan. Batas tidak bisa diturunkan setelah room aktif, dan tidak bisa diubah setelah room Ditutup. |

### 7.2 Soal (guru)

| ID | Kebutuhan |
| --- | --- |
| FR-11 | Setiap soal berisi: teks soal, gambar soal (opsional), 2–5 opsi jawaban, tepat satu kunci jawaban. |
| FR-12 | Setiap opsi jawaban berisi teks dan/atau gambar. |
| FR-13 | Guru bisa menambah, mengubah, menghapus, dan mengurutkan soal selama room masih Draf. |
| FR-14 | Upload gambar: JPG/PNG/WebP. Gambar dikompres otomatis supaya hemat storage dan kuota internet: dikecilkan di browser sebelum diunggah, lalu dikompres ulang di server. Kompresi memakai library open source yang sudah teruji, bukan buatan sendiri. Gambar disimpan di disk lokal server (MVP). Batas ukuran dan detail teknis di TRD. |
| FR-15 | Guru bisa melihat pratinjau room seperti tampilan siswa. |

### 7.3 Akses siswa

| ID | Kebutuhan |
| --- | --- |
| FR-16 | Dashboard siswa punya kolom input **Kode Ruang Ujian**. |
| FR-17 | Link room membuka room langsung jika siswa sudah login; jika belum, siswa diarahkan ke login lalu kembali ke room. |
| FR-18 | Room bisa dimasuki hanya jika: Room ID ada, status Aktif, akun siswa aktif, dan siswa belum pernah mengerjakan room itu. |
| FR-19 | Jika syarat FR-18 tidak terpenuhi karena room tidak ada, belum aktif, atau sudah ditutup, tampilkan pesan "Room tidak tersedia". |
| FR-20 | Jika siswa sudah pernah submit, tampilkan pesan "Kamu sudah mengerjakan ujian ini". |
| FR-21 | Sebelum mulai, siswa melihat halaman info: nama ujian, mata pelajaran, jumlah soal, durasi, Pembukaan dari guru (bila diisi, FR-01), dan aturan ujian (mode fokus, 1x kesempatan). Tombol **Mulai** memulai timer. |

### 7.4 Pengerjaan (siswa)

| ID | Kebutuhan |
| --- | --- |
| FR-22 | Siswa bisa pindah antarsoal, mengubah jawaban, dan melihat navigasi nomor soal (sudah dijawab / belum). |
| FR-23 | Setiap jawaban yang dipilih langsung tersimpan ke server (autosave). |
| FR-24 | Timer hitung mundur tampil terus dan mengikuti waktu server, bukan jam perangkat. |
| FR-25 | Tombol **Kirim Jawaban** dengan konfirmasi; konfirmasi menyebutkan jumlah soal yang belum dijawab. |
| FR-26 | Jawaban terkirim otomatis jika: waktu habis, pelanggaran fokus mencapai batas room (bawaan: pelanggaran kedua, FR-68), atau guru menutup room. |
| FR-70 | (Pasca-MVP, S15) Siswa melihat batas pelanggaran room di halaman info sebelum Mulai, dan setiap peringatan menyebut hitungannya ("Pelanggaran 2 dari 5"). Peringatan terakhir sebelum batas berbunyi lebih tegas. Bila guru memberi amnesti, siswa diberi tahu bahwa hitungannya mulai lagi dari 0. |
| FR-27 | Setelah submit, siswa melihat pesan "Jawaban terkirim. Nilai akan tampil setelah guru menutup ujian." |

### 7.5 Penilaian & hasil

| ID | Kebutuhan |
| --- | --- |
| FR-28 | Nilai = jumlah benar ÷ jumlah soal × 100, bobot setiap soal sama. Soal tidak dijawab dihitung salah. |
| FR-29 | Nilai dihitung otomatis oleh server saat submit. |
| FR-30 | Nilai siswa baru tampil setelah room berstatus Ditutup, serentak untuk semua siswa. |
| FR-31 | Dashboard siswa menampilkan Riwayat Ujian di bawah kolom Kode Ruang Ujian: semua room yang pernah dia kerjakan, ditambah room yang menjadikan kelasnya sebagai kelas sasaran, sudah ditutup, tetapi tidak dia kerjakan. Urutan terbaru di atas, dengan status Menunggu hasil, Nilai tersedia, atau Tidak mengerjakan. |
| FR-36 | Setiap baris riwayat memuat: nama ujian, mata pelajaran, nama guru, tanggal dikerjakan, status, dan nilai. Nilai hanya tampil jika guru sudah menutup room; sebelum itu tertulis "Menunggu hasil". Untuk status Tidak mengerjakan, kolom tanggal dan nilai berisi "–". Riwayat tetap tersimpan walau room sudah lama ditutup. |
| FR-37 | Riwayat Ujian bisa difilter berdasarkan status: Semua, Nilai tersedia, Menunggu hasil, Tidak mengerjakan. |
| FR-38 | Detail hasil siswa menampilkan nilai, jumlah benar dari total soal, waktu mulai, dan waktu kirim. Kunci jawaban tidak ditampilkan. |

### 7.6 Rekap (guru)

| ID | Kebutuhan |
| --- | --- |
| FR-32 | Halaman rekap per room: rata-rata nilai, jumlah siswa yang mengerjakan dari total peserta, nilai tertinggi, nilai terendah. |
| FR-33 | Tabel siswa: nama, kelas, nilai, jumlah benar, status, cara submit, jumlah pelanggaran fokus; bisa diurutkan berdasarkan nilai. |
| FR-34 | Rekap bisa dilihat saat room masih Aktif (pemantauan) dan setelah Ditutup. |
| FR-35 | Unduh rekap sebagai file Excel (`.xlsx`, bisa dibuka di Excel, WPS, LibreOffice, dan Google Sheets) berisi kolom: Nama, NISN, Kelas, Nilai, Jumlah Benar, Jumlah Soal, Waktu Mulai, Waktu Submit, Cara Submit, Jumlah Pelanggaran. Siswa peserta yang tidak mengerjakan tetap tercantum dengan status "Tidak mengerjakan". |
| FR-39 | Halaman Daftar Room guru: nama ujian, mata pelajaran, kelas, status, progres (sudah mengirim dari total peserta), dan rata-rata nilai; bisa difilter berdasarkan status dan mata pelajaran. |
| FR-40 | Tab Progres menampilkan status tiap siswa peserta (Belum mulai / Sedang mengerjakan + sisa waktu / Sudah mengirim) dan diperbarui otomatis berkala (usulan setiap 30 detik). |
| FR-71 | (Pasca-MVP, S15) Di tab Progres room Aktif miliknya, tiap baris siswa yang memenuhi syarat punya tombol **Amnesti**; guru bisa memberi amnesti ke satu siswa yang sedang mengerjakan dan punya pelanggaran: hitungan pelanggarannya kembali 0 dan mulai dari awal. Ada konfirmasi sebelum amnesti diberikan, boleh diberikan lebih dari sekali, dan setiap amnesti tercatat. |
| FR-72 | (Pasca-MVP, S15) Amnesti untuk siswa yang ujiannya **sudah terkirim karena pelanggaran fokus** membuka kembali ujiannya: siswa masuk lagi lewat Room ID atau link dan melanjutkan dengan jawaban tersimpan dan sisa waktunya. Waktu tidak ditambah. Hanya bisa selama room masih Aktif dan waktu siswa itu belum habis; ujian yang dikirim siswa sendiri, terkirim karena waktu habis, atau karena room ditutup tidak bisa dibuka kembali. |
| FR-73 | (Pasca-MVP, S15) Amnesti tidak menghapus riwayat: tab Progres, rekap, dan unduhan `.xlsx` menampilkan **total** pelanggaran sepanjang ujian dan **jumlah amnesti** tiap siswa (kolom baru Amnesti di `.xlsx`). |

### 7.6A Ekspor soal ke kertas (guru, pasca-MVP, S21)

Banyak sekolah belum punya perangkat atau jaringan yang cukup untuk ujian daring, jadi ujian di kertas tetap menjadi pilihan utama. Guru yang sudah menulis soal di room (sendiri atau dengan bantuan AI) bisa mengunduhnya sebagai naskah siap cetak. Nomor FR-75 s.d. FR-106 dipakai PRD asisten AI, jadi bagian ini mulai dari FR-107.

| ID | Kebutuhan |
| --- | --- |
| FR-107 | Guru pemilik room bisa mengekspor **semua soal yang tersimpan di room** menjadi naskah siap cetak, baik soal yang ditulis sendiri maupun soal dari AI yang sudah diterima dan disimpan. Draf AI yang belum disimpan tidak ikut. Tersedia di semua status room (Draf, Aktif, Ditutup). Pengawas dan guru dalam mode pengawas tidak bisa mengekspor. |
| FR-108 | Pilihan format: **PDF** (siap cetak) atau **Word `.docx`** (bisa disunting dulu di Word, WPS, LibreOffice, atau Google Docs). Ukuran kertas A4. Pilihan tata letak: **1 kolom** (bawaan) atau **2 kolom** (hemat kertas). |
| FR-109 | Isi naskah: kop sekolah (logo, nama, alamat, telepon, NPSN dari Profil Sekolah; yang kosong tidak ditampilkan), judul room, Mata Pelajaran (mapel room, yaitu mapel yang diampu guru), nama guru, jumlah soal, waktu, baris "Hari, tanggal" kosong, kotak identitas siswa berisi **Nama** dan **Kelas** yang dikosongkan untuk ditulis tangan, satu kalimat petunjuk tetap, lalu soal bernomor dengan opsi berhuruf A sampai E. Kelas sasaran room tidak dicetak. Pembukaan room tidak dicetak. |
| FR-110 | Urutan soal dan opsi mengikuti urutan yang disusun guru; pengaturan acak soal dan acak opsi tidak berlaku di kertas. Gambar soal dan gambar opsi ikut dicetak. Satu soal (teks, gambar, dan opsinya) tidak terpotong ke halaman atau kolom berikutnya. Opsi pendek disusun mendatar, opsi panjang atau bergambar disusun ke bawah. Setiap halaman punya catatan kaki berisi judul room, mapel, dan "Halaman X dari Y". |
| FR-111 | **Kunci jawaban** bisa disertakan (bawaan: ikut) atau tidak. Kunci dicetak di halaman terakhir yang terpisah, bertanda "DOKUMEN GURU", berisi tabel nomor dan huruf kunci serta pedoman penilaian (nilai = jumlah benar ÷ jumlah soal × 100, sama dengan penilaian otomatis). Soal Draf yang belum punya kunci ditulis dengan tanda strip. |
| FR-112 | Room tanpa soal: tombol Ekspor soal nonaktif dengan alasannya. Bila editor soal masih punya perubahan yang belum tersimpan, perubahan disimpan dulu sebelum dialog ekspor terbuka. Bila gambar gagal dimuat atau file gagal dibuat, guru mendapat pesan gagal dan bisa mencoba lagi; tidak ada file setengah jadi. |
| FR-113 | PDF memakai huruf yang ditanam di file supaya tampil sama di semua perangkat. Huruf itu mencakup Latin, Yunani, Kiril, dan simbol matematika umum. Bila soal memuat aksara di luar itu (misalnya Arab, Jawa, Han, atau emoji), pilihan PDF dinonaktifkan dengan menyebut nomor soalnya, dan guru diarahkan memakai Word `.docx`. |

Di luar cakupan S21: paket soal berbeda (A/B) dengan urutan diacak, lembar jawaban terpisah, ukuran kertas selain A4, ekspor rumus LaTeX (menunggu S17), dan impor soal dari file.

### 7.7 Super admin

| ID | Kebutuhan |
| --- | --- |
| FR-41 | Dashboard super admin: jumlah guru aktif, siswa aktif, kelas, dan room yang sedang aktif di sekolahnya. |
| FR-42 | Super admin membuat, mengubah, dan mengarsipkan kelas serta mata pelajaran (hapus permanen hanya jika belum pernah dipakai), dan menetapkan guru pengampu. |
| FR-43 | Super admin membuat, mengubah, menonaktifkan, dan mereset password akun guru; password ditentukan oleh super admin. |
| FR-44 | Super admin membuat, mengubah (termasuk pindah kelas), menonaktifkan, dan mereset password akun siswa (password ditentukan super admin); NISN disimpan sebagai data siswa dan **opsional** (boleh dikosongkan saat tambah, diisi kemudian lewat Ubah). |
| FR-45 | Hanya super admin yang bisa membuat atau mengubah akun; guru dan siswa tidak punya menu ganti password. |
| FR-46 | Username unik dalam satu instalasi. |
| FR-47 | Akun nonaktif tidak bisa login; riwayat dan nilainya tetap tersimpan. |
| FR-48 | Impor akun siswa massal dari file (pasca-MVP, draf S14): super admin mengunggah template `.xlsx` berisi Nama, NISN (boleh kosong), dan Kelas, maksimal 1.000 siswa per file. Kelas harus sudah ada dan aktif. |
| FR-65 | (Draf S14) Sistem mengusulkan username dan password tiap siswa: username dari nama seperti di form siswa, dan bila kembar diberi angka (`nada.handayani2`); password = NISN bila NISN sah (10 digit dan tidak dipakai siswa lain), selain itu nama depan + angka acak, minimal 8 karakter. NISN yang tidak sah dikosongkan dan ditandai "NISN perlu dicek", tidak ditambal. |
| FR-66 | (Draf S14) Sebelum menyimpan, super admin melihat pratinjau semua baris beserta masalahnya dan bisa mengubah username, password, NISN, dan kelas per baris. Tidak ada akun yang dibuat sebelum super admin menekan simpan. |
| FR-67 | (Draf S14) Setelah impor, super admin mengunduh Daftar akun (nama, username, password, per kelas) satu kali di layar itu. Setelah halaman ditinggalkan, password hanya bisa direset. |
| FR-49 | Halaman Pengaturan Sekolah: nama sekolah (wajib), logo (opsional; tanpa logo tampil inisial sekolah), warna utama, profil sekolah (NPSN, alamat, kontak, nama kepala sekolah), gambar latar dan teks sambutan halaman login. Favicon dibuat otomatis dari logo. |
| FR-50 | Identitas sekolah tampil di halaman login, header semua halaman, dan judul tab browser. Guru dan siswa tidak bisa mengubahnya. |
| FR-51 | Setup awal (first-run): saat pertama kali dibuka setelah instalasi, LMS meminta nama sekolah dan data akun super admin pertama. Setelah selesai, halaman setup tidak bisa diakses lagi. |
| FR-52 | Hanya ada satu akun super admin per instalasi. Super admin tidak bisa menonaktifkan akunnya sendiri. Jika lupa password, operator server memulihkannya lewat perintah di server. |
| FR-53 | Password yang diisi super admin minimal 8 karakter; sistem menolak yang lebih pendek dengan pesan "Password minimal 8 karakter." Setelah akun dibuat, password tampil sekali di layar super admin untuk disampaikan ke pengguna; setelah itu hanya bisa direset. |

### 7.8 Pengawas & mode pengawas (pasca-MVP)

| ID | Kebutuhan |
| --- | --- |
| FR-54 | Super admin membuat, mengubah, menonaktifkan/mengaktifkan kembali, dan mereset password akun pengawas (nama, username, password ditentukan super admin, minimal 8 karakter); data login tampil sekali setelah akun dibuat. Peran akun tidak bisa diubah. Dashboard super admin menampilkan jumlah pengawas aktif. |
| FR-55 | Pengawas (dan guru lewat Mode pengawas) menambahkan room yang diawasi lewat pop-up **Tambah room** berisi Room ID. Bisa lebih dari satu room (maks 10). Hanya room Aktif yang bisa ditambahkan; selain itu tampil "Room tidak tersedia". Daftar room tersimpan di perangkat itu; menghapus room dari daftar meminta konfirmasi dan tidak memengaruhi ujian. |
| FR-56 | Semua siswa dari room yang diawasi tampil di satu tabel: Nama siswa, Kelas, Room ID, Ujian, Status (Perlu ditegur / Sedang mengerjakan / Belum mulai / Sudah mengirim / Tidak mengerjakan), Waktu (sisa waktu dari jam server atau waktu kirim + cara kirim), dan Pelanggaran (jumlah, jenis, jam kejadian, catatan keluar halaman). Kartu room menampilkan nama room dan jumlah siswa yang sudah masuk. Nama panjang dipotong dan bisa dibaca utuh saat disorot. |
| FR-57 | Pengawas tidak bisa melihat nilai, jumlah benar, NISN, soal, atau jawaban siswa, dan tidak punya aksi apa pun terhadap siswa atau room. Hal yang sama berlaku untuk guru di mode pengawas, termasuk untuk room miliknya sendiri. |
| FR-58 | Urutan tabel: Perlu ditegur (siswa sedang mengerjakan dengan satu pelanggaran), lalu Sedang mengerjakan (sisa waktu terkecil dulu), Belum mulai, Sudah mengirim, Tidak mengerjakan. |
| FR-59 | Perubahan status dan pelanggaran tampil hampir seketika (target ≤ 2 detik setelah tercatat di server) tanpa memuat ulang halaman. |
| FR-60 | Jika pembaruan seketika gagal, dashboard tetap berjalan dengan pembaruan berkala tiap 10 detik dan menampilkan status koneksinya (Langsung / Menyambung ulang… / Diperbarui tiap 10 detik). |
| FR-61 | Bunyi peringatan dan notifikasi "{nama} perlu ditegur" muncul setiap ada pelanggaran baru dari siswa yang sedang tampil (lolos filter). Bunyi bisa dinyalakan/dimatikan dan diingat di perangkat itu. |
| FR-62 | Header kolom Kelas, Room ID, Ujian, dan Status punya filter berupa dropdown dengan kolom cari dan pilihan ganda; filter aktif tampil sebagai chip yang bisa dihapus; ada pencarian nama siswa. Di HP, filter dibuka lewat tombol Filter dalam bottom sheet. Tidak ada filter cepat terpisah. |
| FR-63 | Guru membuka mode pengawas dari menu **Mode pengawas** (HP: item "Pengawas" di menu bawah) atau banner di Daftar Room, tetap di tampilan guru, dengan dashboard yang sama seperti pengawas. Room milik guru itu sendiri diberi tanda "Room milikmu · Buka halaman room". |
| FR-64 | Jika guru menutup room yang sedang diawasi, room itu bertanda **Ditutup** ("Ditutup guru {jam} · tidak diperbarui lagi"), siswa yang masih mengerjakan menjadi "Sudah mengirim · Room ditutup", siswa yang belum mulai menjadi "Tidak mengerjakan", dan room itu tidak diperbarui lagi. Pemantau bisa menghapusnya dari daftar. |
| FR-74 | (Pasca-MVP, S15) Dashboard pengawas menampilkan pelanggaran sebagai hitungan terhadap batas room ("2 dari 5"). Perlu ditegur berlaku untuk setiap siswa yang sedang mengerjakan dan punya pelanggaran; di room dengan batas di atas 2, siswa yang tinggal satu pelanggaran lagi sebelum batas ditandai **Kesempatan terakhir** dan tampil paling atas (menyesuaikan FR-58 dan FR-61); di room dengan batas bawaan 2 tampilannya tetap Perlu ditegur seperti sebelumnya. Pengawas tetap tidak bisa memberi amnesti atau mengubah batas (FR-57). |

## 8. Aturan bisnis & edge case

### 8.1 Mode fokus (anti pindah tab)

Aplikasi web tidak bisa mencegah siswa membuka tab atau aplikasi lain. Yang bisa dilakukan: mendeteksi saat siswa meninggalkan halaman ujian, lalu bereaksi.

1. Aturan mode fokus ditampilkan di halaman info sebelum siswa klik **Mulai**.
2. Yang dihitung pelanggaran: pindah tab, minimize browser, pindah aplikasi (di HP), atau jendela browser kehilangan fokus lebih dari 2 detik (usulan, untuk menyaring popup sistem sesaat). Menutup tab atau reload tidak dihitung (lihat 8.2 poin 6).
3. **Pelanggaran pertama**: saat siswa kembali, muncul peringatan "Kamu meninggalkan halaman ujian. Jika terjadi sekali lagi, jawabanmu akan langsung dikirim." Timer tetap berjalan.
4. **Pelanggaran kedua**: jawaban langsung dikirim dengan cara submit "Pelanggaran fokus".
5. Setiap pelanggaran dicatat (waktu dan jenis) dan jumlahnya tampil di rekap guru.

**Perubahan pasca-MVP (S15, diputuskan 2026-11-23).** Uji di kelas menunjukkan batas tetap dua pelanggaran terlalu ketat: notifikasi, dialog sistem, dan salah sentuh membuat siswa tertutup tanpa berniat curang. Karena itu:

6. Batas pelanggaran **ditentukan guru per room**, 2 sampai 10, bawaan 2 (FR-68). Poin 3 dan 4 di atas adalah perilaku untuk batas bawaan. Untuk batas lebih besar, tiap pelanggaran di bawah batas memunculkan peringatan berisi hitungan ("Pelanggaran 2 dari 5"), pelanggaran tepat sebelum batas memakai peringatan di poin 3, dan pelanggaran yang mencapai batas mengirim jawaban.
7. Selama room Aktif guru boleh menaikkan batas, tetapi tidak menurunkannya (FR-69).
8. Guru pemilik room bisa memberi **amnesti** per siswa dari tab Progres (FR-71, FR-72): hitungan kembali 0; bila ujian siswa itu sudah terkirim karena pelanggaran fokus, ujiannya dibuka kembali dengan jawaban tersimpan dan sisa waktu yang ada, tanpa tambahan waktu.
9. Amnesti tidak menghapus catatan. Rekap guru menampilkan total pelanggaran dan jumlah amnesti (FR-73).
10. Siswa yang diam di halaman ujian tidak melanggar. Layar HP yang mati sendiri dihitung seperti meninggalkan halaman, jadi selama ujian berjalan aplikasi menahan layar tetap menyala di browser yang mendukung. Mematikan layar dengan tombol power tetap terhitung.

### 8.2 Koneksi putus atau browser tertutup

1. Jawaban tersimpan di server setiap kali dipilih (FR-23), jadi tidak ada jawaban yang hilang.
2. Timer tetap berjalan di server selama koneksi putus.
3. Siswa boleh masuk lagi (login ulang, input Room ID atau buka link) dan melanjutkan dengan jawaban tersimpan, selama waktunya belum habis dan room masih Aktif.
4. Jika siswa tidak kembali, server mengirim jawaban otomatis saat waktunya habis, dengan cara submit "Waktu habis".
5. Jika siswa terputus saat mengirim jawaban, tampilkan status "Menyimpan…" dan coba ulang; jawaban yang belum tersimpan di server tidak dihitung.
6. Menutup tab **tidak** dihitung sebagai pelanggaran fokus (keputusan PM S6): aplikasi tidak bisa membedakan reload/F5 dari menutup tab, dan poin 3 menjamin siswa boleh lanjut. Kejadiannya tetap dicatat dan tampil di rekap guru sebagai catatan, bukan pelanggaran. Selama ujian berjalan, browser menampilkan dialog konfirmasi bawaannya saat siswa mencoba menutup tab atau memuat ulang halaman, sebagai pengingat agar tidak keluar tanpa sengaja (tidak semua browser HP mendukung).

### 8.3 Edge case lain

| Kondisi | Perilaku sistem |
| --- | --- |
| Guru menutup room saat siswa masih mengerjakan | Jawaban tersimpan langsung dikirim, cara submit "Room ditutup"; siswa melihat pesan ujian telah ditutup. |
| Siswa membuka room yang sama di dua tab/perangkat | Hanya sesi terakhir yang aktif; sesi lama diberi pesan "Ujian dibuka di tempat lain" dan dikunci. Timer tetap satu. |
| Siswa klik Mulai lalu tidak menjawab apa pun | Nilai 0 setelah waktu habis. |
| Guru menonaktifkan room yang belum pernah dikerjakan | Kembali ke status Draf (asumsi). |
| Jam perangkat siswa salah | Tidak berpengaruh; timer dan waktu submit memakai waktu server. |
| Siswa keberatan (mis. terputus lama, pelanggaran tidak disengaja) | Ditangani manual oleh guru, misalnya dengan menduplikasi room untuk remedial (FR-10). Sejak S15, pelanggaran tidak disengaja ditangani dengan amnesti selama room masih Aktif dan waktu siswa belum habis (FR-71, FR-72). |
| Guru memberi amnesti ke siswa yang waktunya sudah habis, atau yang mengirim sendiri | Ditolak dengan pesan bahwa amnesti tidak bisa diberikan; tombol Amnesti tidak tampil untuk siswa itu. |
| Guru menutup room tepat saat memberi amnesti | Salah satu menang: bila room sudah Ditutup, amnesti ditolak; bila amnesti lebih dulu, ujian yang dibuka kembali langsung terkirim lagi dengan cara submit "Room ditutup". |
| Siswa yang ujiannya dibuka kembali tidak masuk lagi | Jawaban tersimpannya dikirim otomatis saat waktunya habis ("Waktu habis"). |
| Akun siswa dipindah kelas setelah mengerjakan | Hasil tetap tercatat di room dengan kelas saat mengerjakan. |
| Siswa dari luar kelas sasaran memasukkan Room ID | Boleh masuk dan mengerjakan; tercatat di rekap dengan kelasnya sendiri. |
| Beberapa pengawas memantau room yang sama | Boleh; semua melihat data yang sama. |
| Satu ruang fisik berisi siswa dari beberapa room / satu room tersebar di beberapa ruang | Pengawas menambahkan semua room terkait lalu memfilter berdasarkan kelas. |
| Guru menutup room yang sedang diawasi | Room bertanda Ditutup; siswa yang mengerjakan tercatat Sudah mengirim · Room ditutup (FR-64). |
| Akun pengawas dinonaktifkan saat sedang memantau | Dashboard berhenti dan pengawas diarahkan ke halaman akun nonaktif. |
| Siswa menutup tab lalu kembali | Tampil sebagai catatan "Keluar halaman" di kartu siswa, bukan pelanggaran (8.2 poin 6). |

## 9. Kebutuhan non-fungsional & keamanan

| Area | Kebutuhan |
| --- | --- |
| Instalasi | Satu instalasi untuk satu sekolah, dipasang sendiri oleh pembeli di VPS atau cloud. Perlu paket instalasi dan panduan pemasangan; konfigurasi (database, domain) lewat file environment; gambar disimpan di disk lokal server. Detail teknis di TRD. |
| Kunci jawaban | Tidak pernah dikirim ke browser siswa; penilaian hanya di server. |
| Password | Password default dibuat super admin dan tidak bisa diganti pengguna sendiri. Sistem menolak password yang terlalu pendek (< 8 karakter). Password disimpan dalam bentuk hash dan tidak pernah dikirim balik oleh server. |
| Waktu | Timer, waktu mulai, dan waktu submit memakai jam server. |
| Perangkat | Web responsif, berjalan di Chrome Android dan desktop; tampilan HP diprioritaskan untuk siswa. |
| Jaringan | Halaman ujian ringan; gambar dikompres; autosave tahan koneksi lambat dan putus-sambung. |
| Beban | Target 1.000 siswa mengerjakan serentak per instalasi; spesifikasi server minimum 2 vCPU, 2 GB RAM, 40 GB (detail di TRD). |
| Audit | Catat log: mulai, setiap jawaban tersimpan, pelanggaran fokus, submit beserta caranya, aktif/tutup room oleh guru. |
| Privasi data | Data siswa (nama, NISN, nilai) hanya bisa dilihat guru pemilik room dan super admin sekolahnya. Pasca-MVP: pengawas dan guru di mode pengawas hanya melihat nama, kelas, status pengerjaan, dan pelanggaran fokus untuk room Aktif yang Room ID-nya mereka ketahui; tanpa NISN dan nilai. |

## 10. Asumsi & pertanyaan terbuka

**Asumsi yang dipakai di dokumen ini** (perlu dikonfirmasi):

- Room tidak dibatasi kelas: siswa mana pun yang tahu Room ID atau link bisa masuk; kelas sasaran hanya untuk rekap.
- Soal terkunci setelah room pernah aktif.
- Room yang sudah Ditutup tidak bisa diaktifkan lagi; untuk ujian ulang, guru menduplikasi room.
- Menutup tab **tidak** dihitung sebagai pelanggaran fokus, hanya dicatat untuk rekap guru (diputuskan S6; konfirmasi ulang bila ingin dihitung).
- Nilai ditampilkan sebagai bilangan bulat (dibulatkan ke terdekat).

**Pertanyaan terbuka**

- [ ] Apakah ada lisensi per sekolah?
- [ ] Apakah super admin perlu melihat rekap semua room di sekolahnya?
- [ ] Target angka untuk metrik di bagian 2.
- [ ] Target waktu rilis MVP.

Sudah diputuskan (detail di TRD): batas pelanggaran fokus diatur guru per room (2–10, bawaan 2) dan guru bisa memberi amnesti yang juga membuka kembali ujian yang tertutup karena pelanggaran (FR-68 s.d. FR-74, TRD ADR-19); super admin tidak memantau room lewat mode pengawas; dashboard pengawas membunyikan peringatan saat ada pelanggaran baru (FR-61); pengawas bisa mengawasi beberapa room sekaligus dalam satu tabel (FR-55, FR-56); password ditentukan super admin; room tidak dibatasi kelas; maks 100 soal per room dan durasi 5–240 menit; target 1.000 siswa serentak dengan server minimum 2 vCPU / 2 GB / 40 GB.

**Fase berikutnya (kandidat)**: analisis per soal, buka/tutup otomatis sesuai jadwal, tipe soal tambahan, bank soal, pembahasan untuk siswa.

