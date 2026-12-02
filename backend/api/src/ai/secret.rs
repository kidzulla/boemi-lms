//! Protection of the provider API key (ADR-20, `docs/TRD.md` 7).
//!
//! * [`ApiKey`] wraps the plaintext so it cannot reach a log, an audit row,
//!   or a response by accident: redacted `Debug`/`Display`, no `Serialize`.
//! * [`SecretBox`] encrypts it at rest with XChaCha20-Poly1305 and computes
//!   the connection-test fingerprint (FR-80). Both keys are derived from
//!   `AI_SECRET_KEY`, so the stored fingerprint is useless for guessing the
//!   key offline.

use std::fmt;

use boemi_domain::ai::Provider;
use chacha20poly1305::{
    Key, KeyInit, XChaCha20Poly1305, XNonce,
    aead::{Aead, Payload},
};
use hmac::{Hmac, Mac};
use sha2::Sha256;
use thiserror::Error;

type HmacSha256 = Hmac<Sha256>;

const NONCE_LEN: usize = 24;
/// Bound into every ciphertext; bump together with `ai_config.key_version`.
///
/// These three labels are part of the stored ciphertext format, not branding:
/// they keep the product's former name ("quiziz") on purpose (ADR-25). Renaming
/// them would make every API key encrypted by an earlier version unreadable,
/// including after a backup + restore migration.
const AAD: &[u8] = b"quiziz:ai_config:api_key:v1";
const ENCRYPT_LABEL: &[u8] = b"quiziz:ai:encrypt:v1";
const FINGERPRINT_LABEL: &[u8] = b"quiziz:ai:fingerprint:v1";
/// Current `ai_config.key_version`.
pub const KEY_VERSION: i16 = 1;
const REDACTED: &str = "[API key disembunyikan]";

/// A provider API key in memory. Read it only through [`ApiKey::expose`],
/// right where the outbound request is built.
#[derive(Clone, PartialEq, Eq)]
pub struct ApiKey(String);

impl ApiKey {
    /// Trims surrounding whitespace; `None` for an empty value.
    pub fn new(raw: &str) -> Option<Self> {
        let trimmed = raw.trim();
        (!trimmed.is_empty()).then(|| Self(trimmed.to_owned()))
    }

    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

impl fmt::Display for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(REDACTED)
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SecretError {
    /// Wrong `AI_SECRET_KEY` (e.g. a restore onto another server), a
    /// truncated value, or tampering. Never says which.
    #[error("API key tersimpan tidak bisa dibaca dengan AI_SECRET_KEY server ini")]
    Unreadable,
    #[error("API key gagal dienkripsi")]
    Encrypt,
}

/// Keys derived from `AI_SECRET_KEY`.
#[derive(Clone)]
pub struct SecretBox {
    cipher: XChaCha20Poly1305,
    fingerprint_key: [u8; 32],
}

impl fmt::Debug for SecretBox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SecretBox(..)")
    }
}

impl SecretBox {
    /// `None` when `AI_SECRET_KEY` is empty or malformed; `Config::validate`
    /// already rejects the malformed case at start.
    pub fn from_config(raw: Option<&str>) -> Option<Self> {
        let master = boemi_infra::config::decode_ai_secret_key(raw?)?;
        Some(Self::new(&master))
    }

    pub fn new(master: &[u8; 32]) -> Self {
        let encrypt_key = derive(master, ENCRYPT_LABEL);
        Self {
            cipher: XChaCha20Poly1305::new(&Key::from(encrypt_key)),
            fingerprint_key: derive(master, FINGERPRINT_LABEL),
        }
    }

    /// Returns `nonce || ciphertext` with a fresh random 24-byte nonce.
    pub fn encrypt(&self, key: &ApiKey) -> Result<Vec<u8>, SecretError> {
        let nonce: [u8; NONCE_LEN] = rand::random();
        let ciphertext = self
            .cipher
            .encrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: key.expose().as_bytes(),
                    aad: AAD,
                },
            )
            .map_err(|_| SecretError::Encrypt)?;
        let mut blob = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        blob.extend_from_slice(&nonce);
        blob.extend_from_slice(&ciphertext);
        Ok(blob)
    }

    pub fn decrypt(&self, blob: &[u8]) -> Result<ApiKey, SecretError> {
        if blob.len() <= NONCE_LEN {
            return Err(SecretError::Unreadable);
        }
        let (nonce, ciphertext) = blob.split_at(NONCE_LEN);
        let nonce = <[u8; NONCE_LEN]>::try_from(nonce).map_err(|_| SecretError::Unreadable)?;
        let plain = self
            .cipher
            .decrypt(
                &XNonce::from(nonce),
                Payload {
                    msg: ciphertext,
                    aad: AAD,
                },
            )
            .map_err(|_| SecretError::Unreadable)?;
        String::from_utf8(plain)
            .ok()
            .and_then(|s| ApiKey::new(&s))
            .ok_or(SecretError::Unreadable)
    }

    /// HMAC over the connection parameters, each length-prefixed so two
    /// different tuples can never produce the same input.
    pub fn fingerprint(
        &self,
        provider: Provider,
        base_url: Option<&str>,
        model: &str,
        key: &ApiKey,
    ) -> [u8; 32] {
        let mut mac = new_mac(&self.fingerprint_key);
        for part in [
            provider.as_str(),
            base_url.unwrap_or(""),
            model,
            key.expose(),
        ] {
            mac.update(&(part.len() as u64).to_be_bytes());
            mac.update(part.as_bytes());
        }
        mac.finalize().into_bytes().into()
    }
}

fn new_mac(key: &[u8]) -> HmacSha256 {
    // HMAC accepts a key of any length, so this cannot fail; the fallback
    // keeps the code free of `expect` (CLAUDE.md).
    match <HmacSha256 as Mac>::new_from_slice(key) {
        Ok(mac) => mac,
        Err(_) => <HmacSha256 as Mac>::new(&Default::default()),
    }
}

fn derive(master: &[u8; 32], label: &[u8]) -> [u8; 32] {
    let mut mac = new_mac(master);
    mac.update(label);
    mac.finalize().into_bytes().into()
}

/// Constant-time comparison of two fingerprints.
pub fn fingerprints_match(a: &[u8], b: &[u8]) -> bool {
    use subtle::ConstantTimeEq;
    a.len() == b.len() && bool::from(a.ct_eq(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "sk-ant-api03-penanda-rahasia-1234a1b2";

    fn secret_box(seed: u8) -> SecretBox {
        SecretBox::new(&[seed; 32])
    }

    fn key() -> ApiKey {
        ApiKey::new(SECRET).unwrap()
    }

    #[test]
    fn api_key_never_prints_its_value() {
        let k = key();
        assert!(!format!("{k:?}").contains("penanda"));
        assert!(!format!("{k}").contains("penanda"));
        assert!(!format!("{:?}", Some(&k)).contains("penanda"));
    }

    #[test]
    fn api_key_trims_and_rejects_empty() {
        assert_eq!(ApiKey::new("  abc \n").unwrap().expose(), "abc");
        assert!(ApiKey::new("   ").is_none());
    }

    #[test]
    fn encrypt_then_decrypt_round_trips() {
        let sb = secret_box(1);
        let blob = sb.encrypt(&key()).unwrap();
        assert_eq!(sb.decrypt(&blob).unwrap().expose(), SECRET);
    }

    #[test]
    fn ciphertext_does_not_contain_the_key_and_uses_a_fresh_nonce() {
        let sb = secret_box(1);
        let a = sb.encrypt(&key()).unwrap();
        let b = sb.encrypt(&key()).unwrap();
        assert_ne!(a, b, "nonce must differ per encryption");
        assert!(!a.windows(7).any(|w| w == b"penanda"));
    }

    #[test]
    fn another_server_secret_cannot_read_the_key() {
        let blob = secret_box(1).encrypt(&key()).unwrap();
        assert_eq!(secret_box(2).decrypt(&blob), Err(SecretError::Unreadable));
    }

    #[test]
    fn tampered_or_truncated_ciphertext_is_rejected() {
        let sb = secret_box(1);
        let mut blob = sb.encrypt(&key()).unwrap();
        let last = blob.len() - 1;
        blob[last] ^= 0x01;
        assert_eq!(sb.decrypt(&blob), Err(SecretError::Unreadable));
        assert_eq!(sb.decrypt(&blob[..10]), Err(SecretError::Unreadable));
        assert_eq!(sb.decrypt(&[]), Err(SecretError::Unreadable));
    }

    #[test]
    fn fingerprint_changes_with_every_parameter() {
        let sb = secret_box(1);
        let base = sb.fingerprint(Provider::Custom, Some("https://a.example/v1"), "m1", &key());
        let same = sb.fingerprint(Provider::Custom, Some("https://a.example/v1"), "m1", &key());
        assert!(fingerprints_match(&base, &same));
        let other_key = ApiKey::new("sk-ant-api03-penanda-rahasia-1234a1b3").unwrap();
        for different in [
            sb.fingerprint(Provider::Openai, Some("https://a.example/v1"), "m1", &key()),
            sb.fingerprint(Provider::Custom, Some("https://a.example/v2"), "m1", &key()),
            sb.fingerprint(Provider::Custom, Some("https://a.example/v1"), "m2", &key()),
            sb.fingerprint(
                Provider::Custom,
                Some("https://a.example/v1"),
                "m1",
                &other_key,
            ),
            sb.fingerprint(Provider::Custom, None, "m1", &key()),
            secret_box(2).fingerprint(Provider::Custom, Some("https://a.example/v1"), "m1", &key()),
        ] {
            assert!(!fingerprints_match(&base, &different));
        }
    }

    #[test]
    fn fingerprint_fields_cannot_be_shifted_into_each_other() {
        let sb = secret_box(1);
        let a = sb.fingerprint(Provider::Custom, Some("https://a.example/v1"), "ab", &key());
        let b = sb.fingerprint(Provider::Custom, Some("https://a.example/v1a"), "b", &key());
        assert!(!fingerprints_match(&a, &b));
    }

    #[test]
    fn missing_or_malformed_secret_gives_no_box() {
        assert!(SecretBox::from_config(None).is_none());
        assert!(SecretBox::from_config(Some("bukan-base64")).is_none());
        assert!(
            SecretBox::from_config(Some("MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=")).is_some()
        );
    }
}
