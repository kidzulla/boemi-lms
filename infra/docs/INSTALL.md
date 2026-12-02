# Panduan Instalasi Boemi LMS

Panduan ini untuk **operator sekolah** yang memasang Boemi LMS di server milik sekolah. Anda tidak perlu bisa memprogram; cukup bisa masuk ke server lewat SSH dan menyalin perintah. Setiap perintah di bawah dijalankan di server, bukan di laptop.

Satu instalasi Boemi LMS melayani **satu sekolah**. Yayasan dengan beberapa sekolah memasang satu server per sekolah.

---

## 1. Syarat server

| Kebutuhan | Minimum |
| --- | --- |
| CPU / RAM / disk | 2 vCPU, 2 GB RAM, 40 GB disk (target 1.000 siswa ujian bersamaan) |
| Sistem operasi | Ubuntu 22.04/24.04 LTS atau Debian 12, 64-bit (amd64 atau arm64) |
| Jaringan | IP publik, port 80 dan 443 terbuka |
| Domain | Satu nama domain/subdomain, mis. `ujian.smpnusantara1.sch.id` |
| Lainnya | Docker Engine + plugin Docker Compose, akses `sudo` |

Server tidak perlu memasang Rust, Node, atau PostgreSQL: semuanya sudah ada di dalam image Docker yang ditarik otomatis.

## 2. Mengarahkan domain

Di panel DNS penyedia domain, buat record **A** (dan **AAAA** bila server punya IPv6) yang mengarah ke IP publik server:

```
ujian.smpnusantara1.sch.id.   A   203.0.113.25
```

Tunggu sampai `ping ujian.smpnusantara1.sch.id` menjawab dari IP server (biasanya beberapa menit, paling lama 24 jam). Sertifikat HTTPS dibuat otomatis oleh aplikasi saat pertama menyala, jadi langkah ini harus selesai **sebelum** instalasi.

## 3. Menyiapkan server (sekali saja)

### 3.1 Swap 2 GB (pengaman RAM)

```bash
sudo fallocate -l 2G /swapfile && sudo chmod 600 /swapfile
sudo mkswap /swapfile && sudo swapon /swapfile
echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
```

### 3.2 Zona waktu dan jam

```bash
sudo timedatectl set-timezone Asia/Jakarta   # atau Asia/Makassar (WITA), Asia/Jayapura (WIT)
sudo timedatectl set-ntp true
```

Database selalu menyimpan waktu dalam UTC; zona waktu server hanya memengaruhi log dan jadwal backup.

### 3.3 Memasang Docker

```bash
curl -fsSL https://get.docker.com | sudo sh
docker compose version     # harus menampilkan versi, mis. v2.x
```

## 4. Instalasi

1. Unduh paket rilis `boemi-vX.Y.Z.zip` (dari halaman Releases repo Boemi LMS) ke server, lalu ekstrak ke folder tetap, misalnya `/opt/boemi`:

   ```bash
   sudo apt-get install -y unzip
   sudo unzip boemi-v1.0.0.zip -d /opt
   sudo mv /opt/boemi-v1.0.0 /opt/boemi
   cd /opt/boemi
   ```

2. Jalankan pemasang:

   ```bash
   sudo ./install.sh
   ```

   Pemasang akan:
   - memeriksa Docker, RAM (≥ 2 GB), dan disk (≥ 40 GB);
   - menanyakan **domain**, **email** (untuk sertifikat HTTPS Let's Encrypt), dan **zona waktu sekolah** (WIB/WITA/WIT, dipakai untuk jam di rekap nilai Excel);
   - membuat file `.env` berisi rahasia acak (password database, kunci tanda tangan gambar, token setup);
   - menarik image dan menyalakan tiga layanan: `web` (Caddy/HTTPS), `app` (aplikasi), `db` (PostgreSQL);
   - memasang **backup harian pukul 01.00 WIB**;
   - mencetak alamat wizard setup dan **token setup**.

3. Catat token setup yang tercetak. Bila terlewat, lihat lagi dengan `sudo grep SETUP_TOKEN /opt/boemi/.env`.

> File `.env` berisi rahasia. Jangan dikirim lewat chat/email dan jangan dihapus: tanpa file ini data tidak bisa dibuka. Simpan salinannya di tempat aman (mis. pengelola password sekolah).

## 5. Wizard setup (sekali per instalasi)

1. Buka `https://domain-anda/setup` di browser.
2. Isi **token setup**, **nama sekolah**, logo (opsional), lalu buat **akun super admin**: username dan password minimal 8 karakter.
3. Setelah selesai, token tidak berlaku lagi dan halaman setup menolak dibuka ulang.
4. Masuk sebagai super admin, lalu isi kelas, mapel, akun guru dan siswa, serta tampilan sekolah (warna, logo, teks sambutan login).

Hanya ada **satu** super admin per instalasi. Bila password super admin lupa, lihat bagian 10.

## 6. Memantau server

- **Menu Sistem** (login super admin → Sistem): versi terpasang, info versi baru, waktu backup terakhir (peringatan bila belum ada, gagal, atau lebih dari sehari), dan sisa disk (peringatan di atas 75%). Periksa sepekan sekali.
- **Cek versi baru:** sekali sehari aplikasi mengambil `latest.json` dari kanal rilis (`UPDATE_CHECK_URL` di `.env`, sudah terisi dari paket). Yang dikirim hanya nomor versi terpasang; tidak ada nama sekolah atau data lain. Server tanpa akses internet keluar akan menampilkan "Gagal memeriksa versi baru" dan aplikasi tetap berjalan normal. Matikan dengan `UPDATE_CHECK=false` lalu `sudo docker compose up -d`.
- **Uptime monitor:** daftarkan `https://domain-anda/health` di layanan pemantau gratis (mis. UptimeRobot, Better Stack) dengan interval 1 menit. Respons sehat: `{"status":"ok",...}` (HTTP 200). HTTP 503 berarti database bermasalah.
- **Status layanan:** `cd /opt/boemi && sudo docker compose ps`
- **Log aplikasi:** `sudo docker compose logs --tail 200 app`. Log dirotasi otomatis (maks ± 250 MB per layanan).
- **Metrik teknis** (latensi per endpoint, error, attempt berjalan, keterlambatan kirim otomatis, koneksi database) hanya bisa dibaca dari dalam server:

  ```bash
  sudo docker compose exec app curl -s localhost:9100/metrics
  ```

- **Disk:** `df -h /`. Segera bersihkan bila terpakai > 75% (lihat bagian 11).
- **Backup terakhir:** `ls -l /var/backups/boemi/`. File `last-success` berisi waktu backup terakhir yang berhasil; bila ada file `last-failure`, backup terakhir gagal (cek `/var/log/boemi-backup.log`).

### Asisten AI (opsional)

Super admin bisa menyambungkan satu penyedia AI (Claude, OpenAI, Gemini, atau endpoint Custom yang kompatibel dengan OpenAI) dari menu **Asisten AI**, memakai API key milik sekolah. Biaya ditagih penyedia langsung ke akun sekolah.

- **Akses internet keluar:** server harus bisa menghubungi penyedia lewat HTTPS (port 443). Tanpa itu uji koneksi menampilkan "Endpoint tidak bisa dihubungi" dan fitur lain tetap berjalan normal.
- **Yang dikirim ke penyedia:** hanya kelas, mata pelajaran, topik, dan pengaturan soal yang diisi guru. Nama dan data siswa, guru, sekolah, nilai, jawaban, dan identitas instalasi tidak pernah dikirim.
- **`AI_SECRET_KEY` di `.env`** mengenkripsi API key di database. `install.sh` membuatnya; `upgrade.sh` membuatnya sekali untuk instalasi lama dan tidak pernah menggantinya. Jangan diubah atau dihapus: API key tersimpan menjadi tidak terbaca.
- **Backup dan restore:** API key ikut backup dalam bentuk terenkripsi, jadi salinan `.env` wajib disimpan bersama backup. Restore ke server dengan `AI_SECRET_KEY` berbeda membuat status menjadi Bermasalah; super admin cukup mengisi ulang API key lalu uji koneksi.
- **Endpoint Custom** wajib `https://` dan tidak boleh mengarah ke jaringan lokal atau privat (mis. `192.168.x.x`, `localhost`).
- **Batas pemakaian:** jatah per guru per hari dan batas token per bulan diatur di halaman yang sama. Hari dan bulan dihitung menurut `REPORT_UTC_OFFSET`.

## 7. Backup

Backup otomatis berjalan setiap hari pukul 01.00 WIB. Untuk backup manual (mis. sebelum perubahan besar):

```bash
cd /opt/boemi && sudo ./backup.sh
```

Isi satu backup: `/var/backups/boemi/boemi-YYYYmmdd-HHMMSS/` dengan `db.dump` (database), `images.tar.gz` (gambar soal, logo), `VERSION`, `SHA256SUMS`. Di server hanya disimpan **2 backup terakhir** agar disk tidak penuh.

### 7.1 Salinan di luar server (sangat disarankan)

Bila server rusak atau hilang, backup yang hanya ada di server ikut hilang. Kirim salinan ke penyimpanan lain (object storage S3-compatible, sebaiknya di Indonesia) dengan `rclone`:

```bash
sudo apt-get install -y rclone
sudo rclone config        # buat remote, mis. "s3remote" ke penyedia object storage
```

**Enkripsi:** buat remote kedua bertipe `crypt` di atas remote tadi (mis. `boemicrypt` → `s3remote:boemi-backup`) dan simpan password crypt-nya di tempat aman. Lalu isi di `/opt/boemi/.env`:

```
BACKUP_RCLONE_REMOTE=boemicrypt:
```

Setiap backup harian akan disalin ke `…/daily/` (disimpan 7 terakhir) dan setiap Minggu juga ke `…/weekly/` (disimpan 4 terakhir). Konfigurasi rclone tersimpan di `/root/.config/rclone/rclone.conf`; simpan salinannya juga.

### 7.2 Uji restore

Sebulan sekali, coba pulihkan backup ke server sementara (VPS kecil, pasang dengan `install.sh` lalu `restore.sh`) untuk memastikan backup benar-benar bisa dipakai.

## 8. Memulihkan (restore)

> Restore **mengganti seluruh data saat ini** dengan isi backup. Lakukan di luar jam ujian.

```bash
cd /opt/boemi
sudo ./restore.sh /var/backups/boemi/boemi-20261117-180001
```

Ketik `PULIHKAN` untuk konfirmasi. Skrip memeriksa checksum, menghentikan aplikasi, membuat ulang database dari backup, memulihkan gambar, lalu menyalakan aplikasi lagi.

Backup dari salinan luar server: unduh dulu, mis. `sudo rclone copy boemicrypt:daily/boemi-20261117-180001 /var/backups/boemi/boemi-20261117-180001`, lalu jalankan `restore.sh` seperti di atas.

**Pindah ke server baru:** pasang Boemi LMS di server baru dengan `install.sh` (versi yang sama dengan backup), salin folder backup ke server baru, lalu jalankan `restore.sh`. Wizard setup tidak perlu diisi; data sekolah ikut dipulihkan.

## 9. Memperbarui ke versi baru (upgrade)

1. Pastikan **tidak ada room Aktif** (ujian sedang berjalan). Upgrade menolak jalan bila masih ada.
2. Unduh paket versi baru dan ekstrak **di atas** folder instalasi (file `.env` tidak tertimpa karena paket hanya berisi `.env.example`):

   ```bash
   cd /opt && sudo unzip -o boemi-v1.1.0.zip
   sudo cp -r boemi-v1.1.0/. /opt/boemi/ && sudo rm -rf boemi-v1.1.0
   cd /opt/boemi && sudo ./upgrade.sh
   ```

3. `upgrade.sh` membuat backup otomatis, menarik image versi baru, dan menyalakan ulang aplikasi. Perubahan database berjalan otomatis saat aplikasi menyala.
4. Bila upgrade gagal, skrip mencetak perintah **rollback** yang mengembalikan versi lama beserta data sebelum upgrade, contohnya:

   ```bash
   sudo ./restore.sh "/var/backups/boemi/boemi-20261117-091500" --version 1.0.0
   ```

Melompati beberapa versi minor (mis. 1.0 → 1.3) aman. Versi major baru (mis. 1.x → 2.0) bisa mensyaratkan upgrade bertahap; ikuti catatan rilisnya.

### 9.1 Pindah dari Quiziz (versi 1.3.x atau lebih lama)

Sebelum bernama Boemi LMS, aplikasi ini bernama Quiziz. Nama database, volume Docker, folder, dan image ikut berganti, jadi instalasi Quiziz **tidak bisa** diperbarui dengan `upgrade.sh` (skrip menolak dan tidak mengubah apa pun). Pindahkan datanya lewat backup dan restore. Siapkan waktu sekitar 30 menit di luar jam ujian; selama itu aplikasi tidak bisa diakses.

1. Pastikan tidak ada room Aktif, lalu buat backup di instalasi lama dan catat nama foldernya:

   ```bash
   cd /opt/quiziz && sudo ./backup.sh
   ```

2. Matikan instalasi lama dan jadwal backup lamanya. Volume data lama **tidak** dihapus, jadi masih bisa dinyalakan lagi bila perlu:

   ```bash
   cd /opt/quiziz && sudo docker compose down
   sudo rm -f /etc/cron.d/quiziz-backup
   ```

3. Pasang Boemi LMS di folder baru seperti bagian 4 (ekstrak ke `/opt/boemi`, jalankan `sudo ./install.sh` dengan domain yang sama). Wizard setup tidak perlu diisi.
4. Bila Asisten AI dipakai, salin baris `AI_SECRET_KEY=…` dari `/opt/quiziz/.env` ke `/opt/boemi/.env` (menggantikan nilai baru), supaya API key yang tersimpan tetap terbaca. Tanpa langkah ini super admin harus mengisi ulang API key.
5. Pulihkan backup dari langkah 1 ke instalasi baru:

   ```bash
   cd /opt/boemi
   sudo ./restore.sh /var/backups/quiziz/quiziz-20261202-010000
   ```

   Perubahan database ke versi baru berjalan otomatis saat aplikasi menyala.
6. Buka aplikasi dan periksa: login super admin, daftar room, satu gambar soal. Semua pengguna perlu login ulang sekali.
7. Setelah yakin, bersihkan instalasi lama:

   ```bash
   sudo docker volume rm quiziz_pgdata quiziz_images quiziz_caddy_data
   sudo rm -rf /opt/quiziz
   ```

   Backup lama di `/var/backups/quiziz` boleh disimpan atau dipindahkan; backup baru masuk ke `/var/backups/boemi`.

Bila langkah 3–6 bermasalah, matikan instalasi baru (`cd /opt/boemi && sudo docker compose down`) dan nyalakan lagi yang lama (`cd /opt/quiziz && sudo docker compose up -d`).

## 10. Lupa password super admin

```bash
cd /opt/boemi
sudo docker compose exec app boemi-admin reset-superadmin
```

Masukkan password baru dua kali (minimal 8 karakter). Opsi `--username NAMA_BARU` sekaligus mengganti username. Semua sesi login super admin lama ikut dihapus (sesi yang tersimpan sementara di aplikasi habis paling lama 60 detik kemudian). Password guru dan siswa direset oleh super admin dari menu akun.

## 11. Pengamanan server (hardening)

Lakukan setelah instalasi. Pastikan Anda sudah bisa login SSH dengan **key** sebelum mematikan login password, supaya tidak terkunci.

1. **User terpisah + SSH key.** Buat user admin (mis. `deploy`) dengan `sudo`, pasang public key Anda di `~deploy/.ssh/authorized_keys`, lalu di `/etc/ssh/sshd_config` set:

   ```
   PasswordAuthentication no
   PermitRootLogin no
   ```

   Lalu `sudo systemctl restart ssh`.

2. **Firewall** hanya membuka SSH, 80, dan 443:

   ```bash
   sudo apt-get install -y ufw
   sudo ufw default deny incoming && sudo ufw default allow outgoing
   sudo ufw allow OpenSSH && sudo ufw allow 80/tcp && sudo ufw allow 443/tcp
   sudo ufw enable
   ```

   Database tidak pernah terbuka ke internet (hanya jaringan internal Docker). Catatan: aturan port Docker bisa melewati ufw; Boemi LMS hanya membuka 80/443, jadi ini aman, tetapi **jangan** menambah `ports:` untuk layanan `db` di `docker-compose.yml`.

3. **fail2ban** untuk menahan tebak-tebakan password SSH:

   ```bash
   sudo apt-get install -y fail2ban && sudo systemctl enable --now fail2ban
   ```

4. **Patch keamanan otomatis:**

   ```bash
   sudo apt-get install -y unattended-upgrades
   sudo dpkg-reconfigure -plow unattended-upgrades
   ```

5. **Izin file rahasia:** `sudo chmod 600 /opt/boemi/.env` (sudah dilakukan `install.sh`). Folder backup `/var/backups/boemi` berizin 711 (aplikasi hanya bisa membaca file penanda waktu untuk menu Sistem); isi tiap backup berizin 700, hanya untuk root.
6. **Snapshot** server di panel penyedia VPS sebelum upgrade sistem operasi.
7. **Disk:** bersihkan image Docker lama dengan `sudo docker image prune -f` (dilakukan otomatis setelah upgrade).
8. **Batas login per IP (risiko yang diketahui).** Bawaan Boemi LMS saat ini **tidak** membatasi jumlah login per alamat IP (`LOGIN_RATE_LIMIT_PER_MINUTE=0`), karena satu kelas biasanya login bersamaan lewat satu IP internet sekolah. Yang tetap melindungi: akun dikunci 15 menit setelah 10 password salah. Akibatnya, orang yang menebak password ke **banyak akun berbeda** dari satu IP tidak ditahan aplikasi. Bila server Anda tidak dipakai dari balik satu IP bersama (mis. siswa memakai data seluler masing-masing), aktifkan batas dengan mengisi mis. `LOGIN_RATE_LIMIT_PER_MINUTE=60` di `.env` lalu `sudo docker compose up -d`. Bila siswa melihat "Terlalu banyak percobaan" saat login bersamaan, naikkan angkanya atau kembalikan ke `0`.

## 12. Pemecahan masalah

| Gejala | Penyebab umum | Yang dilakukan |
| --- | --- | --- |
| Browser: "situs tidak dapat dijangkau" | DNS belum mengarah, port 80/443 tertutup | Cek `ping domain`, aturan firewall penyedia VPS, `sudo ufw status` |
| Peringatan sertifikat / HTTPS gagal | DNS belum benar saat aplikasi menyala, atau email kosong | Perbaiki DNS/`ACME_EMAIL` di `.env`, lalu `sudo docker compose restart web`; lihat `sudo docker compose logs web` |
| `install.sh`: "RAM ... minimal 2 GB" | Server terlalu kecil | Naikkan paket VPS. `--skip-checks` hanya untuk uji coba |
| `/setup` menolak token | Token salah ketik atau setup sudah selesai | Salin ulang dari `.env`; bila setup sudah selesai, masuk lewat `/login` |
| `upgrade.sh`: "ada N room Aktif" | Ujian masih berjalan | Tunggu selesai atau minta guru menutup room |
| Aplikasi tidak sehat setelah upgrade | Lihat log | `sudo docker compose logs --tail 200 app`; rollback dengan perintah yang dicetak `upgrade.sh` |
| Backup gagal | Disk penuh, rclone belum dikonfigurasi | `df -h`, `cat /var/log/boemi-backup.log` |
| Jam di rekap nilai (Excel) selisih 1–2 jam | Zona waktu sekolah salah | Ubah `REPORT_UTC_OFFSET` di `.env` (`+07:00` WIB, `+08:00` WITA, `+09:00` WIT), lalu `sudo docker compose up -d` |
| Server lambat saat ujian besar | CPU/RAM penuh | Cek `docker stats`. Bila CPU rata-rata > 70% atau RAM > 85% saat ujian, naikkan spek VPS |

Saat meminta bantuan penjual, sertakan: versi (`curl -s https://domain-anda/health`), keluaran `sudo docker compose ps`, dan 200 baris log terakhir (`sudo docker compose logs --tail 200 app`). Jangan kirim isi file `.env`.

## 13. Perintah ringkas

| Tujuan | Perintah (dari `/opt/boemi`) |
| --- | --- |
| Status | `sudo docker compose ps` |
| Nyalakan ulang | `sudo docker compose restart` |
| Matikan / nyalakan | `sudo docker compose down` / `sudo docker compose up -d` |
| Backup manual | `sudo ./backup.sh` |
| Restore | `sudo ./restore.sh /var/backups/boemi/<nama-backup>` |
| Upgrade | `sudo ./upgrade.sh` |
| Reset super admin | `sudo docker compose exec app boemi-admin reset-superadmin` |
| Metrik | `sudo docker compose exec app curl -s localhost:9100/metrics` |
