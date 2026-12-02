//! S10 (ADR-15, `docs/TRD.md` 7): a proctor may only reach `/me`,
//! `/auth/*`, `/public/*`, and `/monitor/*`. Every other endpoint in the
//! OpenAPI document must answer `403 FORBIDDEN` for a proctor session, so
//! endpoints added later are covered without editing this test. Endpoints
//! that need no session at all are listed explicitly in `NO_SESSION`.

use axum::http::{Method, StatusCode};
use boemi_api::{API_PREFIX, ApiDoc};
use boemi_domain::auth::Role;
use boemi_test_support::{DEFAULT_PASSWORD, TestApp, TestRequest, UserBuilder};
use serde_json::json;
use utoipa::OpenApi;
use uuid::Uuid;

/// Prefixes a proctor is allowed to use, plus the exact path `/me`.
const PROCTOR_ALLOWED_PREFIXES: [&str; 3] = ["/auth/", "/public/", "/monitor/"];

/// Endpoints that never look at the session (health, setup wizard, signed
/// image URLs). Kept explicit so a new unauthenticated endpoint is a
/// conscious decision.
const NO_SESSION: [(&str, &str); 5] = [
    ("GET", "/health"),
    ("GET", "/setup/status"),
    ("POST", "/setup"),
    ("POST", "/auth/login"),
    ("GET", "/images/{key}"),
];

fn operations() -> Vec<(Method, String)> {
    let doc = ApiDoc::openapi();
    let mut out = Vec::new();
    for (path, item) in &doc.paths.paths {
        let methods = [
            (Method::GET, item.get.is_some()),
            (Method::POST, item.post.is_some()),
            (Method::PUT, item.put.is_some()),
            (Method::PATCH, item.patch.is_some()),
            (Method::DELETE, item.delete.is_some()),
        ];
        for (method, present) in methods {
            if present {
                out.push((method, path.clone()));
            }
        }
    }
    out
}

/// Replaces OpenAPI path parameters with syntactically valid values so the
/// request reaches the role extractor instead of failing path parsing.
fn concrete(path: &str) -> String {
    let mut out = String::new();
    let mut rest = path;
    while let Some(start) = rest.find('{') {
        out.push_str(&rest[..start]);
        let end = rest[start..]
            .find('}')
            .map(|e| start + e)
            .unwrap_or(rest.len() - 1);
        let name = &rest[start + 1..end];
        out.push_str(&match name {
            "code" => "ABCDEF".to_owned(),
            "key" => "logo/x.webp".to_owned(),
            _ => Uuid::now_v7().to_string(),
        });
        rest = &rest[end + 1..];
    }
    out.push_str(rest);
    out
}

fn allowed_for_proctor(path: &str) -> bool {
    path == "/me" || PROCTOR_ALLOWED_PREFIXES.iter().any(|p| path.starts_with(p))
}

#[tokio::test]
async fn proctor_is_forbidden_everywhere_except_me_auth_public_and_monitor() {
    let app = TestApp::spawn().await;
    app.complete_setup().await;
    UserBuilder::new(Role::Proctor)
        .username("pengawas.01")
        .insert(&app)
        .await;
    let cookie = app.login("pengawas.01", DEFAULT_PASSWORD).await;
    let router = app.router();

    let ops = operations();
    for (method, path) in NO_SESSION {
        assert!(
            ops.iter().any(|(m, p)| m.as_str() == method && p == path),
            "{method} {path} tidak ada lagi di OpenAPI; perbarui NO_SESSION"
        );
    }

    let mut checked = 0;
    for (method, path) in &ops {
        // Logout would end the session used by the sweep; checked last.
        if NO_SESSION
            .iter()
            .any(|(m, p)| *m == method.as_str() && p == path)
            || path == "/auth/logout"
        {
            continue;
        }
        let mut req = TestRequest::new(method.clone(), &format!("{API_PREFIX}{}", concrete(path)))
            .session(&cookie);
        if matches!(*method, Method::POST | Method::PUT | Method::PATCH) {
            req = req.json(json!({}));
        }
        if path == "/monitor/events" {
            // The SSE stream never ends: only its status is checked.
            let status = app.open_via(router.clone(), req).await.status();
            assert_eq!(
                status,
                StatusCode::OK,
                "{method} {path} harus boleh untuk pengawas"
            );
            continue;
        }
        let res = app.send_via(router.clone(), req).await;
        if allowed_for_proctor(path) {
            assert_ne!(
                res.status,
                StatusCode::FORBIDDEN,
                "{method} {path} harus boleh untuk pengawas"
            );
            assert_ne!(res.status, StatusCode::UNAUTHORIZED, "{method} {path}");
        } else {
            assert_eq!(
                res.status,
                StatusCode::FORBIDDEN,
                "{method} {path} harus 403 untuk pengawas, dapat {} {:?}",
                res.status,
                res.json
            );
            assert_eq!(res.code(), Some("FORBIDDEN"), "{method} {path}");
            checked += 1;
        }
    }
    assert!(checked > 50, "hanya {checked} endpoint diperiksa");

    // The session survived the sweep; logout works for a proctor.
    let res = app
        .send_via(
            router.clone(),
            TestRequest::get("/api/v1/me").session(&cookie),
        )
        .await;
    assert_eq!(res.status, StatusCode::OK);
    assert_eq!(res.str("role"), "proctor");
    let res = app
        .send_via(
            router.clone(),
            TestRequest::post("/api/v1/auth/logout").session(&cookie),
        )
        .await;
    assert!(res.status.is_success(), "logout: {}", res.status);
    let res = app
        .send_via(router, TestRequest::get("/api/v1/me").session(&cookie))
        .await;
    assert_eq!(res.status, StatusCode::UNAUTHORIZED);
}

#[test]
fn path_parameters_are_made_concrete() {
    let p = concrete("/student/attempts/{id}/answers/{qid}");
    assert!(!p.contains('{'), "{p}");
    assert_eq!(concrete("/student/rooms/{code}"), "/student/rooms/ABCDEF");
    assert!(allowed_for_proctor("/me"));
    assert!(allowed_for_proctor("/auth/logout"));
    assert!(!allowed_for_proctor("/media"));
    assert!(!allowed_for_proctor("/uploads/images"));
    assert!(allowed_for_proctor("/monitor/snapshot"));
}
