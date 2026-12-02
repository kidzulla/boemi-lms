//! Deterministic seed data (`docs/TRD.md` 15) for the `demo`, `test`, and
//! `load` profiles. S2 fills the master data and accounts; S3 adds rooms and
//! questions from the self-written fixtures in `backend/seed/questions/`;
//! S7 adds closed rooms with scored attempts. Refuses to run in production.

use anyhow::{Context, bail};
use boemi_domain::{
    auth::{AccountStatus, Role},
    grading::SubmitReason,
    rooms::RoomCode,
};
use boemi_infra::{
    AppEnv, ImageProcessor, ImageStore, LocalImageStore, PasswordHasher,
    repos::{
        attempts, classes, images, questions, rooms, school_profile, subjects,
        teaching_assignments, users,
    },
};
use serde::Deserialize;
use sqlx::{PgPool, PgTransaction};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::services::{
    attempts::finalize_attempt,
    media::{KIND_QUESTION, full_key, thumb_key},
};

/// Dev password for every seeded account (`docs/TRD.md` 15).
pub const DEV_PASSWORD: &str = "boemi-dev";
/// Namespace for the deterministic (v5) ids, so every machine gets the same.
const NAMESPACE: Uuid = Uuid::from_bytes(*b"boemi-seed-v1\0\0\0");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Demo,
    Test,
    Load,
}

impl std::str::FromStr for Profile {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "demo" => Ok(Self::Demo),
            "test" => Ok(Self::Test),
            "load" => Ok(Self::Load),
            other => Err(format!("profil tidak dikenal: {other} (demo|test|load)")),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeedSummary {
    pub teachers: usize,
    /// Akun pengawas (S10): demo 2, test 1, load 0.
    pub proctors: usize,
    pub classes: usize,
    pub subjects: usize,
    pub students: usize,
    pub rooms: usize,
    pub questions: usize,
    /// Attempts written for closed rooms (S7) plus running ones.
    pub attempts: usize,
}

/// Infrastructure the seed needs besides the pool.
pub struct SeedDeps<'a> {
    pub hasher: &'a PasswordHasher,
    pub images: &'a LocalImageStore,
    pub processor: &'a ImageProcessor,
}

/// One fixture question (`docs/TRD.md` 15 format).
#[derive(Debug, Clone, Deserialize)]
struct Fixture {
    body: String,
    /// File name in `backend/seed/images/`.
    image: Option<String>,
    options: Vec<String>,
    /// Index of the key in `options`.
    answer: usize,
}

/// Fixtures and images are embedded so the seed works inside the release
/// image without the source tree.
const FIXTURES: [(&str, &str); 4] = [
    (
        "Matematika",
        include_str!("../../seed/questions/matematika.json"),
    ),
    ("IPA", include_str!("../../seed/questions/ipa.json")),
    (
        "Bahasa Indonesia",
        include_str!("../../seed/questions/bahasa-indonesia.json"),
    ),
    (
        "Bahasa Inggris",
        include_str!("../../seed/questions/bahasa-inggris.json"),
    ),
];
const IMAGES: [(&str, &[u8]); 2] = [
    (
        "segitiga-3-4.png",
        include_bytes!("../../seed/images/segitiga-3-4.png"),
    ),
    (
        "diagram-batang.png",
        include_bytes!("../../seed/images/diagram-batang.png"),
    ),
];

pub const SUBJECTS: [&str; 4] = ["Matematika", "IPA", "Bahasa Indonesia", "Bahasa Inggris"];
const TEACHERS: [(&str, &str, usize); 4] = [
    ("guru.mtk", "Budi Santoso", 0),
    ("guru.ipa", "Intan Dahlia", 1),
    ("guru.bindo", "Rina Marlina", 2),
    ("guru.bing", "Dedi Kurnia", 3),
];
/// Pengawas (S10, ADR-15): staf non-guru, username `pengawas.NN`.
const PROCTORS: [(&str, &str); 2] = [
    ("pengawas.01", "Agus Wibowo"),
    ("pengawas.02", "Sri Wahyuni"),
];
const FIRST_NAMES: [&str; 12] = [
    "Adinda", "Bagas", "Citra", "Dimas", "Fajar", "Gita", "Hana", "Ilham", "Joko", "Kirana",
    "Lutfi", "Maya",
];
const LAST_NAMES: [&str; 6] = [
    "Putri",
    "Pratama",
    "Lestari",
    "Saputra",
    "Nugraha",
    "Ramadhani",
];

pub fn id(label: &str) -> Uuid {
    Uuid::new_v5(&NAMESPACE, label.as_bytes())
}

/// The guard every entry point must call first.
pub fn ensure_allowed(env: AppEnv) -> anyhow::Result<()> {
    if env == AppEnv::Production {
        bail!("seed menolak jalan di APP_ENV=production");
    }
    Ok(())
}

/// Empties every table so the seed can run again (dev only).
pub async fn reset(pool: &PgPool) -> anyhow::Result<()> {
    sqlx::query(
        "TRUNCATE focus_violations, attempt_answers, attempts, question_options, questions,
                  room_target_classes, rooms, teaching_assignments, sessions, user_identities,
                  users, classes, subjects, school_profile, audit_logs RESTART IDENTITY CASCADE",
    )
    .execute(pool)
    .await
    .context("gagal mengosongkan tabel")?;
    Ok(())
}

/// Inserts the profile's data. Requires an empty installation (no
/// `school_profile`); use [`reset`] first otherwise.
pub async fn run(
    pool: &PgPool,
    deps: &SeedDeps<'_>,
    profile: Profile,
) -> anyhow::Result<SeedSummary> {
    if school_profile::exists(pool).await? {
        bail!("database sudah berisi sekolah; jalankan dengan --reset untuk mengosongkan dulu");
    }
    // One hash for every dev account: 19 MiB per hash would make 1,000
    // students take a minute for nothing.
    let hash = deps.hasher.hash(DEV_PASSWORD).await?;
    let now = OffsetDateTime::now_utc();

    let (class_names, students_per_class, teacher_count): (Vec<String>, usize, usize) =
        match profile {
            Profile::Demo => (vec!["7A".into(), "7B".into(), "8A".into()], 30, 4),
            Profile::Test => (vec!["7A".into()], 3, 2),
            Profile::Load => (
                (0..30)
                    .map(|i| format!("{}{}", 7 + i / 10, (b'A' + (i % 10) as u8) as char))
                    .collect(),
                34,
                4,
            ),
        };
    let proctor_count = match profile {
        Profile::Demo => 2,
        Profile::Test => 1,
        Profile::Load => 0,
    };
    let academic_year = "2026/2027";

    let mut tx = pool.begin().await?;

    // School + super admin (the wizard's work, done directly).
    let admin_id = id("user:superadmin");
    users::insert(
        &mut *tx,
        &users::NewUser {
            id: admin_id,
            role: Role::SuperAdmin,
            username: "superadmin",
            password_hash: &hash,
            full_name: "Operator Sekolah",
            nisn: None,
            class_id: None,
            status: AccountStatus::Active,
        },
    )
    .await?;
    school_profile::insert_initial(&mut *tx, "SMP Nusantara 1", admin_id).await?;
    if profile == Profile::Demo {
        school_profile::update_profile(
            &mut *tx,
            &school_profile::ProfileUpdate {
                name: "SMP Nusantara 1",
                npsn: Some("20212345"),
                address: Some("Jl. Pendidikan No. 1, Bandung"),
                phone: Some("022 1234567"),
                email: Some("tu@smpnusantara1.sch.id"),
                headmaster_name: Some("Dra. Siti Rahmawati"),
                primary_color: "#1f5c4a",
                login_welcome_text: Some(
                    "Selamat datang di ruang ujian SMP Nusantara 1. Masuk dengan username dan password dari sekolah.",
                ),
            },
            admin_id,
            now,
        )
        .await?;
    }

    for name in SUBJECTS {
        subjects::insert(&mut *tx, id(&format!("subject:{name}")), name).await?;
    }
    for name in &class_names {
        classes::insert(&mut *tx, id(&format!("class:{name}")), name, academic_year).await?;
    }

    let teachers: Vec<_> = TEACHERS.iter().take(teacher_count).collect();
    for (username, full_name, subject_idx) in &teachers {
        let teacher_id = id(&format!("user:{username}"));
        users::insert(
            &mut *tx,
            &users::NewUser {
                id: teacher_id,
                role: Role::Teacher,
                username,
                password_hash: &hash,
                full_name,
                nisn: None,
                class_id: None,
                status: AccountStatus::Active,
            },
        )
        .await?;
        let subject_id = id(&format!("subject:{}", SUBJECTS[*subject_idx]));
        for name in &class_names {
            teaching_assignments::insert(
                &mut *tx,
                teacher_id,
                subject_id,
                id(&format!("class:{name}")),
            )
            .await?;
        }
    }

    for (username, full_name) in PROCTORS.iter().take(proctor_count) {
        users::insert(
            &mut *tx,
            &users::NewUser {
                id: id(&format!("user:{username}")),
                role: Role::Proctor,
                username,
                password_hash: &hash,
                full_name,
                nisn: None,
                class_id: None,
                status: AccountStatus::Active,
            },
        )
        .await?;
    }

    let mut students = 0usize;
    for name in &class_names {
        let class_id = id(&format!("class:{name}"));
        let slug = name.to_lowercase();
        for n in 1..=students_per_class {
            let username = format!("siswa.{slug}.{n:02}");
            let full_name = format!(
                "{} {}",
                FIRST_NAMES[(n - 1) % FIRST_NAMES.len()],
                LAST_NAMES[(n - 1) / FIRST_NAMES.len() % LAST_NAMES.len()]
            );
            let nisn = format!("{:010}", nisn_seed(name, n));
            users::insert(
                &mut *tx,
                &users::NewUser {
                    id: id(&format!("user:{username}")),
                    role: Role::Student,
                    username: &username,
                    password_hash: &hash,
                    full_name: &full_name,
                    nisn: Some(&nisn),
                    class_id: Some(class_id),
                    status: AccountStatus::Active,
                },
            )
            .await?;
            students += 1;
        }
    }
    // S3: rooms + questions (attempts come with S7).
    let first_teacher = id(&format!("user:{}", TEACHERS[0].0));
    let image_keys = store_seed_images(&mut tx, deps, first_teacher).await?;
    let class_ids: Vec<Uuid> = class_names
        .iter()
        .map(|n| id(&format!("class:{n}")))
        .collect();
    let mut rooms_total = 0usize;
    let mut questions_total = 0usize;
    let mut attempts_total = 0usize;
    // Every student (username, class) for the closed-room attempts (S7).
    let student_usernames: Vec<(String, Uuid)> = class_names
        .iter()
        .flat_map(|name| {
            let class_id = id(&format!("class:{name}"));
            let slug = name.to_lowercase();
            (1..=students_per_class).map(move |n| (format!("siswa.{slug}.{n:02}"), class_id))
        })
        .collect();
    match profile {
        Profile::Demo => {
            for (username, _, subject_idx) in &teachers {
                let subject = SUBJECTS[*subject_idx];
                for (status, title) in [
                    ("draft", "Ulangan Harian 1"),
                    ("active", "Penilaian Tengah Semester"),
                    ("closed", "Ulangan Harian 2"),
                ] {
                    let label = format!("room:{username}:{status}");
                    let n = seed_room(
                        &mut tx,
                        &SeedRoom {
                            label: &label,
                            teacher_id: id(&format!("user:{username}")),
                            subject,
                            title: &format!("{title} {subject}"),
                            status,
                            target_classes: &class_ids,
                            question_count: 10,
                            duration_minutes: 60,
                            // The Aktif demo room shows a raised limit (S15).
                            max_focus_violations: if status == "active" { 3 } else { 2 },
                            image_keys: &image_keys,
                        },
                        now,
                    )
                    .await?;
                    rooms_total += 1;
                    questions_total += n;
                    if status == "closed" {
                        attempts_total +=
                            seed_closed_attempts(&mut tx, &label, &student_usernames, now).await?;
                    }
                }
            }
            // One attempt still running in the first active room, for the
            // "guru menutup room saat siswa masih mengerjakan" demo (S7).
            seed_running_attempt(
                &mut tx,
                &format!("room:{}:active", TEACHERS[0].0),
                "siswa.7a.05",
                id("class:7A"),
                now,
            )
            .await?;
            attempts_total += 1;
        }
        Profile::Test => {
            for (i, (username, _, subject_idx)) in teachers.iter().enumerate() {
                let subject = SUBJECTS[*subject_idx];
                // One room per status (`docs/TRD.md` 15); the second teacher
                // only gets a Draf (ownership tests).
                let statuses: &[(&str, &str)] = if i == 0 {
                    &[
                        ("draft", "Ulangan Harian 1"),
                        ("active", "Penilaian Tengah Semester"),
                        ("closed", "Ulangan Harian 2"),
                    ]
                } else {
                    &[("draft", "Ulangan Harian 1")]
                };
                for (status, title) in statuses {
                    let label = format!("room:{username}:{status}");
                    let n = seed_room(
                        &mut tx,
                        &SeedRoom {
                            label: &label,
                            teacher_id: id(&format!("user:{username}")),
                            subject,
                            title: &format!("{title} {subject}"),
                            status,
                            target_classes: &class_ids,
                            question_count: 5,
                            duration_minutes: 30,
                            max_focus_violations: 2,
                            image_keys: &image_keys,
                        },
                        now,
                    )
                    .await?;
                    rooms_total += 1;
                    questions_total += n;
                    if *status == "closed" {
                        attempts_total +=
                            seed_closed_attempts(&mut tx, &label, &student_usernames, now).await?;
                    }
                }
            }
        }
        Profile::Load => {
            for i in 0..30usize {
                let (username, _, subject_idx) = TEACHERS[i % TEACHERS.len()];
                let subject = SUBJECTS[subject_idx];
                let n = seed_room(
                    &mut tx,
                    &SeedRoom {
                        label: &format!("room:load:{i}"),
                        teacher_id: id(&format!("user:{username}")),
                        subject,
                        title: &format!("Load test {} {subject}", i + 1),
                        status: "active",
                        target_classes: &class_ids[i..i + 1],
                        question_count: 40,
                        duration_minutes: 90,
                        max_focus_violations: 2,
                        image_keys: &image_keys,
                    },
                    now,
                )
                .await?;
                rooms_total += 1;
                questions_total += n;
            }
        }
    }
    tx.commit().await?;

    Ok(SeedSummary {
        teachers: teachers.len(),
        proctors: proctor_count,
        classes: class_names.len(),
        subjects: SUBJECTS.len(),
        students,
        rooms: rooms_total,
        questions: questions_total,
        attempts: attempts_total,
    })
}

/// Runs the two sample pictures through the real pipeline (`docs/TRD.md`
/// 6.9) and records them like an upload would. Returns file name → key.
async fn store_seed_images(
    tx: &mut PgTransaction<'_>,
    deps: &SeedDeps<'_>,
    uploaded_by: Uuid,
) -> anyhow::Result<Vec<(String, String)>> {
    let mut keys = Vec::new();
    for (name, bytes) in IMAGES {
        let out = deps
            .processor
            .process_question(bytes.to_vec())
            .await
            .with_context(|| format!("gambar seed {name} gagal diproses"))?;
        let key = full_key(&out.sha256);
        let thumb = thumb_key(&key);
        deps.images.put(&key, &out.full_webp).await?;
        deps.images.put(&thumb, &out.thumb_webp).await?;
        images::insert(
            &mut **tx,
            &images::NewImage {
                key: &key,
                kind: KIND_QUESTION,
                thumb_key: &thumb,
                width: i32::try_from(out.width).unwrap_or(i32::MAX),
                height: i32::try_from(out.height).unwrap_or(i32::MAX),
                bytes: i32::try_from(out.full_webp.len()).unwrap_or(i32::MAX),
                uploaded_by,
            },
        )
        .await?;
        keys.push((name.to_owned(), key));
    }
    Ok(keys)
}

struct SeedRoom<'a> {
    label: &'a str,
    teacher_id: Uuid,
    subject: &'a str,
    title: &'a str,
    status: &'a str,
    target_classes: &'a [Uuid],
    question_count: usize,
    duration_minutes: i32,
    /// Focus-violation limit (ADR-19).
    max_focus_violations: i32,
    image_keys: &'a [(String, String)],
}

/// Deterministic Room ID: the CSPRNG is replaced by a xorshift stream seeded
/// from the label, so every machine gets the same code.
fn seed_code(label: &str) -> RoomCode {
    let mut state = label.bytes().fold(0x9e37_79b9_7f4a_7c15u64, |acc, b| {
        (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    }) | 1;
    RoomCode::generate(move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 24) as u8
    })
}

fn fixtures_for(subject: &str) -> anyhow::Result<Vec<Fixture>> {
    let (_, json) = FIXTURES
        .iter()
        .find(|(name, _)| *name == subject)
        .with_context(|| format!("tidak ada fixture soal untuk {subject}"))?;
    serde_json::from_str(json).with_context(|| format!("fixture {subject} tidak valid"))
}

/// Opening text of every seeded room (written for the demo, FR-01).
const SEED_OPENING_TEXT: &str = "Baca setiap soal dengan teliti sebelum memilih jawaban. Kerjakan sendiri dan selamat mengerjakan.";

/// Inserts one room with `question_count` questions cycled from the
/// subject's fixtures. Returns the number of questions written.
async fn seed_room(
    tx: &mut PgTransaction<'_>,
    room: &SeedRoom<'_>,
    now: OffsetDateTime,
) -> anyhow::Result<usize> {
    let fixtures = fixtures_for(room.subject)?;
    let room_id = id(room.label);
    let code = seed_code(room.label);
    rooms::insert(
        &mut **tx,
        &rooms::NewRoom {
            id: room_id,
            teacher_id: room.teacher_id,
            subject_id: id(&format!("subject:{}", room.subject)),
            code: code.as_str(),
            title: room.title,
            opening_text: Some(SEED_OPENING_TEXT),
            start_label_at: Some(now),
            end_label_at: Some(now + time::Duration::days(7)),
            duration_minutes: room.duration_minutes,
            shuffle_questions: true,
            shuffle_options: true,
            max_focus_violations: room.max_focus_violations,
        },
    )
    .await?;
    rooms::replace_target_classes(tx, room_id, room.target_classes).await?;
    let mut written = 0usize;
    for i in 0..room.question_count {
        let f = &fixtures[i % fixtures.len()];
        let question_id = id(&format!("{}:q{i}", room.label));
        let body = if i < fixtures.len() {
            f.body.clone()
        } else {
            format!("({}) {}", i / fixtures.len() + 1, f.body)
        };
        let image_key = f
            .image
            .as_deref()
            .and_then(|name| room.image_keys.iter().find(|(n, _)| n == name))
            .map(|(_, key)| key.as_str());
        questions::insert(
            &mut **tx,
            &questions::NewQuestion {
                id: question_id,
                room_id,
                position: i32::try_from(i + 1).unwrap_or(i32::MAX),
                body: &body,
                image_key,
            },
        )
        .await?;
        for (j, option) in f.options.iter().enumerate() {
            questions::insert_option(
                &mut **tx,
                &questions::NewOption {
                    id: id(&format!("{}:q{i}:o{j}", room.label)),
                    question_id,
                    position: i32::try_from(j + 1).unwrap_or(i32::MAX),
                    body: Some(option),
                    image_key: None,
                    is_correct: j == f.answer,
                },
            )
            .await?;
        }
        written += 1;
    }
    let count = i32::try_from(written).unwrap_or(i32::MAX);
    rooms::set_question_count(&mut **tx, room_id, count, now).await?;
    if room.status == "active" {
        sqlx::query(
            "UPDATE rooms SET status = 'active', locked_at = $2, activated_at = $2 WHERE id = $1",
        )
        .bind(room_id)
        .bind(now)
        .execute(&mut **tx)
        .await?;
    } else if room.status == "closed" {
        // Ran four days ago, closed a day later (S7 history demo).
        let activated = now - time::Duration::days(CLOSED_ROOM_AGE_DAYS + 1);
        sqlx::query(
            "UPDATE rooms SET status = 'closed', locked_at = $2, activated_at = $2, closed_at = $3,
                   start_label_at = $2, end_label_at = $3
             WHERE id = $1",
        )
        .bind(room_id)
        .bind(activated)
        .bind(closed_room_closed_at(now))
        .execute(&mut **tx)
        .await?;
    }
    Ok(written)
}

/// How long ago the seeded closed rooms were closed.
const CLOSED_ROOM_AGE_DAYS: i64 = 3;

fn closed_room_closed_at(now: OffsetDateTime) -> OffsetDateTime {
    now - time::Duration::days(CLOSED_ROOM_AGE_DAYS)
}

/// Small deterministic xorshift stream seeded from a label (same idea as
/// [`seed_code`]), so every machine gets the same attempts and scores.
struct SeedRng(u64);

impl SeedRng {
    fn from_label(label: &str) -> Self {
        let state = label.bytes().fold(0x9e37_79b9_7f4a_7c15u64, |acc, b| {
            (acc ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        }) | 1;
        Self(state)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 >> 11
    }

    /// Uniform-ish value in `0..n` (`n > 0`).
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

/// Questions of a room with their option ids (teacher order) and the key.
struct SeedQuestion {
    id: Uuid,
    option_ids: Vec<Uuid>,
    correct: Uuid,
}

async fn seed_questions_of(
    tx: &mut PgTransaction<'_>,
    room_id: Uuid,
) -> anyhow::Result<Vec<SeedQuestion>> {
    let mut out: Vec<SeedQuestion> = questions::list_for_room(&mut **tx, room_id)
        .await?
        .into_iter()
        .map(|q| SeedQuestion {
            id: q.id,
            option_ids: Vec::new(),
            correct: Uuid::nil(),
        })
        .collect();
    for o in questions::options_for_room(&mut **tx, room_id).await? {
        if let Some(q) = out.iter_mut().find(|q| q.id == o.question_id) {
            q.option_ids.push(o.id);
            if o.is_correct {
                q.correct = o.id;
            }
        }
    }
    Ok(out)
}

fn option_order_json(questions: &[SeedQuestion]) -> serde_json::Value {
    let map: serde_json::Map<String, serde_json::Value> = questions
        .iter()
        .map(|q| (q.id.to_string(), serde_json::json!(q.option_ids)))
        .collect();
    serde_json::Value::Object(map)
}

/// Attempts for a closed room (`docs/TRD.md` 15: "attempt dengan nilai dan
/// pelanggaran beragam"): about one student in nine never starts ("Tidak
/// mengerjakan"); the rest answer according to a per-student ability, leave
/// a few questions blank, and end through the real `finalize_attempt` with
/// a mix of `manual`, `time_up`, `focus_violation` (two counted violations)
/// and `room_closed`; some rows also carry a warned violation (half of them
/// with an amnesty) or a `page_closed` note. Returns the number of attempts written.
async fn seed_closed_attempts(
    tx: &mut PgTransaction<'_>,
    room_label: &str,
    students: &[(String, Uuid)],
    now: OffsetDateTime,
) -> anyhow::Result<usize> {
    let room_id = id(room_label);
    let questions = seed_questions_of(tx, room_id).await?;
    let total = i32::try_from(questions.len()).unwrap_or(i32::MAX);
    let question_order: Vec<Uuid> = questions.iter().map(|q| q.id).collect();
    let option_order = option_order_json(&questions);
    let closed_at = closed_room_closed_at(now);
    let duration = time::Duration::minutes(60);
    let mut written = 0usize;

    for (username, class_id) in students {
        let label = format!("attempt:{room_label}:{username}");
        let mut rng = SeedRng::from_label(&label);
        if rng.below(9) == 0 {
            continue; // Tidak mengerjakan
        }
        let attempt_id = id(&label);
        let started_at = closed_at - time::Duration::hours(2)
            + time::Duration::minutes(i64::try_from(rng.below(30)).unwrap_or(0));
        attempts::insert_if_absent(
            &mut **tx,
            &attempts::NewAttempt {
                id: attempt_id,
                room_id,
                student_id: id(&format!("user:{username}")),
                class_id_snapshot: *class_id,
                started_at,
                deadline_at: started_at + duration,
                total_questions: total,
                question_order: &question_order,
                option_order: option_order.clone(),
                active_session_id: id(&format!("{label}:session")),
            },
        )
        .await?;

        // Ability 20–100 %: chance of answering a question correctly.
        let ability = 20 + rng.below(81);
        let mut seq = 0i64;
        for q in &questions {
            if rng.below(10) == 0 {
                continue; // left blank (counts as wrong, FR-28)
            }
            let option = if rng.below(100) < ability {
                q.correct
            } else {
                let wrong: Vec<Uuid> = q
                    .option_ids
                    .iter()
                    .copied()
                    .filter(|o| *o != q.correct)
                    .collect();
                let i = usize::try_from(rng.below(wrong.len() as u64)).unwrap_or(0);
                wrong.get(i).copied().unwrap_or(q.correct)
            };
            seq += 1;
            attempts::upsert_answer(
                &mut **tx,
                attempt_id,
                q.id,
                option,
                seq,
                started_at + time::Duration::minutes(seq),
            )
            .await?;
        }

        let (reason, submitted_at) = match rng.below(20) {
            0 => (SubmitReason::TimeUp, started_at + duration),
            1 => (
                SubmitReason::FocusViolation,
                started_at + time::Duration::minutes(5 + i64::try_from(rng.below(25)).unwrap_or(0)),
            ),
            2 => (SubmitReason::RoomClosed, closed_at),
            _ => (
                SubmitReason::Manual,
                started_at
                    + time::Duration::minutes(20 + i64::try_from(rng.below(35)).unwrap_or(0)),
            ),
        };
        let counted = match reason {
            SubmitReason::FocusViolation => 2,
            _ if rng.below(7) == 0 => 1,
            _ => 0,
        };
        for k in 0..counted {
            attempts::insert_violation(
                &mut **tx,
                id(&format!("{label}:violation:{k}")),
                attempt_id,
                "tab_hidden",
                started_at + time::Duration::minutes(3 + k),
                Some(2600),
            )
            .await?;
            attempts::increment_violation_count(&mut **tx, attempt_id).await?;
        }
        if counted == 1 && written.is_multiple_of(2) {
            // Every other warned student was forgiven by the teacher (S15):
            // the total stays 1, the active count is 0, one amnesty recorded.
            attempts::forgive_violations(&mut **tx, attempt_id).await?;
        }
        if rng.below(11) == 0 {
            // Recorded for the teacher's recap only, never counted (PM S6).
            attempts::insert_violation(
                &mut **tx,
                id(&format!("{label}:page_closed")),
                attempt_id,
                "page_closed",
                started_at + time::Duration::minutes(10),
                None,
            )
            .await?;
        }
        finalize_attempt(tx, attempt_id, reason, submitted_at)
            .await
            .map_err(|e| anyhow::anyhow!("finalize attempt seed gagal: {}", e.message))?;
        written += 1;
    }
    Ok(written)
}

/// A running attempt (started five minutes ago, two answers saved) in an
/// active room, for the close-room demo.
async fn seed_running_attempt(
    tx: &mut PgTransaction<'_>,
    room_label: &str,
    username: &str,
    class_id: Uuid,
    now: OffsetDateTime,
) -> anyhow::Result<()> {
    let room_id = id(room_label);
    let questions = seed_questions_of(tx, room_id).await?;
    let label = format!("attempt:{room_label}:{username}");
    let attempt_id = id(&label);
    let started_at = now - time::Duration::minutes(5);
    attempts::insert_if_absent(
        &mut **tx,
        &attempts::NewAttempt {
            id: attempt_id,
            room_id,
            student_id: id(&format!("user:{username}")),
            class_id_snapshot: class_id,
            started_at,
            deadline_at: started_at + time::Duration::minutes(60),
            total_questions: i32::try_from(questions.len()).unwrap_or(i32::MAX),
            question_order: &questions.iter().map(|q| q.id).collect::<Vec<_>>(),
            option_order: option_order_json(&questions),
            active_session_id: id(&format!("{label}:session")),
        },
    )
    .await?;
    for (i, q) in questions.iter().take(2).enumerate() {
        let seq = i64::try_from(i + 1).unwrap_or(1);
        attempts::upsert_answer(&mut **tx, attempt_id, q.id, q.correct, seq, started_at).await?;
    }
    Ok(())
}

/// 10-digit NISN unique per (class, n): class index × 1000 + n, prefixed.
fn nisn_seed(class_name: &str, n: usize) -> u64 {
    let class_code: u64 = class_name.bytes().fold(0u64, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u64::from(b))
    }) % 10_000;
    1_000_000 + class_code * 100 + n as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_is_refused() {
        assert!(ensure_allowed(AppEnv::Production).is_err());
        assert!(ensure_allowed(AppEnv::Development).is_ok());
        assert!(ensure_allowed(AppEnv::Staging).is_ok());
    }

    #[test]
    fn ids_are_deterministic() {
        assert_eq!(id("class:7A"), id("class:7A"));
        assert_ne!(id("class:7A"), id("class:7B"));
    }

    #[test]
    fn fixtures_are_valid_single_choice_questions() {
        for (subject, _) in FIXTURES {
            let items = fixtures_for(subject).unwrap();
            assert_eq!(items.len(), 10, "{subject}");
            assert_eq!(
                items.iter().filter(|f| f.image.is_some()).count(),
                2,
                "{subject}: dua soal bergambar"
            );
            for f in &items {
                assert!((2..=5).contains(&f.options.len()));
                assert!(f.answer < f.options.len());
                if let Some(img) = &f.image {
                    assert!(
                        IMAGES.iter().any(|(n, _)| n == img),
                        "gambar {img} tidak ada"
                    );
                }
            }
        }
    }

    #[test]
    fn seed_codes_are_deterministic_and_distinct() {
        assert_eq!(seed_code("room:a").as_str(), seed_code("room:a").as_str());
        assert_ne!(seed_code("room:a").as_str(), seed_code("room:b").as_str());
    }

    #[test]
    fn nisn_is_ten_digits_and_unique_within_profile() {
        let mut seen = std::collections::HashSet::new();
        for class in ["7A", "7B", "8A", "9J"] {
            for n in 1..=34 {
                let nisn = format!("{:010}", nisn_seed(class, n));
                assert_eq!(nisn.len(), 10);
                assert!(seen.insert(nisn));
            }
        }
    }
}
