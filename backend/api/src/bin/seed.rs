//! `cargo run --bin seed -- --profile demo|test|load [--reset]`
//! (`docs/TRD.md` 15). Refuses in `APP_ENV=production`.

use anyhow::Context;
use boemi_api::seed::{self, Profile, SeedDeps};
use boemi_infra::{Config, ImageProcessor, LocalImageStore, PasswordHasher};
use clap::Parser;

#[derive(Parser)]
#[command(
    name = "seed",
    about = "Muat data contoh Boemi LMS (bukan untuk produksi)"
)]
struct Cli {
    /// demo | test | load
    #[arg(long, default_value = "demo")]
    profile: Profile,
    /// Kosongkan semua tabel dulu.
    #[arg(long)]
    reset: bool,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let config = Config::from_env().context("konfigurasi tidak valid (cek DATABASE_URL)")?;
    seed::ensure_allowed(config.app_env)?;

    let pool = boemi_infra::connect(&config.database_url, 4)
        .await
        .context("tidak bisa terhubung ke database")?;
    boemi_infra::run_migrations(&pool)
        .await
        .context("migrasi gagal")?;
    if cli.reset {
        seed::reset(&pool).await?;
        println!("Semua tabel dikosongkan.");
    }
    let hasher = PasswordHasher::new(1)?;
    let images = LocalImageStore::new(config.image_storage_dir.clone());
    let processor = ImageProcessor::new(config.image_max_bytes);
    let deps = SeedDeps {
        hasher: &hasher,
        images: &images,
        processor: &processor,
    };
    let summary = seed::run(&pool, &deps, cli.profile).await?;
    println!(
        "Seed {:?} selesai: {} guru, {} pengawas, {} kelas, {} mapel, {} siswa, {} room, {} soal, {} attempt. Password semua akun: {}",
        cli.profile,
        summary.teachers,
        summary.proctors,
        summary.classes,
        summary.subjects,
        summary.students,
        summary.rooms,
        summary.questions,
        summary.attempts,
        seed::DEV_PASSWORD
    );
    println!("Akun: superadmin, guru.mtk, siswa.7a.01, pengawas.01, …");
    Ok(())
}
