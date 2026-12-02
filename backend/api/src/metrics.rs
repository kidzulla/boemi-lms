//! Lightweight Prometheus metrics (`docs/TRD.md` 8, "Observability"): latency
//! per endpoint, response classes (error rate), running attempts, auto-submit
//! lag, and DB pool usage. Served on a separate internal listener
//! (`METRICS_ADDR`), never through Caddy.
//!
//! Hand-rolled on purpose: a mutex-guarded map of fixed-bucket histograms is
//! plenty for one process at a few hundred requests per second and adds no
//! dependency to the 2 GB server image.

use std::{
    collections::BTreeMap,
    fmt::Write as _,
    sync::{Arc, Mutex},
    time::Instant,
};

use axum::{
    Router,
    extract::{MatchedPath, Request, State},
    http::{HeaderValue, header},
    middleware::Next,
    response::{IntoResponse, Response},
    routing::get,
};
use time::{Duration, OffsetDateTime};

use crate::state::AppState;

/// Upper bounds (seconds) of the latency buckets; chosen around the TRD 8
/// targets (autosave p95 < 100 ms, start/submit p95 < 300 ms).
pub const BUCKETS: [f64; 12] = [
    0.005, 0.01, 0.025, 0.05, 0.1, 0.2, 0.3, 0.5, 1.0, 2.5, 5.0, 10.0,
];

#[derive(Debug, Default, Clone)]
struct RouteStats {
    /// Non-cumulative counts per bucket; the last slot is `+Inf`.
    buckets: [u64; BUCKETS.len() + 1],
    count: u64,
    sum_seconds: f64,
    /// Responses by class: index 0 = 1xx … 4 = 5xx.
    classes: [u64; 5],
}

/// Per-route HTTP statistics, shared by every request.
#[derive(Debug, Default)]
pub struct HttpMetrics {
    routes: Mutex<BTreeMap<(String, String), RouteStats>>,
}

impl HttpMetrics {
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Records one finished request.
    pub fn observe(&self, method: &str, route: &str, status: u16, seconds: f64) {
        let Ok(mut routes) = self.routes.lock() else {
            return;
        };
        let stats = routes
            .entry((method.to_owned(), route.to_owned()))
            .or_default();
        let slot = BUCKETS
            .iter()
            .position(|le| seconds <= *le)
            .unwrap_or(BUCKETS.len());
        stats.buckets[slot] += 1;
        stats.count += 1;
        stats.sum_seconds += seconds;
        let class = usize::from(status / 100).clamp(1, 5) - 1;
        stats.classes[class] += 1;
    }

    /// Prometheus text exposition of the HTTP series.
    pub fn render(&self, out: &mut String) {
        let routes = match self.routes.lock() {
            Ok(r) => r.clone(),
            Err(_) => return,
        };
        out.push_str(
            "# HELP boemi_http_request_duration_seconds Latensi request per endpoint.\n\
             # TYPE boemi_http_request_duration_seconds histogram\n",
        );
        for ((method, route), s) in &routes {
            let labels = format!("method=\"{method}\",route=\"{}\"", escape(route));
            let mut cumulative = 0;
            for (i, le) in BUCKETS.iter().enumerate() {
                cumulative += s.buckets[i];
                let _ = writeln!(
                    out,
                    "boemi_http_request_duration_seconds_bucket{{{labels},le=\"{le}\"}} {cumulative}"
                );
            }
            let _ = writeln!(
                out,
                "boemi_http_request_duration_seconds_bucket{{{labels},le=\"+Inf\"}} {}",
                s.count
            );
            let _ = writeln!(
                out,
                "boemi_http_request_duration_seconds_sum{{{labels}}} {}",
                s.sum_seconds
            );
            let _ = writeln!(
                out,
                "boemi_http_request_duration_seconds_count{{{labels}}} {}",
                s.count
            );
        }
        out.push_str(
            "# HELP boemi_http_responses_total Jumlah respons per kelas status (untuk error rate).\n\
             # TYPE boemi_http_responses_total counter\n",
        );
        for ((method, route), s) in &routes {
            for (i, n) in s.classes.iter().enumerate() {
                if *n > 0 {
                    let _ = writeln!(
                        out,
                        "boemi_http_responses_total{{method=\"{method}\",route=\"{}\",class=\"{}xx\"}} {n}",
                        escape(route),
                        i + 1
                    );
                }
            }
        }
    }
}

fn escape(v: &str) -> String {
    v.replace('\\', "\\\\").replace('"', "\\\"")
}

/// `route_layer` middleware: times every matched route. Unmatched requests
/// (404 fallback) are not recorded, so the label set stays bounded.
pub async fn track(State(metrics): State<Arc<HttpMetrics>>, req: Request, next: Next) -> Response {
    let route = req
        .extensions()
        .get::<MatchedPath>()
        .map(|p| p.as_str().to_owned());
    let method = req.method().as_str().to_owned();
    let started = Instant::now();
    let response = next.run(req).await;
    if let Some(route) = route {
        metrics.observe(
            &method,
            &route,
            response.status().as_u16(),
            started.elapsed().as_secs_f64(),
        );
    }
    response
}

/// Router for the internal listener: only `GET /metrics`.
pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/metrics", get(scrape))
        .with_state(state)
}

async fn scrape(State(state): State<AppState>) -> Response {
    let mut out = String::with_capacity(16 * 1024);
    let _ = writeln!(
        out,
        "# HELP boemi_app_info Versi aplikasi terpasang.\n# TYPE boemi_app_info gauge\nboemi_app_info{{version=\"{}\"}} 1",
        escape(&state.config.app_version)
    );
    state.metrics.render(&mut out);
    render_db(&state, &mut out).await;
    let mut response = out.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; version=0.0.4; charset=utf-8"),
    );
    response
}

async fn render_db(state: &AppState, out: &mut String) {
    let pool = &state.pool;
    let size = pool.size();
    let idle = u32::try_from(pool.num_idle()).unwrap_or(u32::MAX);
    let _ = writeln!(
        out,
        "# HELP boemi_db_pool_connections Koneksi pool database per keadaan.\n\
         # TYPE boemi_db_pool_connections gauge\n\
         boemi_db_pool_connections{{state=\"in_use\"}} {}\n\
         boemi_db_pool_connections{{state=\"idle\"}} {idle}\n\
         # HELP boemi_db_pool_max Batas koneksi pool (DB_POOL_MAX).\n\
         # TYPE boemi_db_pool_max gauge\n\
         boemi_db_pool_max {}",
        size.saturating_sub(idle),
        state.config.db_pool_max
    );

    let now = OffsetDateTime::now_utc();
    let grace = Duration::seconds(i64::try_from(state.config.autosave_grace_seconds).unwrap_or(0));
    match attempt_gauges(pool, now, grace).await {
        Ok((running, lag)) => {
            let _ = writeln!(
                out,
                "# HELP boemi_attempts_in_progress Attempt yang belum dikirim.\n\
                 # TYPE boemi_attempts_in_progress gauge\n\
                 boemi_attempts_in_progress {running}\n\
                 # HELP boemi_autosubmit_lag_seconds Keterlambatan auto-submit: attempt terbuka tertua yang melewati deadline + grace.\n\
                 # TYPE boemi_autosubmit_lag_seconds gauge\n\
                 boemi_autosubmit_lag_seconds {lag}\n\
                 # HELP boemi_db_up 1 bila query metrik ke database berhasil.\n\
                 # TYPE boemi_db_up gauge\n\
                 boemi_db_up 1"
            );
        }
        Err(error) => {
            tracing::warn!(%error, "metrics: query database gagal");
            out.push_str("# TYPE boemi_db_up gauge\nboemi_db_up 0\n");
        }
    }
}

/// `(running attempts, auto-submit lag in seconds)`.
pub async fn attempt_gauges(
    pool: &sqlx::PgPool,
    now: OffsetDateTime,
    grace: Duration,
) -> Result<(i64, f64), sqlx::Error> {
    let due_before = now - grace;
    let row = sqlx::query!(
        r#"SELECT
             count(*) AS "running!",
             COALESCE(
               EXTRACT(EPOCH FROM ($1::timestamptz - min(deadline_at) FILTER (WHERE deadline_at < $1)))::float8,
               0
             ) AS "lag!"
           FROM attempts
           WHERE submitted_at IS NULL"#,
        due_before,
    )
    .fetch_one(pool)
    .await?;
    Ok((row.running, row.lag))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn histogram_is_cumulative_and_counts_classes() {
        let m = HttpMetrics::default();
        m.observe("PUT", "/a", 200, 0.004);
        m.observe("PUT", "/a", 200, 0.09);
        m.observe("PUT", "/a", 503, 20.0);
        let mut out = String::new();
        m.render(&mut out);
        assert!(out.contains(
            "boemi_http_request_duration_seconds_bucket{method=\"PUT\",route=\"/a\",le=\"0.005\"} 1"
        ));
        assert!(out.contains(
            "boemi_http_request_duration_seconds_bucket{method=\"PUT\",route=\"/a\",le=\"0.1\"} 2"
        ));
        assert!(out.contains(
            "boemi_http_request_duration_seconds_bucket{method=\"PUT\",route=\"/a\",le=\"10\"} 2"
        ));
        assert!(out.contains(
            "boemi_http_request_duration_seconds_bucket{method=\"PUT\",route=\"/a\",le=\"+Inf\"} 3"
        ));
        assert!(
            out.contains("boemi_http_responses_total{method=\"PUT\",route=\"/a\",class=\"5xx\"} 1")
        );
        assert!(
            out.contains("boemi_http_responses_total{method=\"PUT\",route=\"/a\",class=\"2xx\"} 2")
        );
    }
}
