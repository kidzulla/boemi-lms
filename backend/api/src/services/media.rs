//! Question images (FR-14, `docs/TRD.md` 6.9 and 7): compress, store under a
//! content-hash key, record the upload, and sign short-lived URLs.

use boemi_domain::ErrorCode;
use boemi_infra::{ImageStore, SIGNED_URL_TTL_SECS, repos::images};
use serde_json::json;
use time::OffsetDateTime;
use uuid::Uuid;

use super::admin::record;
use crate::{error::ApiError, routes::media::ImageUploadResponse, state::AppState};

/// Only keys below this prefix are served by `GET /images/{key}`.
pub const QUESTION_PREFIX: &str = "questions/";
pub const KIND_QUESTION: &str = "question";

pub fn full_key(sha256: &str) -> String {
    format!("{QUESTION_PREFIX}{sha256}/full.webp")
}

/// `questions/<sha>/full.webp` → `questions/<sha>/thumb.webp`.
pub fn thumb_key(full_key: &str) -> String {
    match full_key.rsplit_once('/') {
        Some((dir, _)) => format!("{dir}/thumb.webp"),
        None => "thumb.webp".to_owned(),
    }
}

/// Signed URL valid for 15 minutes from `now`.
pub fn signed_url(state: &AppState, key: &str, now: OffsetDateTime) -> String {
    let signed = state.image_signer.sign(key, now);
    format!(
        "{}/images/{key}?exp={}&sig={}",
        crate::API_PREFIX,
        signed.exp,
        signed.sig
    )
}

pub fn signed_pair(
    state: &AppState,
    key: Option<&str>,
    now: OffsetDateTime,
) -> (Option<String>, Option<String>) {
    match key {
        Some(k) => (
            Some(signed_url(state, k, now)),
            Some(signed_url(state, &thumb_key(k), now)),
        ),
        None => (None, None),
    }
}

pub async fn upload_question_image(
    state: &AppState,
    actor: Uuid,
    bytes: Vec<u8>,
) -> Result<ImageUploadResponse, ApiError> {
    let out = state
        .image_processor
        .process_question(bytes)
        .await
        .map_err(|e| {
            if e.is_client_error() {
                ApiError::field("file", e.to_string())
            } else {
                tracing::error!(error = %e, "image pipeline failed");
                ApiError::new(ErrorCode::InternalError)
            }
        })?;
    let key = full_key(&out.sha256);
    let thumb = thumb_key(&key);
    state.images.put(&key, &out.full_webp).await?;
    state.images.put(&thumb, &out.thumb_webp).await?;

    let bytes = i32::try_from(out.full_webp.len()).unwrap_or(i32::MAX);
    let mut tx = state.pool.begin().await?;
    images::insert(
        &mut *tx,
        &images::NewImage {
            key: &key,
            kind: KIND_QUESTION,
            thumb_key: &thumb,
            width: i32::try_from(out.width).unwrap_or(i32::MAX),
            height: i32::try_from(out.height).unwrap_or(i32::MAX),
            bytes,
            uploaded_by: actor,
        },
    )
    .await?;
    record(
        &mut *tx,
        actor,
        "image.uploaded",
        "image",
        Uuid::nil(),
        json!({ "key": key, "bytes": bytes, "width": out.width, "height": out.height }),
    )
    .await?;
    tx.commit().await?;

    let now = OffsetDateTime::now_utc();
    Ok(ImageUploadResponse {
        url: signed_url(state, &key, now),
        thumb_url: signed_url(state, &thumb, now),
        image_key: key,
        width: out.width,
        height: out.height,
        bytes: u32::try_from(bytes).unwrap_or(0),
        expires_at: now + time::Duration::seconds(SIGNED_URL_TTL_SECS),
    })
}

/// Every failure (bad prefix, bad signature, expired, missing file) is the
/// same 404 so the endpoint reveals nothing about stored keys.
pub async fn signed_image(
    state: &AppState,
    key: &str,
    exp: i64,
    sig: &str,
) -> Result<Vec<u8>, ApiError> {
    let now = OffsetDateTime::now_utc();
    if !key.starts_with(QUESTION_PREFIX)
        || key.contains("..")
        || !key.ends_with(".webp")
        || !state.image_signer.verify(key, exp, sig, now)
    {
        return Err(ApiError::new(ErrorCode::NotFound));
    }
    Ok(state.images.get(key).await?)
}

/// `VALIDATION_ERROR` on `field` unless every key was produced by the upload
/// endpoint (prevents arbitrary paths in `image_key`).
pub async fn ensure_question_images_exist(
    state: &AppState,
    keys: &[(String, String)],
) -> Result<(), ApiError> {
    if keys.is_empty() {
        return Ok(());
    }
    let wanted: Vec<String> = keys.iter().map(|(_, k)| k.clone()).collect();
    let existing = images::existing_keys(&state.pool, KIND_QUESTION, &wanted).await?;
    let fields: Vec<_> = keys
        .iter()
        .filter(|(_, k)| !existing.contains(k))
        .map(|(field, _)| {
            boemi_domain::FieldError::new(field.clone(), "Gambar tidak ditemukan. Unggah ulang.")
        })
        .collect();
    if fields.is_empty() {
        Ok(())
    } else {
        Err(boemi_domain::DomainError::validation(fields).into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_follow_the_layout() {
        let k = full_key("abc");
        assert_eq!(k, "questions/abc/full.webp");
        assert_eq!(thumb_key(&k), "questions/abc/thumb.webp");
    }
}
