//! Command-line interface for madpie.

mod cli;
mod editor;
mod list;
mod markdown;
mod path;

use anyhow::{Context, Result};
use clap::Parser;
use madpie_core::TaskStore;

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let cli = cli::Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();

    let path = match cli.db {
        Some(path) => path,
        None => path::default_db()?,
    };
    tracing::debug!(database = %path.display(), "opening task database");
    let store = TaskStore::open(&path)
        .await
        .with_context(|| format!("opening task database at {}", path.display()))?;
    cli.command.run(&store).await
}
