//! Shared fixtures for integration tests. Each [`TestApp`] gets a fresh
//! database (`boemi_test_<random>`) created from `DATABASE_URL`, migrated with
//! the embedded migrator, and dropped when the fixture is dropped.
//!
//! Requests go through [`TestApp::send`], which adds the headers a browser
//! behind Caddy would send (`X-Requested-With` for CSRF, `X-Forwarded-For`
//! for the login rate limiter).

pub mod fake_ai;

use axum::{
    Router,
    body::Body,
    http::{HeaderMap, HeaderValue, Method, Request, StatusCode, header},
};
use boemi_api::{AppState, auth::SESSION_COOKIE, build_router};
use boemi_domain::auth::{AccountStatus, Role};
use boemi_infra::{
    AppEnv, Config,
    repos::{
        classes, subjects, teaching_assignments,
        users::{self, NewUser, UserRecord},
    },
};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use sqlx::{Connection, Executor, PgConnection, PgPool, postgres::PgPoolOptions};
use tower::ServiceExt;
use uuid::Uuid;

pub const SETUP_TOKEN: &str = "test-setup-token";
pub const DEFAULT_PASSWORD: &str = "rahasia-kuat";
pub const TEST_IP: &str = "203.0.113.10";
/// Test-only `AI_SECRET_KEY`: base64 of 32 fixed bytes, never used elsewhere.
pub const AI_SECRET_KEY: &str = "cXVpeml6LXRlc3QtYWktc2VjcmV0LWtleS0zMmJ5dGU=";

pub struct TestApp {
    pool: PgPool,
    state: AppState,
    admin_url: String,
    db_name: String,
}

impl TestApp {
    /// Creates an isolated, migrated database and an app state pointing at it.
    pub async fn spawn() -> Self {
        let base_url = std::env::var("DATABASE_URL")
            .expect("DATABASE_URL harus diset ke Postgres untuk tes integrasi");
        let db_name = format!("boemi_test_{}", unique_suffix());

        let mut admin = PgConnection::connect(&base_url)
            .await
            .expect("gagal konek ke DATABASE_URL");
        admin
            .execute(format!(r#"CREATE DATABASE "{db_name}""#).as_str())
            .await
            .expect("gagal membuat database tes");

        let db_url = replace_database(&base_url, &db_name);
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(&db_url)
            .await
            .expect("gagal konek ke database tes");
        boemi_infra::run_migrations(&pool)
            .await
            .expect("migrasi gagal di database tes");

        let config = Config {
            app_env: AppEnv::Development,
            app_version: "test".to_owned(),
            http_addr: "127.0.0.1:0".to_owned(),
            database_url: db_url,
            db_pool_max: 5,
            session_ttl_hours: 12,
            cookie_secure: false,
            argon2_max_concurrent: 1,
            image_storage_dir: std::env::temp_dir().join("boemi-test-images"),
            image_max_bytes: 2_097_152,
            autosave_grace_seconds: 3,
            sweeper_interval_seconds: 5,
            focus_blur_threshold_ms: 2000,
            setup_token: Some(SETUP_TOKEN.to_owned()),
            image_url_signing_key: Some("dGVzdC1zaWduaW5nLWtleS0zMi1ieXRlcy1sb25nISE=".to_owned()),
            room_max_questions: 100,
            room_max_options: 5,
            report_utc_offset: boemi_infra::config::DEFAULT_REPORT_OFFSET,
            monitor_max_rooms: 10,
            monitor_max_streams: 200,
            metrics_addr: None,
            backup_dir: std::env::temp_dir().join(format!("boemi-test-backups-{db_name}")),
            update_check: false,
            update_check_url: None,
            login_rate_limit_per_minute: 0,
            ai_secret_key: Some(AI_SECRET_KEY.to_owned()),
            ai_timeout_seconds: 120,
            ai_max_concurrent: 4,
            ai_fake_provider: false,
            ai_base_url_override: None,
        };
        let mut state = AppState::new(pool.clone(), config).expect("state aplikasi gagal dibuat");
        // The 10 s production budget trips under nextest's parallel load.
        state.image_processor = boemi_infra::ImageProcessor::with_timeout(
            state.config.image_max_bytes,
            std::time::Duration::from_secs(120),
        );

        Self {
            pool,
            state,
            admin_url: base_url,
            db_name,
        }
    }

    /// Same as [`TestApp::spawn`] but with `SETUP_TOKEN` unset.
    pub async fn spawn_without_setup_token() -> Self {
        let mut app = Self::spawn().await;
        let mut config = app.state.config.as_ref().clone();
        config.setup_token = None;
        app.state = AppState::new(app.pool.clone(), config).expect("state aplikasi gagal dibuat");
        app
    }

    /// A router sharing this app's state (session cache, rate limiter).
    pub fn router(&self) -> Router {
        build_router(self.state.clone())
    }

    pub fn state(&self) -> &AppState {
        &self.state
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    pub fn config(&self) -> &Config {
        &self.state.config
    }

    /// Sends a request with the browser-behind-Caddy headers added.
    pub async fn send(&self, req: TestRequest) -> TestResponse {
        self.send_via(self.router(), req).await
    }

    /// Sends without reading the body: for endpoints that stream forever
    /// (`GET /monitor/events`, S13). The caller reads frames from the body.
    pub async fn open_via(&self, router: Router, req: TestRequest) -> axum::response::Response {
        router
            .oneshot(req.into_request())
            .await
            .expect("router gagal memproses request")
    }

    /// Sends through a specific router (e.g. one built by the test).
    pub async fn send_via(&self, router: Router, req: TestRequest) -> TestResponse {
        let res = router
            .oneshot(req.into_request())
            .await
            .expect("router gagal memproses request");
        let status = res.status();
        let headers = res.headers().clone();
        let bytes = res
            .into_body()
            .collect()
            .await
            .expect("gagal membaca body")
            .to_bytes();
        let json = serde_json::from_slice(&bytes).ok();
        TestResponse {
            status,
            headers,
            json,
            bytes: bytes.to_vec(),
        }
    }

    /// Runs the wizard with sensible defaults; returns the admin username.
    pub async fn complete_setup(&self) -> String {
        let res = self
            .send(TestRequest::post("/api/v1/setup").json(json!({
                "setup_token": SETUP_TOKEN,
                "school_name": "SMP Nusantara 1",
                "admin_full_name": "Operator Sekolah",
                "admin_username": "admin",
                "admin_password": DEFAULT_PASSWORD,
            })))
            .await;
        assert_eq!(
            res.status,
            StatusCode::CREATED,
            "setup gagal: {:?}",
            res.json
        );
        "admin".to_owned()
    }

    /// Logs in and returns the session cookie value, panicking on failure.
    pub async fn login(&self, username: &str, password: &str) -> String {
        let res = self
            .send(TestRequest::post("/api/v1/auth/login").json(json!({
                "username": username,
                "password": password,
            })))
            .await;
        assert_eq!(
            res.status,
            StatusCode::OK,
            "login {username} gagal: {:?}",
            res.json
        );
        res.session_cookie()
            .expect("login tidak mengembalikan cookie sesi")
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        // The test's own runtime is shutting down when the fixture drops, so a
        // task spawned on it never runs (that leaked thousands of databases).
        // Drop synchronously instead: a short-lived thread with its own
        // runtime connects to the admin database and force-drops ours, which
        // also terminates this pool's connections.
        let admin_url = self.admin_url.clone();
        let db_name = self.db_name.clone();
        let cleanup = std::thread::spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                if let Ok(mut admin) = PgConnection::connect(&admin_url).await {
                    let _ = admin
                        .execute(
                            format!(r#"DROP DATABASE IF EXISTS "{db_name}" WITH (FORCE)"#).as_str(),
                        )
                        .await;
                }
            });
        });
        let _ = cleanup.join();
    }
}

/// Request builder with the default browser headers.
pub struct TestRequest {
    method: Method,
    path: String,
    body: Option<Value>,
    raw_body: Option<(String, Vec<u8>)>,
    cookie: Option<String>,
    requested_with: bool,
    ip: String,
    extra_headers: Vec<(String, String)>,
}

impl TestRequest {
    pub fn new(method: Method, path: &str) -> Self {
        Self {
            method,
            path: path.to_owned(),
            body: None,
            raw_body: None,
            cookie: None,
            requested_with: true,
            ip: TEST_IP.to_owned(),
            extra_headers: Vec::new(),
        }
    }

    pub fn get(path: &str) -> Self {
        Self::new(Method::GET, path)
    }

    pub fn post(path: &str) -> Self {
        Self::new(Method::POST, path)
    }

    pub fn put(path: &str) -> Self {
        Self::new(Method::PUT, path)
    }

    pub fn patch(path: &str) -> Self {
        Self::new(Method::PATCH, path)
    }

    pub fn delete(path: &str) -> Self {
        Self::new(Method::DELETE, path)
    }

    /// Arbitrary header, e.g. `If-None-Match`.
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.extra_headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// `multipart/form-data` body with one file part named `field`.
    pub fn multipart_file(
        mut self,
        field: &str,
        filename: &str,
        content_type: &str,
        bytes: &[u8],
    ) -> Self {
        let boundary = "----boemi-test-boundary";
        let mut body = Vec::new();
        body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"{field}\"; filename=\"{filename}\"\r\nContent-Type: {content_type}\r\n\r\n"
            )
            .as_bytes(),
        );
        body.extend_from_slice(bytes);
        body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
        self.raw_body = Some((format!("multipart/form-data; boundary={boundary}"), body));
        self
    }

    pub fn json(mut self, body: Value) -> Self {
        self.body = Some(body);
        self
    }

    /// Attaches a session cookie value as returned by [`TestApp::login`].
    pub fn session(mut self, cookie: &str) -> Self {
        self.cookie = Some(cookie.to_owned());
        self
    }

    /// Drops the `X-Requested-With` header (simulates a cross-site form post).
    pub fn without_requested_with(mut self) -> Self {
        self.requested_with = false;
        self
    }

    /// Client IP seen by the login rate limiter (`X-Forwarded-For`).
    pub fn from_ip(mut self, ip: &str) -> Self {
        self.ip = ip.to_owned();
        self
    }

    pub fn into_request(self) -> Request<Body> {
        let mut builder = Request::builder()
            .method(self.method)
            .uri(self.path)
            .header("x-forwarded-for", self.ip);
        if self.requested_with {
            builder = builder.header("x-requested-with", "XMLHttpRequest");
        }
        if let Some(cookie) = self.cookie {
            builder = builder.header(header::COOKIE, format!("{SESSION_COOKIE}={cookie}"));
        }
        for (name, value) in self.extra_headers {
            builder = builder.header(name, value);
        }
        match (self.body, self.raw_body) {
            (Some(body), _) => builder
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(body.to_string())),
            (None, Some((content_type, bytes))) => builder
                .header(header::CONTENT_TYPE, content_type)
                .body(Body::from(bytes)),
            (None, None) => builder.body(Body::empty()),
        }
        .expect("request tidak valid")
    }
}

pub struct TestResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub json: Option<Value>,
    /// Raw body for non-JSON responses (images).
    pub bytes: Vec<u8>,
}

impl TestResponse {
    pub fn code(&self) -> Option<&str> {
        self.json.as_ref()?.get("code")?.as_str()
    }

    pub fn message(&self) -> Option<&str> {
        self.json.as_ref()?.get("message")?.as_str()
    }

    /// `fields[].message` for one field of a `VALIDATION_ERROR`.
    pub fn field_message(&self, field: &str) -> Option<&str> {
        self.json
            .as_ref()?
            .get("fields")?
            .as_array()?
            .iter()
            .find(|f| f.get("field").and_then(Value::as_str) == Some(field))?
            .get("message")?
            .as_str()
    }

    /// `json[key]` as a string, panicking with context when absent.
    pub fn str(&self, key: &str) -> &str {
        self.json
            .as_ref()
            .and_then(|j| j.get(key))
            .and_then(Value::as_str)
            .unwrap_or_else(|| panic!("field `{key}` tidak ada di {:?}", self.json))
    }

    pub fn i64(&self, key: &str) -> i64 {
        self.json
            .as_ref()
            .and_then(|j| j.get(key))
            .and_then(Value::as_i64)
            .unwrap_or_else(|| panic!("field `{key}` tidak ada di {:?}", self.json))
    }

    /// Value of the `boemi_session` cookie from `Set-Cookie`, if any.
    pub fn session_cookie(&self) -> Option<String> {
        self.set_cookie()
            .and_then(|c| {
                c.strip_prefix(&format!("{SESSION_COOKIE}="))
                    .map(str::to_owned)
            })
            .map(|rest| rest.split(';').next().unwrap_or_default().to_owned())
            .filter(|v| !v.is_empty())
    }

    pub fn set_cookie(&self) -> Option<&str> {
        self.headers
            .get_all(header::SET_COOKIE)
            .iter()
            .filter_map(|v: &HeaderValue| v.to_str().ok())
            .find(|c| c.starts_with(SESSION_COOKIE))
    }
}

/// Inserts a user directly (bypassing the wizard) with a hashed password.
pub struct UserBuilder {
    role: Role,
    username: String,
    password: String,
    full_name: String,
    status: AccountStatus,
    nisn: Option<String>,
    class_id: Option<Uuid>,
}

impl UserBuilder {
    pub fn new(role: Role) -> Self {
        let username = match role {
            Role::SuperAdmin => "admin",
            Role::Teacher => "guru",
            Role::Student => "siswa",
            Role::Proctor => "pengawas",
        };
        Self {
            role,
            username: username.to_owned(),
            password: DEFAULT_PASSWORD.to_owned(),
            full_name: format!("Akun {}", role.as_str()),
            status: AccountStatus::Active,
            nisn: None,
            class_id: None,
        }
    }

    pub fn username(mut self, username: &str) -> Self {
        self.username = username.to_owned();
        self
    }

    pub fn password(mut self, password: &str) -> Self {
        self.password = password.to_owned();
        self
    }

    pub fn full_name(mut self, full_name: &str) -> Self {
        self.full_name = full_name.to_owned();
        self
    }

    pub fn inactive(mut self) -> Self {
        self.status = AccountStatus::Inactive;
        self
    }

    pub fn nisn(mut self, nisn: &str) -> Self {
        self.nisn = Some(nisn.to_owned());
        self
    }

    pub fn class_id(mut self, class_id: Uuid) -> Self {
        self.class_id = Some(class_id);
        self
    }

    pub async fn insert(self, app: &TestApp) -> UserRecord {
        let hash = app
            .state()
            .hasher
            .hash(&self.password)
            .await
            .expect("hash password gagal");
        users::insert(
            app.pool(),
            &NewUser {
                id: Uuid::now_v7(),
                role: self.role,
                username: &self.username,
                password_hash: &hash,
                full_name: &self.full_name,
                nisn: self.nisn.as_deref(),
                class_id: self.class_id,
                status: self.status,
            },
        )
        .await
        .expect("insert user gagal");
        users::find_by_username(app.pool(), &self.username)
            .await
            .expect("query user gagal")
            .expect("user tidak ditemukan setelah insert")
    }
}

/// Asserts that `path` answers `401` without a session, `403` for every role
/// not in `allowed`, and anything but 401/403 for the allowed roles. Reuse
/// this in every slice for "setiap endpoint menolak peran yang salah".
pub async fn assert_role_matrix(
    app: &TestApp,
    router: Router,
    method: Method,
    path: &str,
    body: Option<Value>,
    allowed: &[Role],
) {
    let build = |cookie: Option<&str>| {
        let mut req = TestRequest::new(method.clone(), path);
        if let Some(body) = &body {
            req = req.json(body.clone());
        }
        if let Some(cookie) = cookie {
            req = req.session(cookie);
        }
        req
    };

    let anonymous = app.send_via(router.clone(), build(None)).await;
    assert_eq!(
        anonymous.status,
        StatusCode::UNAUTHORIZED,
        "{method} {path} tanpa sesi harus 401, dapat {} {:?}",
        anonymous.status,
        anonymous.json
    );
    assert_eq!(anonymous.code(), Some("UNAUTHENTICATED"));

    for role in Role::ALL {
        let username = format!("matrix_{}", role.as_str());
        let existing = users::find_by_username(app.pool(), &username)
            .await
            .expect("query user gagal");
        if existing.is_none() {
            UserBuilder::new(role).username(&username).insert(app).await;
        }
        let cookie = app.login(&username, DEFAULT_PASSWORD).await;
        let res = app.send_via(router.clone(), build(Some(&cookie))).await;
        if allowed.contains(&role) {
            assert!(
                res.status != StatusCode::UNAUTHORIZED && res.status != StatusCode::FORBIDDEN,
                "{method} {path} harus boleh untuk {role}, dapat {} {:?}",
                res.status,
                res.json
            );
        } else {
            assert_eq!(
                res.status,
                StatusCode::FORBIDDEN,
                "{method} {path} harus 403 untuk {role}, dapat {} {:?}",
                res.status,
                res.json
            );
            assert_eq!(res.code(), Some("FORBIDDEN"));
        }
    }
}

fn unique_suffix() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    format!("{nanos:x}_{}", std::process::id())
}

/// Swaps the database name at the end of a `postgres://.../<db>` URL.
fn replace_database(url: &str, db_name: &str) -> String {
    let (head, tail) = url.rsplit_once('/').unwrap_or((url, ""));
    let query = tail
        .split_once('?')
        .map(|(_, q)| format!("?{q}"))
        .unwrap_or_default();
    format!("{head}/{db_name}{query}")
}

/// A teacher who teaches `subject` in `class` (S3 fixtures): returns the
/// session cookie plus the ids a room request needs.
pub struct TeacherFixture {
    pub cookie: String,
    pub teacher_id: Uuid,
    pub subject_id: Uuid,
    pub class_id: Uuid,
}

pub async fn seed_subject(app: &TestApp, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    subjects::insert(app.pool(), id, name)
        .await
        .expect("insert subject gagal");
    id
}

pub async fn seed_class(app: &TestApp, name: &str, year: &str) -> Uuid {
    let id = Uuid::now_v7();
    classes::insert(app.pool(), id, name, year)
        .await
        .expect("insert class gagal");
    id
}

pub async fn assign(app: &TestApp, teacher_id: Uuid, subject_id: Uuid, class_id: Uuid) {
    teaching_assignments::insert(app.pool(), teacher_id, subject_id, class_id)
        .await
        .expect("insert teaching assignment gagal");
}

/// Inserts a teacher `username` teaching a fresh subject in a fresh class
/// and logs in.
pub async fn teacher_with_assignment(app: &TestApp, username: &str) -> TeacherFixture {
    let teacher = UserBuilder::new(Role::Teacher)
        .username(username)
        .insert(app)
        .await;
    let subject_id = seed_subject(app, &format!("Mapel {username}")).await;
    let class_id = seed_class(app, &format!("K-{username}"), "2026/2027").await;
    assign(app, teacher.id, subject_id, class_id).await;
    let cookie = app.login(username, DEFAULT_PASSWORD).await;
    TeacherFixture {
        cookie,
        teacher_id: teacher.id,
        subject_id,
        class_id,
    }
}
