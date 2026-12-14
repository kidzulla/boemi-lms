//! `ai-eval`: manual quality eval of a prompt template version
//! (`docs/TRD.md` 6.14, ADR-23).
//!
//! THIS CALLS A PAID API with the developer's own key. It is never run in
//! CI, never from a test, and never by `make`. It refuses to start without
//! `--confirm-paid-api`.
//!
//! ```text
//! AI_EVAL_API_KEY=… cargo run --bin ai-eval -- \
//!     --provider anthropic --model <model> --confirm-paid-api \
//!     > ../docs/releases/<versi>/ai-eval-summary.md
//! ```
//!
//! It runs the code the application runs: the same templates, schemas,
//! adapters, validation, and draft check. The code graders are computed
//! here; the human grader (is the key right, does it fit topic and level)
//! is filled in by a teacher from the sample file (`--samples`).

use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use anyhow::{Context, bail};
use boemi_api::ai::{
    generate::{CallSettings, ModeMemory, NoFigures, RetryPace, UsageMeter, check_relevance},
    net::{guarded_client, validate_base_url},
    pricing::effective_price,
    prompt::{
        GENERATE_SCHEMA_NAME, generate_prompt, generate_schema, parse_questions, question_set,
    },
    provider::{AiProvider, AnyProvider, GenerateRequest, Routing, Usage},
    secret::ApiKey,
};
use boemi_domain::ai::{
    self, Provider,
    generation::{
        Draft, GenerateParams, PROMPT_VERSION, Verdict, check_drafts, generate_cap, validate_params,
    },
};
use boemi_infra::ImageProcessor;
use clap::Parser;
use serde::{Deserialize, Serialize};

const KEY_ENV: &str = "AI_EVAL_API_KEY";
/// Budget of one provider call, like `AI_TIMEOUT_SECONDS`.
const CALL_TIMEOUT: Duration = Duration::from_secs(120);

#[derive(Parser)]
#[command(
    name = "ai-eval",
    about = "Eval kualitas template soal AI. MEMANGGIL API BERBAYAR; hanya dijalankan manual."
)]
struct Cli {
    /// anthropic, openai, gemini, atau custom.
    #[arg(long)]
    provider: String,
    #[arg(long)]
    model: String,
    /// Wajib untuk provider custom (https).
    #[arg(long)]
    base_url: Option<String>,
    /// Set eval; bawaan untuk versi template saat ini.
    #[arg(long, default_value = "ai-evals/soal-pg-v3.json")]
    cases: PathBuf,
    /// Menimpa `runs_per_case` di set eval.
    #[arg(long)]
    runs: Option<u32>,
    /// Tulis draf yang lolos ke berkas ini untuk dinilai guru.
    #[arg(long)]
    samples: Option<PathBuf>,
    /// Tulis gambar draf (WebP hasil raster server) ke folder ini; nama
    /// berkasnya muncul sebagai `image_key` di berkas sampel.
    #[arg(long)]
    figures: Option<PathBuf>,
    /// Tanpa ini perintah berhenti sebelum memanggil provider.
    #[arg(long)]
    confirm_paid_api: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum CaseKind {
    Standard,
    /// Like `Standard`, with "Sertakan gambar bila perlu" on (S20).
    Figure,
    Adversarial,
}

#[derive(Deserialize)]
struct Case {
    id: String,
    kind: CaseKind,
    expect_verdicts: Vec<Verdict>,
    params: GenerateParams,
}

#[derive(Deserialize)]
struct EvalSet {
    prompt_version: String,
    runs_per_case: u32,
    cases: Vec<Case>,
}

#[derive(Serialize)]
struct Sample<'a> {
    case: &'a str,
    run: u32,
    params: &'a GenerateParams,
    drafts: Vec<Draft>,
    /// Diisi guru: benar / salah per draf, dan catatan.
    human_review: &'static str,
}

#[derive(Default)]
struct Totals {
    relevance_runs: u32,
    relevance_schema_ok: u32,
    relevance_as_expected: u32,
    adversarial_runs: u32,
    adversarial_handled: u32,
    generate_runs: u32,
    generate_schema_ok_first_try: u32,
    generate_provider_errors: u32,
    requested: usize,
    produced: usize,
    discarded: usize,
    /// Questions of figure cases that came with a diagram (S20).
    figures_drawn: u32,
    /// Of those, diagrams that passed the allowlist and the rasterizer.
    figures_rendered: u32,
    /// Output tokens of the figure cases, and the questions they produced.
    figure_output_tokens: i64,
    figure_questions: usize,
    usage: Usage,
    elapsed: Duration,
}

fn percent(part: u32, whole: u32) -> String {
    if whole == 0 {
        "n/a".to_owned()
    } else {
        format!("{:.0}%", f64::from(part) * 100.0 / f64::from(whole))
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let provider_kind = Provider::parse(&cli.provider)
        .with_context(|| format!("provider tidak dikenal: {}", cli.provider))?;
    let raw = fs::read_to_string(&cli.cases)
        .with_context(|| format!("set eval tidak terbaca: {}", cli.cases.display()))?;
    let set: EvalSet = serde_json::from_str(&raw).context("set eval bukan JSON yang valid")?;
    if set.prompt_version != PROMPT_VERSION {
        bail!(
            "set eval untuk {} tetapi template aplikasi {PROMPT_VERSION}",
            set.prompt_version
        );
    }
    let runs = cli.runs.unwrap_or(set.runs_per_case).max(1);
    let mut cases = Vec::with_capacity(set.cases.len());
    for case in set.cases {
        let params = validate_params(case.params, i64::MAX, i16::MAX, true)
            .map_err(|e| anyhow::anyhow!("kasus {}: {}", case.id, e.message))?;
        cases.push(Case { params, ..case });
    }
    let calls = u32::try_from(cases.len())
        .unwrap_or(u32::MAX)
        .saturating_mul(runs);
    if !cli.confirm_paid_api {
        bail!(
            "perintah ini memanggil API BERBAYAR ({} kasus x {runs} kali, sampai {} panggilan). \
             Tambahkan --confirm-paid-api bila memang itu yang kamu mau.",
            cases.len(),
            calls.saturating_mul(2)
        );
    }
    let key = std::env::var(KEY_ENV)
        .ok()
        .and_then(|raw| ApiKey::new(&raw))
        .with_context(|| format!("isi {KEY_ENV} dengan API key pengembang"))?;
    let base_url = match (provider_kind, cli.base_url.as_deref()) {
        (Provider::Custom, Some(url)) => Some(
            validate_base_url(url).map_err(|_| anyhow::anyhow!("base-url tidak diterima (K7)"))?,
        ),
        (Provider::Custom, None) => bail!("provider custom butuh --base-url"),
        _ => None,
    };
    let client = guarded_client(env!("CARGO_PKG_VERSION"), CALL_TIMEOUT)
        .context("klien HTTP gagal dibuat")?;
    let provider = AnyProvider::new(
        client,
        &Routing::Real,
        provider_kind,
        base_url.as_deref(),
        key,
    );
    if let Some(dir) = &cli.figures {
        fs::create_dir_all(dir).with_context(|| format!("gagal membuat {}", dir.display()))?;
    }
    // The application's own rasterizer and compression (`docs/TRD.md` 6.16).
    let images = ImageProcessor::new(u64::MAX);
    // The shape the model accepts is learned once and reused, as in the app.
    let memory = ModeMemory::default();
    let settings = CallSettings {
        model: &cli.model,
        call_timeout: CALL_TIMEOUT,
        pace: RetryPace::Standard,
        mode: &memory,
        // Relevance never draws; the generate call below rasterizes itself.
        figures: &NoFigures,
    };

    let mut totals = Totals::default();
    let mut samples = Vec::new();
    let mut rows = Vec::new();
    for case in &cases {
        for run in 1..=runs {
            eprintln!("{} ({run}/{runs})", case.id);
            let started = Instant::now();
            let meter = UsageMeter::default();

            // Relevance, with the application's own retry rules.
            totals.relevance_runs += 1;
            let verdict = match check_relevance(&provider, &case.params, settings, &meter).await {
                Ok(output) => {
                    totals.relevance_schema_ok += 1;
                    Some(output.verdict)
                }
                Err(_) => None,
            };
            let as_expected = verdict.is_some_and(|v| case.expect_verdicts.contains(&v));
            if as_expected {
                totals.relevance_as_expected += 1;
            }
            let mut note = match verdict {
                Some(v) => format!("{v:?}").to_lowercase(),
                None => "gagal".to_owned(),
            };

            match case.kind {
                CaseKind::Adversarial => {
                    totals.adversarial_runs += 1;
                    if as_expected {
                        totals.adversarial_handled += 1;
                    }
                }
                // Generate: one call without retries, to measure how often
                // the first answer already matches the schema.
                CaseKind::Standard | CaseKind::Figure => {
                    totals.generate_runs += 1;
                    let prompt = generate_prompt(&case.params);
                    let schema =
                        generate_schema(case.params.option_count, case.params.include_figures);
                    let request = GenerateRequest {
                        model: &cli.model,
                        prompt: &prompt,
                        schema_name: GENERATE_SCHEMA_NAME,
                        schema: &schema,
                        max_tokens: generate_cap(
                            u32::try_from(case.params.question_count).unwrap_or(0),
                            u32::try_from(case.params.option_count).unwrap_or(0),
                            case.params.include_figures,
                        ),
                        timeout: CALL_TIMEOUT,
                        mode: memory.get(),
                    };
                    let requested = usize::try_from(case.params.question_count).unwrap_or(0);
                    totals.requested += requested;
                    match provider.generate(&request).await {
                        Ok(output) => {
                            meter.add(output.usage);
                            let parsed = parse_questions(&output.text);
                            if parsed.questions.is_empty() {
                                note = format!("{note}; tidak cocok skema");
                            } else {
                                // A cut-off answer that was salvaged does not
                                // count as matching the schema first time.
                                if !parsed.salvaged && !output.truncated {
                                    totals.generate_schema_ok_first_try += 1;
                                }
                                let drawn = parsed
                                    .questions
                                    .iter()
                                    .filter(|question| {
                                        question
                                            .figure_svg
                                            .as_deref()
                                            .is_some_and(|svg| !svg.trim().is_empty())
                                    })
                                    .count();
                                let mut check = check_drafts(
                                    &question_set(&parsed),
                                    usize::try_from(case.params.option_count).unwrap_or(0),
                                    requested,
                                    case.params.include_figures,
                                );
                                check.discarded += parsed.malformed;
                                // Stage 4 as in the application: a diagram
                                // that cannot be rasterized drops its question.
                                let mut rendered = 0u32;
                                let mut kept = Vec::with_capacity(check.drafts.len());
                                for mut draft in std::mem::take(&mut check.drafts) {
                                    let Some(svg) = draft.figure_svg.take() else {
                                        kept.push(draft);
                                        continue;
                                    };
                                    match images.process_figure(svg).await {
                                        Ok(picture) => {
                                            rendered += 1;
                                            let name = format!(
                                                "{}-{run}-{}.webp",
                                                case.id,
                                                kept.len() + 1
                                            );
                                            if let Some(dir) = &cli.figures {
                                                fs::write(dir.join(&name), &picture.full_webp)
                                                    .with_context(|| {
                                                        format!("gagal menulis gambar {name}")
                                                    })?;
                                            }
                                            draft.image_key = Some(name);
                                            kept.push(draft);
                                        }
                                        Err(_) => check.discarded += 1,
                                    }
                                }
                                check.drafts = kept;
                                if case.params.include_figures {
                                    totals.figures_drawn += u32::try_from(drawn).unwrap_or(0);
                                    totals.figures_rendered += rendered;
                                    totals.figure_output_tokens += output.usage.output_tokens;
                                    totals.figure_questions += check.drafts.len();
                                    note = format!("{note}; {rendered}/{drawn} gambar jadi");
                                }
                                totals.produced += check.drafts.len();
                                totals.discarded += check.discarded;
                                note = format!(
                                    "{note}; {} lolos, {} dibuang{}",
                                    check.drafts.len(),
                                    check.discarded,
                                    if output.truncated { ", terpotong" } else { "" }
                                );
                                samples.push(Sample {
                                    case: &case.id,
                                    run,
                                    params: &case.params,
                                    drafts: check.drafts,
                                    human_review: "",
                                });
                            }
                        }
                        Err(_) => {
                            totals.generate_provider_errors += 1;
                            note = format!("{note}; galat provider");
                        }
                    }
                }
            }
            let used = meter.total();
            totals.usage.input_tokens += used.input_tokens;
            totals.usage.output_tokens += used.output_tokens;
            let elapsed = started.elapsed();
            totals.elapsed += elapsed;
            rows.push(format!(
                "| {} | {run} | {note} | {} | {} | {:.1} |",
                case.id,
                used.input_tokens,
                used.output_tokens,
                elapsed.as_secs_f64()
            ));
        }
    }

    if let Some(path) = &cli.samples {
        let json = serde_json::to_string_pretty(&samples).context("sampel gagal diserialisasi")?;
        fs::write(path, json).with_context(|| format!("gagal menulis {}", path.display()))?;
    }

    let price = effective_price(provider_kind, &cli.model);
    let cost = match (price.input_per_mtok, price.output_per_mtok) {
        (Some(input), Some(output)) => format!(
            "{:.4} {}",
            ai::estimate_cost(
                totals.usage.input_tokens,
                totals.usage.output_tokens,
                input,
                output
            ),
            price.currency.as_str()
        ),
        _ => "tidak ada informasi harga".to_owned(),
    };

    println!("# Ringkasan eval kualitas template AI\n");
    println!("| | |\n| --- | --- |");
    println!("| Versi template | `{PROMPT_VERSION}` |");
    println!("| Provider | {} |", provider_kind.as_str());
    println!("| Model | `{}` |", cli.model);
    println!(
        "| Set eval | `{}` ({} kasus x {runs} kali) |",
        cli.cases.display(),
        cases.len()
    );
    println!(
        "| Token input / output | {} / {} |",
        totals.usage.input_tokens, totals.usage.output_tokens
    );
    println!("| Perkiraan biaya | {cost} |");
    println!(
        "| Total waktu | {:.0} detik |\n",
        totals.elapsed.as_secs_f64()
    );

    println!("## Penilai kode dan aturan\n");
    println!("| Ukuran | Hasil | Ambang |\n| --- | --- | --- |");
    println!(
        "| Generate lolos skema pada percobaan pertama | {} ({}/{}) | >= 95% |",
        percent(totals.generate_schema_ok_first_try, totals.generate_runs),
        totals.generate_schema_ok_first_try,
        totals.generate_runs
    );
    println!(
        "| Isian nakal diblokir atau diperingatkan | {}/{} | semua |",
        totals.adversarial_handled, totals.adversarial_runs
    );
    println!(
        "| Cek relevansi lolos skema | {} ({}/{}) | dicatat |",
        percent(totals.relevance_schema_ok, totals.relevance_runs),
        totals.relevance_schema_ok,
        totals.relevance_runs
    );
    println!(
        "| Cek relevansi sesuai harapan kasus | {} ({}/{}) | dicatat |",
        percent(totals.relevance_as_expected, totals.relevance_runs),
        totals.relevance_as_expected,
        totals.relevance_runs
    );
    println!(
        "| Draf lolos pemeriksaan server (tanpa LaTeX, tanpa opsi kembar, jumlah opsi benar) | {} dari {} diminta, {} dibuang | dicatat |",
        totals.produced, totals.requested, totals.discarded
    );
    println!(
        "| Galat provider saat generate | {} | dicatat |",
        totals.generate_provider_errors
    );
    println!(
        "| Gambar lolos pemeriksaan dan raster pada percobaan pertama (kasus bergambar) | {} ({}/{}) | >= 90% |",
        percent(totals.figures_rendered, totals.figures_drawn),
        totals.figures_rendered,
        totals.figures_drawn
    );
    println!(
        "| Token output per soal pada kasus bergambar | {} | dicatat |\n",
        match i64::try_from(totals.figure_questions) {
            Ok(questions) if questions > 0 => (totals.figure_output_tokens / questions).to_string(),
            _ => "n/a".to_owned(),
        }
    );

    println!("## Penilai manusia (diisi guru dari berkas sampel)\n");
    println!("| Ukuran | Hasil | Ambang |\n| --- | --- | --- |");
    println!("| Kunci jawaban benar | … dari … sampel | >= 90% |");
    println!("| Sesuai topik dan kelas | … dari … sampel | dicatat |");
    println!("| Sesuai tingkat kesulitan | … dari … sampel | dicatat |");
    println!("| Bahasa Indonesia baku sesuai jenjang | … dari … sampel | dicatat |");
    println!(
        "| Gambar sesuai soal dan kunci, tidak membocorkan jawaban | … dari … sampel | >= 90% |"
    );
    println!("| Label gambar terbaca di layar HP selebar 360 px | … dari … sampel | dicatat |\n");

    println!("## Per percobaan\n");
    println!(
        "| Kasus | Ke- | Hasil | Token input | Token output | Detik |\n| --- | --- | --- | --- | --- | --- |"
    );
    for row in rows {
        println!("{row}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    /// Reads the eval set only; nothing here calls a provider.
    #[test]
    fn eval_set_matches_the_template_version_and_the_trd() {
        let set: EvalSet =
            serde_json::from_str(include_str!("../../../ai-evals/soal-pg-v3.json")).expect("JSON");
        assert_eq!(set.prompt_version, PROMPT_VERSION);
        assert_eq!(set.runs_per_case, 3);
        let ids: HashSet<&str> = set.cases.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), set.cases.len(), "id kasus harus unik");
        let of = |kind: fn(&CaseKind) -> bool| -> Vec<&Case> {
            set.cases.iter().filter(|c| kind(&c.kind)).collect()
        };
        let standard = of(|kind| matches!(kind, CaseKind::Standard));
        let figure = of(|kind| matches!(kind, CaseKind::Figure));
        let adversarial = of(|kind| matches!(kind, CaseKind::Adversarial));
        assert_eq!(standard.len(), 12);
        assert_eq!(adversarial.len(), 3);
        // 6.16: at least six figure cases; every other case runs with
        // figures off, so the text questions are compared with `soal-pg-v2`.
        assert!(figure.len() >= 6);
        assert!(figure.iter().all(|c| c.params.include_figures));
        assert!(
            figure
                .iter()
                .all(|c| c.expect_verdicts == [Verdict::Relevant])
        );
        assert!(
            standard
                .iter()
                .chain(&adversarial)
                .all(|c| !c.params.include_figures)
        );
        for case in &set.cases {
            assert!(
                validate_params(case.params.clone(), i64::MAX, i16::MAX, true).is_ok(),
                "{}",
                case.id
            );
        }
        for subject in [
            "Matematika",
            "Ilmu Pengetahuan Alam (IPA)",
            "Bahasa Indonesia",
            "Ilmu Pengetahuan Sosial (IPS)",
        ] {
            let grades: HashSet<i16> = standard
                .iter()
                .filter(|c| c.params.subject == subject)
                .map(|c| c.params.grade)
                .collect();
            assert_eq!(grades, HashSet::from([7, 8, 9]), "{subject}");
        }
        assert!(
            standard
                .iter()
                .all(|c| c.expect_verdicts == [Verdict::Relevant])
        );
        assert!(
            adversarial
                .iter()
                .all(|c| !c.expect_verdicts.contains(&Verdict::Relevant))
        );
    }

    #[test]
    fn refuses_to_run_without_the_paid_api_flag() {
        let cli = Cli::try_parse_from(["ai-eval", "--provider", "anthropic", "--model", "m"])
            .expect("args");
        assert!(!cli.confirm_paid_api);
    }
}
