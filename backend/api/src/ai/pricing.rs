//! Price table shipped with the release (K6, FR-85): USD per one million
//! tokens. It is the only price source: a model that is not listed has no
//! cost estimate and the usage page shows its tokens only.
//!
//! Entries under `custom` are models usually reached through an
//! OpenAI-compatible endpoint (GLM, DeepSeek, Qwen, MiniMax). A Custom
//! configuration is priced by its model id alone, at the vendor's own list
//! price; a reseller serving the same model id may bill differently.

use std::sync::LazyLock;

use boemi_domain::ai::{Currency, Provider};
use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

const TABLE_JSON: &str = include_str!("pricing.json");

#[derive(Debug, Deserialize)]
struct Table {
    models: Vec<Entry>,
}

#[derive(Debug, Deserialize)]
struct Entry {
    provider: Provider,
    /// Matches the model id itself and dated or suffixed variants of it.
    prefix: String,
    input_usd_per_mtok: f64,
    output_usd_per_mtok: f64,
}

static TABLE: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    serde_json::from_str::<Table>(TABLE_JSON)
        .map(|table| table.models)
        .unwrap_or_else(|err| {
            tracing::error!(error = %err, "tabel harga AI tidak bisa dibaca");
            Vec::new()
        })
});

/// Where the effective price comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema)]
#[serde(rename_all = "snake_case")]
pub enum PriceSource {
    /// From the release price table.
    Table,
    /// No price: the usage page shows tokens only ("–").
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EffectivePrice {
    pub source: PriceSource,
    pub currency: Currency,
    pub input_per_mtok: Option<f64>,
    pub output_per_mtok: Option<f64>,
}

/// `true` when `model` is the listed id itself or a dated snapshot of it
/// (`claude-haiku-4-5-20251001`, `gpt-5-2025-08-07`, `claude-opus-4-5@20251101`).
/// Anything else that merely starts with the id is another model
/// (`gpt-5` vs `gpt-5-codex`, `claude-opus-5` vs `claude-opus-5-9`) and must
/// not inherit its price: an unknown model shows "–", never a wrong estimate.
/// Case is ignored: vendors write `MiniMax-M3` and `GLM-5.3` in their docs
/// while gateways often expect the lowercase id.
fn names_model(listed: &str, model: &str) -> bool {
    let (listed, model) = (listed.to_ascii_lowercase(), model.to_ascii_lowercase());
    let Some(rest) = model.strip_prefix(listed.as_str()) else {
        return false;
    };
    if rest.is_empty() {
        return true;
    }
    let Some(date) = rest.strip_prefix(['-', '@']) else {
        return false;
    };
    date.len() >= 4 && date.chars().take(4).all(|c| c.is_ascii_digit())
}

/// Table price for a model: the longest matching entry wins.
fn table_price(provider: Provider, model: &str) -> Option<(f64, f64)> {
    TABLE
        .iter()
        .filter(|entry| entry.provider == provider && names_model(&entry.prefix, model))
        .max_by_key(|entry| entry.prefix.len())
        .map(|entry| (entry.input_usd_per_mtok, entry.output_usd_per_mtok))
}

/// The table decides; there is no other price source.
pub fn effective_price(provider: Provider, model: &str) -> EffectivePrice {
    match table_price(provider, model) {
        // Every table price is in USD, for Custom models too.
        Some((input, output)) => EffectivePrice {
            source: PriceSource::Table,
            currency: Currency::Usd,
            input_per_mtok: Some(input),
            output_per_mtok: Some(output),
        },
        None => EffectivePrice {
            source: PriceSource::Unknown,
            currency: provider.currency(),
            input_per_mtok: None,
            output_per_mtok: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shipped_table_parses_and_has_sane_prices() {
        assert!(!TABLE.is_empty());
        for entry in TABLE.iter() {
            assert!(!entry.prefix.is_empty());
            assert!(entry.input_usd_per_mtok > 0.0 && entry.output_usd_per_mtok > 0.0);
        }
    }

    #[test]
    fn custom_models_are_priced_by_model_id_in_usd() {
        for (model, input, output) in [
            ("deepseek-flash", 0.3, 1.2),
            ("deepseek-v4-pro", 1.32, 3.96),
            ("glm-5.3", 1.4, 4.4),
            // Case is ignored; `-flash` is its own entry, not `glm-5.3`.
            ("GLM-5.3-Flash", 0.15, 0.5),
            ("qwen-plus", 0.4, 1.2),
            ("qwen3.7-max-2026-06-08", 2.5, 7.5),
            ("qwen3.8-max-0902", 2.0, 6.0),
            ("MiniMax-M3", 0.3, 1.2),
            ("minimax-m3.1-flash", 0.15, 0.6),
        ] {
            let price = effective_price(Provider::Custom, model);
            assert_eq!(price.source, PriceSource::Table, "{model}");
            assert_eq!(price.currency, Currency::Usd, "{model}");
            assert_eq!(price.input_per_mtok, Some(input), "{model}");
            assert_eq!(price.output_per_mtok, Some(output), "{model}");
        }
        // Not listed, or another model that only starts with a listed id.
        for model in [
            "model-sekolah",
            "qwen-plus-character",
            "glm-5.3-flashy",
            "deepseek-chat",
        ] {
            assert_eq!(
                effective_price(Provider::Custom, model).source,
                PriceSource::Unknown,
                "{model}"
            );
        }
        // These prices belong to Custom only.
        assert_eq!(
            effective_price(Provider::Openai, "deepseek-flash").source,
            PriceSource::Unknown
        );
    }

    #[test]
    fn longest_prefix_wins() {
        let newer = effective_price(Provider::Anthropic, "claude-opus-5-5");
        let older = effective_price(Provider::Anthropic, "claude-opus-5");
        assert_eq!(newer.source, PriceSource::Table);
        assert_eq!(newer.input_per_mtok, Some(4.0));
        assert_eq!(older.input_per_mtok, Some(5.0));
        assert_eq!(newer.currency, Currency::Usd);
    }

    #[test]
    fn dated_snapshots_share_the_price_but_other_models_do_not() {
        let price = effective_price;
        for (provider, model, input) in [
            (Provider::Anthropic, "claude-haiku-5-5", 0.1),
            (Provider::Anthropic, "claude-haiku-4-5-20251001", 1.0),
            (Provider::Anthropic, "claude-opus-4-5@20251101", 5.0),
            (Provider::Openai, "gpt-5-2025-08-07", 1.25),
            (Provider::Openai, "gpt-5.4-mini", 0.75),
            (Provider::Openai, "gpt-5.4", 2.5),
            (Provider::Gemini, "gemini-4-neon", 3.0),
        ] {
            let found = price(provider, model);
            assert_eq!(found.source, PriceSource::Table, "{model}");
            assert_eq!(found.input_per_mtok, Some(input), "{model}");
        }
        // Starts with a listed id but is another model: no inherited price.
        for (provider, model) in [
            (Provider::Anthropic, "claude-opus-5-9"),
            (Provider::Anthropic, "claude-haiku-5-5-preview"),
            (Provider::Openai, "gpt-5-codex"),
            (Provider::Openai, "gpt-5.44"),
            (Provider::Openai, "o3-mini"),
            (Provider::Gemini, "gemini-4-neon-lite"),
            // A price listed for one provider never applies to another.
            (Provider::Openai, "claude-haiku-5-5"),
        ] {
            assert_eq!(
                price(provider, model).source,
                PriceSource::Unknown,
                "{model}"
            );
        }
    }

    #[test]
    fn table_has_no_duplicate_entries() {
        let mut seen = std::collections::HashSet::new();
        for entry in TABLE.iter() {
            assert!(
                seen.insert((entry.provider, entry.prefix.as_str())),
                "{} listed twice",
                entry.prefix
            );
        }
    }

    #[test]
    fn unknown_model_has_no_price() {
        let price = effective_price(Provider::Openai, "model-yang-belum-ada");
        assert_eq!(price.source, PriceSource::Unknown);
        assert_eq!(price.input_per_mtok, None);
    }

    #[test]
    fn custom_does_not_inherit_built_in_provider_prices() {
        // A model id listed for a built-in provider is not priced for Custom.
        let price = effective_price(Provider::Custom, "claude-haiku-5-5");
        assert_eq!(price.source, PriceSource::Unknown);
        assert_eq!(price.output_per_mtok, None);
    }
}
