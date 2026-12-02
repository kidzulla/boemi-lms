//! Room ID (FR-08): 6 characters from a 31-symbol alphabet without the
//! look-alikes O/0/I/1/L, drawn from a CSPRNG the caller injects (rejection
//! sampling, so every symbol is equally likely). Uniqueness per installation
//! is guaranteed by `rooms.code UNIQUE` plus a retry in the service.

use std::fmt;

/// 31 symbols: A–Z without I, L, O; digits 2–9.
pub const ALPHABET: &[u8; 31] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";
pub const CODE_LEN: usize = 6;
/// Largest byte accepted by rejection sampling: `31 * 8 = 248`, so each
/// symbol gets exactly eight byte values.
const ACCEPT_BELOW: u8 = 248;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RoomCode(String);

impl RoomCode {
    /// Draws symbols from `next_byte` (a CSPRNG byte source) until six are
    /// accepted.
    pub fn generate(mut next_byte: impl FnMut() -> u8) -> Self {
        let mut out = String::with_capacity(CODE_LEN);
        while out.len() < CODE_LEN {
            let b = next_byte();
            if b < ACCEPT_BELOW {
                out.push(ALPHABET[usize::from(b) % ALPHABET.len()] as char);
            }
        }
        Self(out)
    }

    /// Accepts user input case-insensitively; `None` when the shape is wrong.
    pub fn parse(input: &str) -> Option<Self> {
        let normalized: String = input.trim().to_ascii_uppercase();
        if normalized.len() != CODE_LEN || !normalized.bytes().all(|b| ALPHABET.contains(&b)) {
            return None;
        }
        Some(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RoomCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<RoomCode> for String {
    fn from(code: RoomCode) -> Self {
        code.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alphabet_has_31_symbols_without_look_alikes() {
        assert_eq!(ALPHABET.len(), 31);
        for banned in b"O0I1L" {
            assert!(
                !ALPHABET.contains(banned),
                "{} tidak boleh ada",
                *banned as char
            );
        }
        let mut sorted = ALPHABET.to_vec();
        sorted.dedup();
        assert_eq!(sorted.len(), 31, "tidak ada simbol ganda");
    }

    #[test]
    fn generate_uses_six_symbols_from_alphabet() {
        let mut counter = 0u8;
        let code = RoomCode::generate(|| {
            counter = counter.wrapping_add(37);
            counter
        });
        assert_eq!(code.as_str().len(), CODE_LEN);
        assert!(code.as_str().bytes().all(|b| ALPHABET.contains(&b)));
    }

    #[test]
    fn generate_rejects_bytes_that_would_bias_the_alphabet() {
        // 255, 254, ... 248 are rejected; the first accepted byte is 247 → index 247 % 31 = 30.
        let mut bytes = vec![
            255u8, 254, 253, 252, 251, 250, 249, 248, 247, 0, 31, 62, 93, 124,
        ];
        bytes.reverse();
        let code = RoomCode::generate(|| bytes.pop().unwrap());
        assert_eq!(code.as_str(), "9AAAAA");
    }

    #[test]
    fn parse_normalizes_case_and_rejects_bad_shapes() {
        assert_eq!(RoomCode::parse(" ab7xy2 ").unwrap().as_str(), "AB7XY2");
        assert!(RoomCode::parse("AB7XY").is_none(), "terlalu pendek");
        assert!(
            RoomCode::parse("AB7XY0").is_none(),
            "0 tidak ada di alfabet"
        );
        assert!(
            RoomCode::parse("AB7XYO").is_none(),
            "O tidak ada di alfabet"
        );
        assert!(RoomCode::parse("AB7XY2Z").is_none(), "terlalu panjang");
    }
}
