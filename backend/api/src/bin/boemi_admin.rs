//! `boemi-admin`: operator CLI run inside the `app` container, e.g.
//! `docker compose exec app boemi-admin reset-superadmin`.

use std::io::{self, BufRead};

use anyhow::{Context, bail};
use boemi_api::admin_cli;
use boemi_infra::{Config, PasswordHasher};
use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(
    name = "boemi-admin",
    about = "Perintah operator Boemi LMS (dijalankan di server)"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Setel ulang password (dan opsional username) satu-satunya super admin;
    /// semua sesinya dihapus (ADR-11).
    ResetSuperadmin {
        /// Username baru untuk super admin (opsional).
        #[arg(long)]
        username: Option<String>,
        /// Baca password dari stdin (satu baris) alih-alih prompt interaktif.
        #[arg(long)]
        password_stdin: bool,
    },
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Command::ResetSuperadmin {
            username,
            password_stdin,
        } => reset_superadmin(username, password_stdin).await,
    }
}

async fn reset_superadmin(username: Option<String>, password_stdin: bool) -> anyhow::Result<()> {
    let config = Config::from_env().context("konfigurasi tidak valid (cek DATABASE_URL)")?;
    let password = if password_stdin {
        let mut line = String::new();
        io::stdin()
            .lock()
            .read_line(&mut line)
            .context("gagal membaca password dari stdin")?;
        line.trim_end_matches(['\r', '\n']).to_owned()
    } else {
        let first = rpassword::prompt_password("Password baru super admin: ")
            .context("gagal membaca password")?;
        let second =
            rpassword::prompt_password("Ulangi password: ").context("gagal membaca password")?;
        if first != second {
            bail!("password tidak sama; ulangi perintah");
        }
        first
    };

    let pool = boemi_infra::connect(&config.database_url, 2)
        .await
        .context("tidak bisa terhubung ke database")?;
    let hasher = PasswordHasher::new(1)?;
    let outcome =
        admin_cli::reset_superadmin(&pool, &hasher, username.as_deref(), &password).await?;
    println!(
        "Password super admin `{}` diperbarui; {} sesi lama dihapus. Silakan login di /login.",
        outcome.username, outcome.sessions_removed
    );
    Ok(())
}
