//! Profil & tampilan sekolah (ADR-10, FR-49): text fields with the WCAG
//! contrast rule, plus logo and login background through the compression
//! pipeline (`docs/TRD.md` 6.9). Originals are never written to disk.

use boemi_domain::branding::{
    SchoolProfileInput, present, validate_primary_color, validate_school_profile,
};
use boemi_infra::{ImageProcessError, ImageStore, repos::school_profile};
use serde_json::json;
use uuid::Uuid;

use super::{not_found, now, record};
use crate::{
    error::ApiError,
    routes::admin::school_profile::{SchoolProfileResponse, UpdateSchoolProfileRequest},
    services::branding::{favicon_key, image_url},
    state::AppState,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrandingImageKind {
    Logo,
    LoginBackground,
}

pub fn to_response(p: school_profile::SchoolProfile) -> SchoolProfileResponse {
    SchoolProfileResponse {
        logo_url: p.logo_key.as_deref().map(image_url),
        favicon_url: p
            .logo_key
            .as_deref()
            .map(|k| image_url(&favicon_key(k, 32))),
        login_bg_url: p.login_bg_key.as_deref().map(image_url),
        name: p.name,
        npsn: p.npsn,
        address: p.address,
        phone: p.phone,
        email: p.email,
        headmaster_name: p.headmaster_name,
        primary_color: p.primary_color,
        login_welcome_text: p.login_welcome_text,
        updated_at: p.updated_at,
    }
}

pub async fn get(state: &AppState) -> Result<SchoolProfileResponse, ApiError> {
    school_profile::find(&state.pool)
        .await?
        .map(to_response)
        .ok_or_else(not_found)
}

pub async fn update(
    state: &AppState,
    actor: Uuid,
    body: UpdateSchoolProfileRequest,
) -> Result<SchoolProfileResponse, ApiError> {
    let input = SchoolProfileInput {
        name: body.name.trim(),
        npsn: present(body.npsn.as_deref()),
        address: present(body.address.as_deref()),
        phone: present(body.phone.as_deref()),
        email: present(body.email.as_deref()),
        headmaster_name: present(body.headmaster_name.as_deref()),
        login_welcome_text: present(body.login_welcome_text.as_deref()),
    };
    validate_school_profile(&input)?;
    let primary_color = validate_primary_color(&body.primary_color)?;

    let mut tx = state.pool.begin().await?;
    school_profile::update_profile(
        &mut *tx,
        &school_profile::ProfileUpdate {
            name: input.name,
            npsn: input.npsn,
            address: input.address,
            phone: input.phone,
            email: input.email,
            headmaster_name: input.headmaster_name,
            primary_color: &primary_color,
            login_welcome_text: input.login_welcome_text,
        },
        actor,
        now(),
    )
    .await?;
    record(
        &mut *tx,
        actor,
        "school_profile.updated",
        "school_profile",
        Uuid::nil(),
        json!({ "name": input.name, "primary_color": primary_color }),
    )
    .await?;
    tx.commit().await?;
    get(state).await
}

fn map_process_error(err: ImageProcessError) -> ApiError {
    if err.is_client_error() {
        ApiError::field("file", err.to_string())
    } else {
        tracing::error!(error = %err, "image pipeline failed");
        ApiError::new(boemi_domain::ErrorCode::InternalError)
    }
}

/// Compress, store under a content-hash key, point the profile at it, then
/// remove the previous files (best effort; keys are content hashes so a
/// re-upload of the same image is a no-op).
pub async fn set_image(
    state: &AppState,
    actor: Uuid,
    kind: BrandingImageKind,
    bytes: Vec<u8>,
) -> Result<SchoolProfileResponse, ApiError> {
    let profile = school_profile::find(&state.pool)
        .await?
        .ok_or_else(not_found)?;
    let (new_key, files, old_key, action) = match kind {
        BrandingImageKind::Logo => {
            let out = state
                .image_processor
                .process_logo(bytes)
                .await
                .map_err(map_process_error)?;
            let key = format!("branding/{}/logo.webp", out.sha256);
            let files = vec![
                (key.clone(), out.logo_webp),
                (favicon_key(&key, 32), out.favicon_32_png),
                (favicon_key(&key, 192), out.favicon_192_png),
            ];
            (
                key,
                files,
                profile.logo_key.clone(),
                "school_profile.logo_set",
            )
        }
        BrandingImageKind::LoginBackground => {
            let out = state
                .image_processor
                .process_login_background(bytes)
                .await
                .map_err(map_process_error)?;
            let key = format!("branding/{}/login-bg.webp", out.sha256);
            let files = vec![(key.clone(), out.webp)];
            (
                key,
                files,
                profile.login_bg_key.clone(),
                "school_profile.login_bg_set",
            )
        }
    };
    for (key, data) in &files {
        state.images.put(key, data).await?;
    }

    let mut tx = state.pool.begin().await?;
    match kind {
        BrandingImageKind::Logo => {
            school_profile::set_logo_key(&mut *tx, Some(&new_key), actor, now()).await?;
        }
        BrandingImageKind::LoginBackground => {
            school_profile::set_login_bg_key(&mut *tx, Some(&new_key), actor, now()).await?;
        }
    }
    record(
        &mut *tx,
        actor,
        action,
        "school_profile",
        Uuid::nil(),
        json!({ "key": new_key }),
    )
    .await?;
    tx.commit().await?;

    if let Some(old) = old_key.filter(|k| *k != new_key) {
        remove_files(state, kind, &old).await;
    }
    get(state).await
}

pub async fn clear_image(
    state: &AppState,
    actor: Uuid,
    kind: BrandingImageKind,
) -> Result<SchoolProfileResponse, ApiError> {
    let profile = school_profile::find(&state.pool)
        .await?
        .ok_or_else(not_found)?;
    let old_key = match kind {
        BrandingImageKind::Logo => profile.logo_key.clone(),
        BrandingImageKind::LoginBackground => profile.login_bg_key.clone(),
    };
    if old_key.is_none() {
        return Ok(to_response(profile));
    }
    let mut tx = state.pool.begin().await?;
    let action = match kind {
        BrandingImageKind::Logo => {
            school_profile::set_logo_key(&mut *tx, None, actor, now()).await?;
            "school_profile.logo_cleared"
        }
        BrandingImageKind::LoginBackground => {
            school_profile::set_login_bg_key(&mut *tx, None, actor, now()).await?;
            "school_profile.login_bg_cleared"
        }
    };
    record(
        &mut *tx,
        actor,
        action,
        "school_profile",
        Uuid::nil(),
        json!({ "key": old_key }),
    )
    .await?;
    tx.commit().await?;
    if let Some(old) = old_key {
        remove_files(state, kind, &old).await;
    }
    get(state).await
}

async fn remove_files(state: &AppState, kind: BrandingImageKind, key: &str) {
    let keys = match kind {
        BrandingImageKind::Logo => {
            vec![key.to_owned(), favicon_key(key, 32), favicon_key(key, 192)]
        }
        BrandingImageKind::LoginBackground => vec![key.to_owned()],
    };
    for k in keys {
        if let Err(err) = state.images.delete(&k).await {
            tracing::warn!(key = %k, error = %err, "gagal menghapus gambar branding lama");
        }
    }
}
