//! Short-lived signed URLs for question images (`docs/TRD.md` 7): the API
//! only hands them to a teacher editing a room or a student whose attempt is
//! running, and `GET /images/{key}` serves the file without a session as long
//! as the HMAC and expiry check out.

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::Sha256;
use time::OffsetDateTime;

type HmacSha256 = Hmac<Sha256>;

/// 15 minutes (`docs/TRD.md` 7).
pub const SIGNED_URL_TTL_SECS: i64 = 15 * 60;

#[derive(Clone)]
pub struct ImageUrlSigner {
    key: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignedImageUrl {
    pub exp: i64,
    pub sig: String,
}

impl ImageUrlSigner {
    /// `IMAGE_URL_SIGNING_KEY` as written in `.env` (base64 or raw text).
    /// `None` is only reached in development: `Config::validate` refuses to
    /// start staging/production without a key.
    pub fn from_config(key: Option<&str>) -> Self {
        match key {
            Some(k) => Self {
                key: base64::engine::general_purpose::STANDARD
                    .decode(k)
                    .unwrap_or_else(|_| k.as_bytes().to_vec()),
            },
            None => {
                tracing::warn!(
                    "IMAGE_URL_SIGNING_KEY kosong: memakai kunci acak per proses (URL gambar tidak berlaku setelah restart)"
                );
                let mut key = vec![0u8; 32];
                rand::rng().fill_bytes(&mut key);
                Self { key }
            }
        }
    }

    fn mac(&self, key: &str, exp: i64) -> Vec<u8> {
        let mut mac =
            HmacSha256::new_from_slice(&self.key).expect("HMAC menerima kunci sepanjang apa pun");
        mac.update(key.as_bytes());
        mac.update(b"|");
        mac.update(exp.to_string().as_bytes());
        mac.finalize().into_bytes().to_vec()
    }

    /// Signs `key` so it is valid until `now + ttl`.
    pub fn sign(&self, key: &str, now: OffsetDateTime) -> SignedImageUrl {
        let exp = now.unix_timestamp() + SIGNED_URL_TTL_SECS;
        SignedImageUrl {
            exp,
            sig: URL_SAFE_NO_PAD.encode(self.mac(key, exp)),
        }
    }

    /// `true` only for an untampered signature that has not expired.
    pub fn verify(&self, key: &str, exp: i64, sig: &str, now: OffsetDateTime) -> bool {
        if exp < now.unix_timestamp() {
            return false;
        }
        let Ok(given) = URL_SAFE_NO_PAD.decode(sig) else {
            return false;
        };
        let Ok(mut mac) = HmacSha256::new_from_slice(&self.key) else {
            return false;
        };
        mac.update(key.as_bytes());
        mac.update(b"|");
        mac.update(exp.to_string().as_bytes());
        mac.verify_slice(&given).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signature_round_trips_and_rejects_tampering_or_expiry() {
        let signer = ImageUrlSigner::from_config(Some("c2VjcmV0LWtleQ=="));
        let now = OffsetDateTime::from_unix_timestamp(1_700_000_000).unwrap();
        let signed = signer.sign("questions/abc/full.webp", now);
        assert_eq!(signed.exp, 1_700_000_000 + 900);
        assert!(signer.verify("questions/abc/full.webp", signed.exp, &signed.sig, now));
        assert!(
            !signer.verify("questions/abc/thumb.webp", signed.exp, &signed.sig, now),
            "kunci lain"
        );
        assert!(
            !signer.verify("questions/abc/full.webp", signed.exp + 1, &signed.sig, now),
            "exp diubah"
        );
        assert!(
            !signer.verify("questions/abc/full.webp", signed.exp, "AAAA", now),
            "tanda tangan palsu"
        );
        let later = now + time::Duration::seconds(901);
        assert!(
            !signer.verify("questions/abc/full.webp", signed.exp, &signed.sig, later),
            "kedaluwarsa"
        );
        let other = ImageUrlSigner::from_config(Some("lain"));
        assert!(!other.verify("questions/abc/full.webp", signed.exp, &signed.sig, now));
    }

    #[test]
    fn missing_key_still_produces_a_working_signer() {
        let signer = ImageUrlSigner::from_config(None);
        let now = OffsetDateTime::now_utc();
        let signed = signer.sign("k", now);
        assert!(signer.verify("k", signed.exp, &signed.sig, now));
    }
}
