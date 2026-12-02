-- S16 (ADR-20): konfigurasi Asisten AI dan catatan permintaan generate.
-- Hanya menambah dua tabel baru tanpa menyentuh tabel lama, jadi aman untuk
-- upgrade.sh dari versi sebelumnya. Tanpa school_id (ADR-01).
--
-- Kolom berisi pilihan tetap memakai text + CHECK, bukan enum Postgres:
-- menambah nilai enum butuh migrasi terpisah di luar transaksi (pelajaran
-- 0009_proctor_role.sql).

-- Satu baris konfigurasi, pola school_profile. Tidak ada baris = fitur
-- "Belum dikonfigurasi"; hapus konfigurasi = hapus baris. Status fitur tidak
-- disimpan, dihitung domain::ai::feature_status.
CREATE TABLE ai_config (
  id                    int PRIMARY KEY DEFAULT 1 CHECK (id = 1),
  provider              text NOT NULL
    CHECK (provider IN ('anthropic', 'openai', 'gemini', 'custom')),
  -- Hanya untuk custom (kompatibel OpenAI); wajib https:// (K7).
  base_url              text CHECK (base_url IS NULL OR base_url LIKE 'https://%'),
  model                 text NOT NULL CHECK (char_length(model) BETWEEN 1 AND 200),
  -- Nonce 24 byte + ciphertext XChaCha20-Poly1305 dengan kunci turunan
  -- AI_SECRET_KEY. Key tidak pernah disimpan sebagai teks.
  api_key_ciphertext    bytea NOT NULL,
  -- Tampilan tersamar, mis. 'sk-…a1b2'.
  api_key_hint          text NOT NULL,
  -- Versi format enkripsi, untuk rotasi kelak.
  key_version           smallint NOT NULL DEFAULT 1,
  daily_limit           smallint NOT NULL DEFAULT 5 CHECK (daily_limit BETWEEN 1 AND 50),
  -- Token masuk + keluar per bulan kalender; NULL = tanpa batas (K9).
  monthly_token_limit   bigint CHECK (monthly_token_limit > 0),
  enabled               boolean NOT NULL DEFAULT false,
  consented_at          timestamptz NOT NULL,
  consented_by          uuid NOT NULL REFERENCES users(id),
  -- HMAC-SHA256 atas provider, base_url, model, dan key pada uji koneksi
  -- terakhir yang berhasil (FR-80).
  verified_fingerprint  bytea NOT NULL,
  verified_at           timestamptz NOT NULL,
  -- Diisi saat panggilan provider gagal permanen (S18); lebih baru dari
  -- verified_at = status Bermasalah.
  last_error_code       text,
  last_error_at         timestamptz,
  updated_at            timestamptz NOT NULL DEFAULT now(),
  updated_by            uuid,
  CONSTRAINT ai_config_custom_needs_base_url
    CHECK (provider <> 'custom' OR base_url IS NOT NULL)
);

-- Satu baris per permintaan generate (diisi S18): sumber jatah harian,
-- halaman Pemakaian, dan draf sementara. drafts memuat is_correct dan hanya
-- dibaca guru pemilik room.
CREATE TABLE ai_generations (
  id                  uuid PRIMARY KEY,
  teacher_id          uuid NOT NULL REFERENCES users(id),
  room_id             uuid NOT NULL REFERENCES rooms(id),
  -- level, grade, subject, topic, difficulty, option_count, question_count
  params              jsonb NOT NULL DEFAULT '{}'::jsonb,
  provider            text NOT NULL,
  model               text NOT NULL,
  prompt_version      text NOT NULL,
  status              text NOT NULL CHECK (status IN (
    'relevance_check', 'awaiting_confirmation', 'generating',
    'succeeded', 'blocked', 'failed', 'cancelled'
  )),
  relevance           jsonb,
  error_code          text,
  drafts              jsonb,
  requested_count     int NOT NULL DEFAULT 0 CHECK (requested_count >= 0),
  produced_count      int NOT NULL DEFAULT 0 CHECK (produced_count >= 0),
  discarded_count     int NOT NULL DEFAULT 0 CHECK (discarded_count >= 0),
  saved_count         int NOT NULL DEFAULT 0 CHECK (saved_count >= 0),
  input_tokens        bigint NOT NULL DEFAULT 0 CHECK (input_tokens >= 0),
  output_tokens       bigint NOT NULL DEFAULT 0 CHECK (output_tokens >= 0),
  -- Snapshot harga saat permintaan selesai; NULL = harga tidak diketahui.
  cost_estimate       double precision CHECK (cost_estimate >= 0),
  cost_currency       text CHECK (cost_currency IN ('USD', 'IDR')),
  -- Hanya true untuk succeeded (FR-92).
  counts_toward_quota boolean NOT NULL DEFAULT false,
  -- Tanggal lokal menurut REPORT_UTC_OFFSET (K4).
  quota_day           date NOT NULL,
  created_at          timestamptz NOT NULL DEFAULT now(),
  finished_at         timestamptz,
  CONSTRAINT ai_generations_cost_has_currency
    CHECK (cost_estimate IS NULL OR cost_currency IS NOT NULL),
  CONSTRAINT ai_generations_quota_only_succeeded
    CHECK (NOT counts_toward_quota OR status = 'succeeded')
);

-- Satu permintaan berjalan per guru (FR-93).
CREATE UNIQUE INDEX ai_generations_one_running ON ai_generations (teacher_id)
  WHERE status IN ('relevance_check', 'awaiting_confirmation', 'generating');
-- Jatah harian per guru.
CREATE INDEX ai_generations_teacher_day ON ai_generations (teacher_id, quota_day);
-- Halaman Pemakaian dan batas token bulanan.
CREATE INDEX ai_generations_quota_day ON ai_generations (quota_day);
