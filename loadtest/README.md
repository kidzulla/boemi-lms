# Load test Boemi LMS (k6)

Membuktikan target performa `docs/TRD.md` bagian 8 di **server berspek minimum (2 vCPU / 2 GB / 40 GB)** sebelum rilis (checklist S9). Hasil dari laptop developer **tidak berlaku** sebagai bukti; laptop hanya untuk memastikan skrip berjalan.

| Skrip | Skenario | Target (threshold) |
| --- | --- | --- |
| `k6/exam.js` | 1.000 siswa: lonjakan "Mulai" (900 siswa dalam 9 detik ≈ 100 req/s), autosave tiap 30–90 detik, 100 siswa lain menambah autosave hingga ± 150 req/s, 4 guru memantau progres tiap 30 detik, 50 dashboard pengawas tersambung SSE (S13, masing-masing 3 room) selama ujian, lalu semua kirim | autosave p95 < 100 ms, mulai p95 < 300 ms, kirim p95 < 300 ms, error < 1%, stream pemantau tidak ditolak (`monitor_stream_ok` > 99%) |
| `k6/close-room.js` | 500 siswa dari 15 kelas masuk satu room (ADR-06), lalu guru menutupnya | tutup room tanpa error, semua attempt terkirim < 30 detik, mulai p95 < 300 ms |

## Menyiapkan server uji

1. Sewa VPS **2 vCPU / 2 GB / 40 GB** (spek yang dijanjikan ke sekolah) dan **VPS kedua** untuk k6 di datacenter yang sama (k6 jangan dijalankan di server yang diuji; ia memakan CPU).
2. Pasang Boemi LMS dengan paket rilis kandidat (`docs/INSTALL.md`), **jangan** isi wizard setup.
3. Isi data `load` (1.020 siswa di 30 kelas, 30 room Aktif × 40 soal). Seed menolak `APP_ENV=production`, jadi dijalankan dengan `staging`:

   ```bash
   cd /opt/boemi
   sudo docker compose exec -e APP_ENV=staging app boemi-seed --profile load
   ```

4. Buka port aplikasi **hanya ke jaringan privat** untuk VPS k6, dengan file override yang tidak ikut paket rilis:

   ```yaml
   # /opt/boemi/docker-compose.loadtest.yml
   services:
     app:
       ports: ["10.0.0.5:8080:8080"]   # IP privat server uji
   ```

   ```bash
   sudo docker compose -f docker-compose.yml -f docker-compose.loadtest.yml up -d
   ```

### Kenapa langsung ke `app:8080`, bukan lewat Caddy?

Batas login per IP (`LOGIN_RATE_LIMIT_PER_MINUTE`, TRD 5) bawaannya mati sejak S9, tetapi bila diaktifkan, Caddy selalu menimpa `X-Forwarded-For` dengan IP asli sehingga semua siswa virtual dari satu mesin k6 dianggap satu IP. Skrip memberi setiap siswa IP palsu berbeda di `X-Forwarded-For` supaya hasilnya sama dengan siswa di HP masing-masing; itu hanya berlaku bila request langsung ke aplikasi. Akibatnya biaya TLS/Caddy tidak ikut terukur; pantau CPU Caddy (`docker stats`) saat uji tambahan lewat HTTPS.

> **Keputusan S9:** karena di sekolah ratusan siswa sering keluar lewat **satu IP publik (NAT)**, batas login per IP dimatikan secara bawaan (`LOGIN_RATE_LIMIT_PER_MINUTE=0`); kunci akun setelah 10 password salah tetap aktif. Putuskan ulang sebelum produksi (`docs/RELEASE_CHECKLIST.md`).

## Menjalankan

Dari VPS k6 (k6 ≥ 0.50, atau image `grafana/k6`):

```bash
k6 run -e BASE_URL=http://10.0.0.5:8080 loadtest/k6/exam.js | tee hasil-exam.txt
```

Setelah selesai, **seed ulang** (pasang ulang atau `boemi-seed --profile load --reset`) lalu:

```bash
k6 run -e BASE_URL=http://10.0.0.5:8080 loadtest/k6/close-room.js | tee hasil-close.txt
```

Variabel opsional `exam.js`: `STUDENTS` (1000), `PEAK_STUDENTS` (100), `START_WINDOW` (9 detik), `EXAM_MINUTES` (10), `PEAK_RATE` (135/detik), `PEAK_MINUTES` (5), `SAVE_MIN_SECONDS`/`SAVE_MAX_SECONDS` (30/90), `MONITORS` (50; 0 = tanpa pemantau), `MONITOR_ROOMS` (3), `MONITOR_HOLD` (120 detik per sambungan sebelum tersambung ulang).

**Pemantau SSE (S13).** Seed `load` tidak membuat akun pengawas, jadi skenario `monitors` login sebagai 4 guru (guru memakai mode pengawas yang sama, FR-63); setiap login adalah sesi dan stream sendiri. k6 tidak punya klien SSE: tiap pemantau menahan `GET /monitor/events` sampai batas waktu klien (`MONITOR_HOLD`, error k6 1050 = stream tetap terbuka) lalu tersambung ulang, persis seperti dashboard. Yang dibuktikan di sini adalah target bagian 8 untuk siswa tetap terpenuhi saat 50 stream hidup dan menerima event; latensi event ≤ 2 detik (FR-59) dibuktikan oleh E2E `pengawas-s13.spec.ts`. Selama uji, pantau RAM container `app` (`docker stats`): satu stream hanya satu task Tokio + buffer kecil, jadi 50 stream tidak boleh menaikkan RAM secara berarti. Untuk mencari batas atas server, naikkan `STUDENTS` (maks 1.020 di seed `load`) dan `PEAK_RATE` bertahap sampai threshold gagal.

Selama uji, catat juga dari server uji:

```bash
sudo docker stats --no-stream                      # CPU/RAM per container, ulangi tiap menit
sudo docker compose exec app curl -s localhost:9100/metrics | grep -E 'autosubmit_lag|db_pool|attempts_in_progress'
```

## Mencatat hasil

Salin ringkasan k6 (`http_req_duration{name:…}` p95, `http_req_failed`, `checks`), puncak CPU/RAM, dan `boemi_autosubmit_lag_seconds` tertinggi ke `docs/RELEASE_CHECKLIST.md` bagian load test, beserta versi rilis dan spek VPS. Pemicu naik kelas server (TRD 8): CPU rata-rata > 70%, p95 autosave > 200 ms, atau RAM > 85%.

## Coba skrip di mesin developer (bukan bukti)

Dengan stack Docker lokal yang sudah di-seed `load`:

```bash
docker run --rm -i --network boemi_default -v "$PWD/loadtest/k6:/scripts" grafana/k6:0.54.0 \
  run -e STUDENTS=120 -e PEAK_STUDENTS=20 -e PEAK_RATE=20 -e EXAM_MINUTES=2 -e PEAK_MINUTES=1 /scripts/exam.js
```
