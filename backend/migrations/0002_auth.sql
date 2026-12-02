-- S1: autentikasi. Hanya menambah (CLAUDE.md: migrasi kompatibel mundur).

-- Kunci sementara 15 menit setelah 10 kali password salah (docs/TRD.md 7).
ALTER TABLE users
  ADD COLUMN failed_login_count int NOT NULL DEFAULT 0,
  ADD COLUMN locked_until       timestamptz;

-- Audit log (docs/TRD.md 4): dipartisi per bulan pada created_at.
-- Partisi DEFAULT menjamin insert tidak pernah gagal; partisi bulanan dan
-- rotasinya diatur pekerjaan ops (S9).
CREATE TABLE audit_logs (
  id         uuid NOT NULL,
  actor_id   uuid,
  action     text NOT NULL,
  entity     text NOT NULL,
  entity_id  text,
  payload    jsonb NOT NULL DEFAULT '{}'::jsonb,
  created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (id, created_at)
) PARTITION BY RANGE (created_at);

CREATE TABLE audit_logs_default PARTITION OF audit_logs DEFAULT;

CREATE INDEX audit_logs_actor  ON audit_logs (actor_id, created_at DESC);
CREATE INDEX audit_logs_entity ON audit_logs (entity, entity_id);
