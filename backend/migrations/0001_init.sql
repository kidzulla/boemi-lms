CREATE EXTENSION IF NOT EXISTS citext;

CREATE TYPE user_role      AS ENUM ('super_admin', 'teacher', 'student');
CREATE TYPE account_status AS ENUM ('active', 'inactive');
CREATE TYPE room_status    AS ENUM ('draft', 'active', 'closed');
CREATE TYPE question_type  AS ENUM ('single_choice');
CREATE TYPE submit_reason  AS ENUM ('manual', 'time_up', 'focus_violation', 'room_closed');
CREATE TYPE violation_kind AS ENUM ('tab_hidden', 'window_blur', 'page_closed');

-- Identitas & tampilan sekolah (ADR-08, ADR-10); baris ini dibuat wizard /setup
CREATE TABLE school_profile (
  id                 int PRIMARY KEY DEFAULT 1 CHECK (id = 1),
  name               text NOT NULL,
  npsn               text,
  address            text,
  phone              text,
  email              text,
  headmaster_name    text,
  logo_key           text,
  primary_color      char(7) NOT NULL DEFAULT '#1f55d1' CHECK (primary_color ~ '^#[0-9a-f]{6}$'),
  login_bg_key       text,
  login_welcome_text text CHECK (char_length(login_welcome_text) <= 280),
  updated_at         timestamptz NOT NULL DEFAULT now(),
  updated_by         uuid
);

CREATE TABLE classes (
  id            uuid PRIMARY KEY,
  name          text NOT NULL,
  academic_year text NOT NULL,
  archived_at   timestamptz,                 -- ADR-13
  UNIQUE (academic_year, name)
);

CREATE TABLE subjects (
  id   uuid PRIMARY KEY,
  name        text NOT NULL UNIQUE,
  archived_at timestamptz                      -- ADR-13
);

CREATE TABLE users (
  id            uuid PRIMARY KEY,
  role          user_role NOT NULL,
  username      citext NOT NULL UNIQUE,
  password_hash text NOT NULL,
  full_name     text NOT NULL,
  nisn          text,
  class_id      uuid REFERENCES classes(id),
  status        account_status NOT NULL DEFAULT 'active',
  last_login_at timestamptz,
  created_at    timestamptz NOT NULL DEFAULT now(),
  CHECK (role = 'student' OR (nisn IS NULL AND class_id IS NULL))
);
CREATE INDEX users_class_role ON users (class_id, role);
-- Tepat satu super admin per instalasi (ADR-11)
CREATE UNIQUE INDEX one_super_admin ON users (role) WHERE role = 'super_admin';

-- Disiapkan untuk SSO belajar.id (ADR-02); kosong di MVP
CREATE TABLE user_identities (
  user_id  uuid NOT NULL REFERENCES users(id),
  provider text NOT NULL,
  subject  text NOT NULL,
  PRIMARY KEY (provider, subject)
);

CREATE TABLE sessions (
  token_hash bytea PRIMARY KEY,                  -- SHA-256 dari token cookie
  user_id    uuid NOT NULL REFERENCES users(id),
  expires_at timestamptz NOT NULL
);
CREATE INDEX sessions_user ON sessions (user_id);

CREATE TABLE teaching_assignments (
  teacher_id uuid NOT NULL REFERENCES users(id),
  subject_id uuid NOT NULL REFERENCES subjects(id),
  class_id   uuid NOT NULL REFERENCES classes(id),
  PRIMARY KEY (teacher_id, subject_id, class_id)
);

CREATE TABLE rooms (
  id                uuid PRIMARY KEY,
  teacher_id        uuid NOT NULL REFERENCES users(id),
  subject_id        uuid NOT NULL REFERENCES subjects(id),
  code              char(6) NOT NULL UNIQUE,
  title             text NOT NULL,
  start_label_at    timestamptz,                 -- penanda saja (FR-02)
  end_label_at      timestamptz,
  duration_minutes  int NOT NULL CHECK (duration_minutes BETWEEN 5 AND 240),  -- ADR-07
  shuffle_questions bool NOT NULL DEFAULT false,
  shuffle_options   bool NOT NULL DEFAULT false,
  status            room_status NOT NULL DEFAULT 'draft',
  question_count    int NOT NULL DEFAULT 0,
  locked_at         timestamptz,                 -- terisi saat pertama aktif (FR-07)
  activated_at      timestamptz,
  closed_at         timestamptz,
  created_at        timestamptz NOT NULL DEFAULT now()
);
CREATE INDEX rooms_teacher ON rooms (teacher_id, status);

-- Kelas sasaran: opsional, boleh banyak; TIDAK membatasi akses (ADR-06)
CREATE TABLE room_target_classes (
  room_id  uuid NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
  class_id uuid NOT NULL REFERENCES classes(id),
  PRIMARY KEY (room_id, class_id)
);

CREATE TABLE questions (
  id        uuid PRIMARY KEY,
  room_id   uuid NOT NULL REFERENCES rooms(id) ON DELETE CASCADE,
  position  int NOT NULL,
  type      question_type NOT NULL DEFAULT 'single_choice',
  body      text NOT NULL,
  image_key text,
  UNIQUE (room_id, position) DEFERRABLE INITIALLY DEFERRED
);

CREATE TABLE question_options (
  id          uuid PRIMARY KEY,
  question_id uuid NOT NULL REFERENCES questions(id) ON DELETE CASCADE,
  position    int NOT NULL,
  body        text,
  image_key   text,
  is_correct  bool NOT NULL DEFAULT false,
  CHECK (body IS NOT NULL OR image_key IS NOT NULL)   -- FR-12
);
CREATE UNIQUE INDEX one_correct_per_question
  ON question_options (question_id) WHERE is_correct;

CREATE TABLE attempts (
  id                uuid PRIMARY KEY,
  room_id           uuid NOT NULL REFERENCES rooms(id),
  student_id        uuid NOT NULL REFERENCES users(id),
  class_id_snapshot uuid NOT NULL,
  started_at        timestamptz NOT NULL,
  deadline_at       timestamptz NOT NULL,
  submitted_at      timestamptz,
  submit_reason     submit_reason,
  correct_count     int,
  total_questions   int NOT NULL,
  score             int CHECK (score BETWEEN 0 AND 100),
  violation_count   int NOT NULL DEFAULT 0,
  question_order    uuid[] NOT NULL,
  option_order      jsonb NOT NULL,
  active_session_id uuid NOT NULL,
  UNIQUE (room_id, student_id)                   -- 1x per room
);
CREATE INDEX attempts_due ON attempts (deadline_at) WHERE submitted_at IS NULL;

CREATE TABLE attempt_answers (
  attempt_id  uuid NOT NULL REFERENCES attempts(id),
  question_id uuid NOT NULL REFERENCES questions(id),
  option_id   uuid NOT NULL REFERENCES question_options(id),
  client_seq  bigint NOT NULL,
  saved_at    timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (attempt_id, question_id)
);

CREATE TABLE focus_violations (
  id          uuid PRIMARY KEY,
  attempt_id  uuid NOT NULL REFERENCES attempts(id),
  kind        violation_kind NOT NULL,
  occurred_at timestamptz NOT NULL,
  duration_ms int
);

-- audit_logs (dipartisi bulanan) dan jobs menyusul di 0002_ops.sql
