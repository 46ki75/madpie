use std::path::PathBuf;

use anyhow::{Context, Result};

pub(crate) fn default_db() -> Result<PathBuf> {
    #[cfg(windows)]
    let dir = dirs::data_local_dir().map(|dir| dir.join("madpie").join("data"));
    #[cfg(not(windows))]
    let dir = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| dirs::home_dir().map(|home| home.join(".local/share")))
        .map(|dir| dir.join("madpie"));

    Ok(dir
        .context("cannot determine the data directory; set MADPIE_DB or pass --db <PATH>")?
        .join("tasks.sqlite3"))
}
