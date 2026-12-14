//! Asisten AI (S16, ADR-20): pure rules for the provider configuration, the
//! feature status, cost estimates, quotas, and the outbound address check
//! (`docs/TRD.md` 4, 6.14, 7). No I/O here; the HTTP client and encryption
//! live in the `api` crate.

pub mod curriculum;
pub mod figure;
pub mod generation;

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use serde::{Deserialize, Serialize};
use time::{Date, Duration, OffsetDateTime, UtcOffset};
use utoipa::ToSchema;

use crate::FieldError;

/// Requests per teacher per day when the super admin has not chosen (FR-81).
pub const DAILY_LIMIT_DEFAULT: i16 = 5;
pub const DAILY_LIMIT_MIN: i16 = 1;
pub const DAILY_LIMIT_MAX: i16 = 50;
pub const DAILY_LIMIT_MESSAGE: &str = "Isi antara 1 dan 50";
/// Longest model name accepted (matches the `ai_config.model` CHECK).
pub const MODEL_MAX_CHARS: usize = 200;
/// K9: the usage page warns from this share of `monthly_token_limit`.
pub const MONTHLY_WARNING_PERCENT: i64 = 80;

/// The provider the school connects (FR-76). Stored as `text` + `CHECK`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Anthropic,
    Openai,
    Gemini,
    Custom,
}

impl Provider {
    pub const ALL: [Self; 4] = [Self::Anthropic, Self::Openai, Self::Gemini, Self::Custom];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Anthropic => "anthropic",
            Self::Openai => "openai",
            Self::Gemini => "gemini",
            Self::Custom => "custom",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.as_str() == raw)
    }

    /// K6: built-in providers are priced in USD, Custom in Rupiah (FR-77).
    pub const fn currency(self) -> Currency {
        match self {
            Self::Anthropic | Self::Openai | Self::Gemini => Currency::Usd,
            Self::Custom => Currency::Idr,
        }
    }
}

/// Currency of a price or a cost estimate; never summed across (K6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
pub enum Currency {
    #[serde(rename = "USD")]
    Usd,
    #[serde(rename = "IDR")]
    Idr,
}

impl Currency {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Idr => "IDR",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "USD" => Some(Self::Usd),
            "IDR" => Some(Self::Idr),
            _ => None,
        }
    }
}

/// FR-86. Never stored: always derived by [`feature_status`], so the status
/// card, the teacher's `ai-status`, and the generate gate (S18) agree.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum FeatureStatus {
    NotConfigured,
    Active,
    Inactive,
    Problem,
}

/// The parts of the stored configuration the status depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConfigState {
    pub enabled: bool,
    /// `false` when the stored key cannot be decrypted with this server's
    /// `AI_SECRET_KEY` (missing, or a restore onto another server).
    pub key_readable: bool,
    pub verified_at: OffsetDateTime,
    pub last_error_at: Option<OffsetDateTime>,
}

/// `docs/TRD.md` 6.14: no row = not configured; unreadable key or an error
/// newer than the last successful test = problem; otherwise `enabled` decides.
pub fn feature_status(config: Option<&ConfigState>) -> FeatureStatus {
    let Some(config) = config else {
        return FeatureStatus::NotConfigured;
    };
    let failing = config
        .last_error_at
        .is_some_and(|at| at > config.verified_at);
    if !config.key_readable || failing {
        FeatureStatus::Problem
    } else if config.enabled {
        FeatureStatus::Active
    } else {
        FeatureStatus::Inactive
    }
}

/// Why a connection test failed (`AI_CONNECTION_FAILED.reason`, TRD 12.1).
/// The provider's own error body is never forwarded, only this code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionFailure {
    InvalidKey,
    QuotaExceeded,
    Unreachable,
    NotOpenaiCompatible,
    Timeout,
    ModelNotFound,
    /// The model answered, but refused every request shape the server can
    /// send (structured output, tool, plain prompt): it cannot write
    /// questions through this application.
    ModelUnsupported,
}

impl ConnectionFailure {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::InvalidKey => "invalid_key",
            Self::QuotaExceeded => "quota_exceeded",
            Self::Unreachable => "unreachable",
            Self::NotOpenaiCompatible => "not_openai_compatible",
            Self::Timeout => "timeout",
            Self::ModelNotFound => "model_not_found",
            Self::ModelUnsupported => "model_unsupported",
        }
    }

    /// Microcopy per reason (`docs/DESIGN_SYSTEM.md` 7).
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidKey => "API key tidak diterima penyedia. Periksa lagi key-nya.",
            Self::QuotaExceeded => {
                "Saldo atau kuota di akun penyedia AI habis. Isi ulang di situs penyedia."
            }
            Self::Unreachable => {
                "Endpoint tidak bisa dihubungi. Periksa alamatnya dan koneksi internet server."
            }
            Self::NotOpenaiCompatible => {
                "Endpoint ini tidak memakai format yang kompatibel dengan OpenAI."
            }
            Self::Timeout => "Penyedia AI tidak menjawab dalam 15 detik. Coba lagi sebentar lagi.",
            Self::ModelNotFound => "Model tidak ditemukan di penyedia ini. Periksa nama modelnya.",
            Self::ModelUnsupported => {
                "Model ini tidak bisa dipakai untuk membuat soal. Pilih model lain."
            }
        }
    }
}

/// FR-81: whole number 1–50.
pub fn validate_daily_limit(value: i64) -> Result<i16, FieldError> {
    i16::try_from(value)
        .ok()
        .filter(|v| (DAILY_LIMIT_MIN..=DAILY_LIMIT_MAX).contains(v))
        .ok_or_else(|| FieldError::new("daily_limit", DAILY_LIMIT_MESSAGE))
}

/// Requests a teacher may still make today; never negative, so lowering the
/// limit mid-day simply leaves nothing (PRD AI 4.3).
pub fn remaining_today(daily_limit: i16, used_today: i64) -> i64 {
    (i64::from(daily_limit) - used_today).max(0)
}

/// Estimated cost from prices per one million tokens (FR-85).
pub fn estimate_cost(
    input_tokens: i64,
    output_tokens: i64,
    price_input_per_mtok: f64,
    price_output_per_mtok: f64,
) -> f64 {
    const PER_MILLION: f64 = 1_000_000.0;
    // Token counts stay far below 2^53, so the conversion is exact.
    (input_tokens.max(0) as f64 * price_input_per_mtok
        + output_tokens.max(0) as f64 * price_output_per_mtok)
        / PER_MILLION
}

/// K9: where this month's token usage stands against the school's limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum MonthlyLevel {
    Ok,
    /// 80% or more: the usage page warns.
    Warning,
    /// 100% or more: new requests get `AI_MONTHLY_LIMIT_REACHED`.
    Reached,
}

pub fn monthly_level(tokens_used: i64, limit: Option<i64>) -> MonthlyLevel {
    match monthly_percent(tokens_used, limit) {
        Some(percent) if percent >= 100 => MonthlyLevel::Reached,
        Some(percent) if percent >= MONTHLY_WARNING_PERCENT => MonthlyLevel::Warning,
        _ => MonthlyLevel::Ok,
    }
}

/// Whole percent of the limit used (may exceed 100); `None` without a limit.
pub fn monthly_percent(tokens_used: i64, limit: Option<i64>) -> Option<i64> {
    let limit = limit.filter(|l| *l > 0)?;
    // i128 so a huge counter cannot overflow the multiplication.
    let percent = i128::from(tokens_used.max(0)) * 100 / i128::from(limit);
    Some(i64::try_from(percent).unwrap_or(i64::MAX))
}

/// Period filter of the usage page (FR-84).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, ToSchema)]
pub enum UsagePeriod {
    #[serde(rename = "today")]
    Today,
    #[serde(rename = "7d")]
    Days7,
    #[default]
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "month")]
    Month,
}

impl UsagePeriod {
    /// Inclusive range of local days ending today.
    pub fn range(self, today: Date) -> (Date, Date) {
        let back = |days: i64| today.checked_sub(Duration::days(days)).unwrap_or(today);
        let from = match self {
            Self::Today => today,
            Self::Days7 => back(6),
            Self::Days30 => back(29),
            Self::Month => month_start(today),
        };
        (from, today)
    }
}

/// The school's calendar day (K4: `REPORT_UTC_OFFSET`).
pub fn local_date(now: OffsetDateTime, offset: UtcOffset) -> Date {
    now.to_offset(offset).date()
}

/// First day of the calendar month `today` falls in.
pub fn month_start(today: Date) -> Date {
    today.replace_day(1).unwrap_or(today)
}

/// Masked form shown instead of the key, e.g. `sk-…a1b2` (FR-78). Short keys
/// reveal nothing.
pub fn api_key_hint(key: &str) -> String {
    const PREFIX: usize = 3;
    const SUFFIX: usize = 4;
    /// Below this the 7 visible characters would be too large a share of
    /// the key; real provider keys are 39 characters or longer.
    const MIN_CHARS: usize = 24;
    let chars: Vec<char> = key.trim().chars().collect();
    if chars.len() < MIN_CHARS {
        return "…".to_owned();
    }
    let prefix: String = chars[..PREFIX].iter().collect();
    let suffix: String = chars[chars.len() - SUFFIX..].iter().collect();
    format!("{prefix}…{suffix}")
}

/// K7: addresses a provider endpoint must never resolve to: loopback,
/// private, link-local (incl. cloud metadata `169.254.169.254`), CGNAT,
/// unspecified, multicast, and their IPv6 forms.
pub fn is_forbidden_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_forbidden_v4(v4),
        IpAddr::V6(v6) => is_forbidden_v6(v6),
    }
}

fn is_forbidden_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    ip.is_loopback()
        || ip.is_private()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_multicast()
        // "This network" 0.0.0.0/8.
        || a == 0
        // Carrier-grade NAT 100.64.0.0/10.
        || (a == 100 && (64..128).contains(&b))
        // IETF protocol assignments 192.0.0.0/24.
        || (a == 192 && b == 0 && c == 0)
        // Documentation: 192.0.2.0/24, 198.51.100.0/24, 203.0.113.0/24.
        || (a == 192 && b == 0 && c == 2)
        || (a == 198 && b == 51 && c == 100)
        || (a == 203 && b == 0 && c == 113)
        // 6to4 relay anycast 192.88.99.0/24.
        || (a == 192 && b == 88 && c == 99)
        // Benchmarking 198.18.0.0/15.
        || (a == 198 && (b == 18 || b == 19))
        // Azure WireServer: a public-range address that is host-local on Azure.
        || ip == Ipv4Addr::new(168, 63, 129, 16)
        // Reserved 240.0.0.0/4.
        || a >= 240
}

/// The IPv4 address carried in two 16-bit segments.
fn embedded_v4(high: u16, low: u16) -> Ipv4Addr {
    let [a, b] = high.to_be_bytes();
    let [c, d] = low.to_be_bytes();
    Ipv4Addr::new(a, b, c, d)
}

fn is_forbidden_v6(ip: Ipv6Addr) -> bool {
    if let Some(v4) = ip.to_ipv4_mapped() {
        return is_forbidden_v4(v4);
    }
    if ip.is_loopback() || ip.is_unspecified() || ip.is_multicast() {
        return true;
    }
    let seg = ip.segments();
    // Forms that embed an IPv4 address are judged by that address:
    // IPv4-compatible ::a.b.c.d (deprecated), NAT64 64:ff9b::/96, and 6to4
    // 2002::/16.
    if seg[..6] == [0, 0, 0, 0, 0, 0] || seg[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        return is_forbidden_v4(embedded_v4(seg[6], seg[7]));
    }
    if seg[0] == 0x2002 {
        return is_forbidden_v4(embedded_v4(seg[1], seg[2]));
    }
    // Unique local fc00::/7.
    (seg[0] & 0xfe00) == 0xfc00
        // Link-local fe80::/10 and deprecated site-local fec0::/10.
        || (seg[0] & 0xffc0) == 0xfe80
        || (seg[0] & 0xffc0) == 0xfec0
        // Teredo 2001::/32 tunnels to an arbitrary IPv4 host.
        || (seg[0] == 0x2001 && seg[1] == 0)
        // Documentation 2001:db8::/32.
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
        // Local-use NAT64 64:ff9b:1::/48.
        || (seg[0] == 0x64 && seg[1] == 0xff9b && seg[2] == 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::macros::{date, datetime, offset};

    fn state(enabled: bool) -> ConfigState {
        ConfigState {
            enabled,
            key_readable: true,
            verified_at: datetime!(2026-11-28 02:00 UTC),
            last_error_at: None,
        }
    }

    #[test]
    fn no_row_is_not_configured() {
        assert_eq!(feature_status(None), FeatureStatus::NotConfigured);
    }

    #[test]
    fn enabled_decides_between_active_and_inactive() {
        assert_eq!(feature_status(Some(&state(true))), FeatureStatus::Active);
        assert_eq!(feature_status(Some(&state(false))), FeatureStatus::Inactive);
    }

    #[test]
    fn error_after_last_successful_test_is_a_problem() {
        let mut s = state(true);
        s.last_error_at = Some(datetime!(2026-11-28 03:00 UTC));
        assert_eq!(feature_status(Some(&s)), FeatureStatus::Problem);
    }

    #[test]
    fn error_before_last_successful_test_is_resolved() {
        let mut s = state(true);
        s.last_error_at = Some(datetime!(2026-11-28 01:00 UTC));
        assert_eq!(feature_status(Some(&s)), FeatureStatus::Active);
        s.enabled = false;
        assert_eq!(feature_status(Some(&s)), FeatureStatus::Inactive);
    }

    #[test]
    fn unreadable_key_is_a_problem_even_when_disabled() {
        let mut s = state(false);
        s.key_readable = false;
        assert_eq!(feature_status(Some(&s)), FeatureStatus::Problem);
    }

    #[test]
    fn daily_limit_accepts_1_to_50_only() {
        assert_eq!(validate_daily_limit(1), Ok(1));
        assert_eq!(validate_daily_limit(50), Ok(50));
        for bad in [0, 51, -3, 1_000_000] {
            let err = validate_daily_limit(bad).unwrap_err();
            assert_eq!(err.field, "daily_limit");
            assert_eq!(err.message, DAILY_LIMIT_MESSAGE);
        }
    }

    #[test]
    fn remaining_today_never_goes_negative() {
        assert_eq!(remaining_today(5, 0), 5);
        assert_eq!(remaining_today(5, 4), 1);
        assert_eq!(remaining_today(5, 5), 0);
        // Limit lowered to 3 after the teacher already used 4 (PRD AI 4.3).
        assert_eq!(remaining_today(3, 4), 0);
    }

    #[test]
    fn cost_is_tokens_times_price_per_million() {
        let cost = estimate_cost(1_000_000, 500_000, 3.0, 15.0);
        assert!((cost - 10.5).abs() < 1e-9, "{cost}");
        assert_eq!(estimate_cost(0, 0, 3.0, 15.0), 0.0);
        let small = estimate_cost(1_200, 800, 3.0, 15.0);
        assert!((small - 0.0156).abs() < 1e-9, "{small}");
    }

    #[test]
    fn monthly_level_warns_at_80_and_stops_at_100_percent() {
        assert_eq!(monthly_level(0, None), MonthlyLevel::Ok);
        assert_eq!(monthly_level(9_999_999, None), MonthlyLevel::Ok);
        assert_eq!(monthly_level(799, Some(1_000)), MonthlyLevel::Ok);
        assert_eq!(monthly_level(800, Some(1_000)), MonthlyLevel::Warning);
        assert_eq!(monthly_level(999, Some(1_000)), MonthlyLevel::Warning);
        assert_eq!(monthly_level(1_000, Some(1_000)), MonthlyLevel::Reached);
        assert_eq!(monthly_level(1_500, Some(1_000)), MonthlyLevel::Reached);
    }

    #[test]
    fn monthly_percent_rounds_down_and_needs_a_limit() {
        assert_eq!(monthly_percent(500, None), None);
        assert_eq!(monthly_percent(0, Some(1_000)), Some(0));
        assert_eq!(monthly_percent(805, Some(1_000)), Some(80));
        assert_eq!(monthly_percent(1_250, Some(1_000)), Some(125));
    }

    #[test]
    fn usage_periods_are_inclusive_ranges_ending_today() {
        let today = date!(2026 - 11 - 28);
        assert_eq!(UsagePeriod::Today.range(today), (today, today));
        assert_eq!(
            UsagePeriod::Days7.range(today),
            (date!(2026 - 11 - 22), today)
        );
        assert_eq!(
            UsagePeriod::Days30.range(today),
            (date!(2026 - 10 - 30), today)
        );
        assert_eq!(
            UsagePeriod::Month.range(today),
            (date!(2026 - 11 - 01), today)
        );
    }

    #[test]
    fn usage_period_wire_names() {
        for (period, wire) in [
            (UsagePeriod::Today, "\"today\""),
            (UsagePeriod::Days7, "\"7d\""),
            (UsagePeriod::Days30, "\"30d\""),
            (UsagePeriod::Month, "\"month\""),
        ] {
            assert_eq!(serde_json::to_string(&period).unwrap(), wire);
        }
    }

    #[test]
    fn local_date_follows_the_school_offset() {
        // 18:30 UTC on the 27th is already the 28th in WIB, WITA, and WIT.
        let now = datetime!(2026-11-27 18:30 UTC);
        assert_eq!(local_date(now, offset!(+7)), date!(2026 - 11 - 28));
        assert_eq!(local_date(now, offset!(+9)), date!(2026 - 11 - 28));
        assert_eq!(local_date(now, offset!(+0)), date!(2026 - 11 - 27));
        // 16:30 UTC is 23:30 WIB (still the 27th) but 00:30 WITA.
        let late = datetime!(2026-11-27 16:30 UTC);
        assert_eq!(local_date(late, offset!(+7)), date!(2026 - 11 - 27));
        assert_eq!(local_date(late, offset!(+8)), date!(2026 - 11 - 28));
    }

    #[test]
    fn month_start_is_the_first_day() {
        assert_eq!(month_start(date!(2026 - 11 - 28)), date!(2026 - 11 - 01));
        assert_eq!(month_start(date!(2026 - 03 - 01)), date!(2026 - 03 - 01));
    }

    #[test]
    fn key_hint_shows_prefix_and_last_four_only() {
        assert_eq!(api_key_hint("sk-ant-api03-abcdefgh1234a1b2"), "sk-…a1b2");
        assert_eq!(
            api_key_hint("AIzaSyD-1234567890-abcdefghij-wxyz"),
            "AIz…wxyz"
        );
        assert_eq!(api_key_hint("AIzaSyD-1234567890wxyz"), "…", "22 karakter");
        // Too short to mask safely: reveal nothing.
        assert_eq!(api_key_hint("short-key"), "…");
        assert_eq!(api_key_hint(""), "…");
    }

    #[test]
    fn key_hint_never_splits_a_multibyte_character() {
        let hint = api_key_hint("ключ-очень-длинный-секрет");
        assert_eq!(hint, "клю…крет");
    }

    #[test]
    fn provider_round_trips_and_has_a_currency() {
        for p in Provider::ALL {
            assert_eq!(Provider::parse(p.as_str()), Some(p));
        }
        assert_eq!(Provider::parse("azure"), None);
        assert_eq!(Provider::Anthropic.currency(), Currency::Usd);
        assert_eq!(Provider::Custom.currency(), Currency::Idr);
        assert_eq!(serde_json::to_string(&Currency::Idr).unwrap(), "\"IDR\"");
    }

    #[test]
    fn forbidden_ipv4_ranges() {
        for ip in [
            "127.0.0.1",
            "127.255.255.254",
            "10.0.0.1",
            "172.16.0.1",
            "172.31.255.255",
            "192.168.1.10",
            "169.254.169.254",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "224.0.0.1",
            "192.0.0.8",
        ] {
            assert!(
                is_forbidden_ip(ip.parse().unwrap()),
                "{ip} must be rejected"
            );
        }
    }

    #[test]
    fn public_ipv4_is_allowed() {
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "172.32.0.1",
            "100.128.0.1",
            "104.18.0.1",
        ] {
            assert!(
                !is_forbidden_ip(ip.parse().unwrap()),
                "{ip} must be allowed"
            );
        }
    }

    #[test]
    fn special_purpose_ranges_found_in_review_are_forbidden() {
        for ip in [
            // Azure WireServer, reachable from any Azure VM.
            "168.63.129.16",
            // Benchmarking, documentation, and 6to4 relay ranges.
            "198.18.0.1",
            "198.19.255.254",
            "192.0.2.1",
            "198.51.100.7",
            "203.0.113.9",
            "192.88.99.1",
            // IPv4-compatible, 6to4, and Teredo forms that embed an IPv4 address.
            "::7f00:1",
            "::a00:1",
            "2002:7f00:1::1",
            "2002:a9fe:a9fe::",
            "2001:0:4136:e378:8000:63bf:3fff:fdd2",
            // Local-use NAT64, site-local, documentation.
            "64:ff9b:1::a00:1",
            "fec0::1",
            "2001:db8::1",
        ] {
            assert!(
                is_forbidden_ip(ip.parse().unwrap()),
                "{ip} must be rejected"
            );
        }
        for ip in ["198.17.255.255", "198.20.0.1", "2001:4860:4860::8888"] {
            assert!(
                !is_forbidden_ip(ip.parse().unwrap()),
                "{ip} must be allowed"
            );
        }
    }

    #[test]
    fn forbidden_ipv6_ranges_including_embedded_ipv4() {
        for ip in [
            "::1",
            "::",
            "fc00::1",
            "fd12:3456::1",
            "fe80::1",
            "ff02::1",
            "::ffff:127.0.0.1",
            "::ffff:10.0.0.1",
            "::ffff:169.254.169.254",
            "64:ff9b::a00:1",
        ] {
            assert!(
                is_forbidden_ip(ip.parse().unwrap()),
                "{ip} must be rejected"
            );
        }
        for ip in ["2606:4700:4700::1111", "::ffff:8.8.8.8", "64:ff9b::808:808"] {
            assert!(
                !is_forbidden_ip(ip.parse().unwrap()),
                "{ip} must be allowed"
            );
        }
    }

    #[test]
    fn connection_failure_wire_names_match_trd() {
        assert_eq!(
            serde_json::to_string(&ConnectionFailure::NotOpenaiCompatible).unwrap(),
            "\"not_openai_compatible\""
        );
        assert_eq!(ConnectionFailure::QuotaExceeded.as_str(), "quota_exceeded");
    }
}
