use std::{env, fs, io::Write, process::Command};

use anyhow::{Context, Result, ensure};

/// `None` means unchanged, including opening and closing a task with no description.
pub(crate) fn edit(original: &str) -> Result<Option<String>> {
    let mut editor = preferred_editor()?;
    let mut draft = tempfile::Builder::new()
        .prefix("madpie-")
        .suffix(".md")
        .tempfile()
        .context("creating temporary Markdown file")?;
    draft
        .write_all(original.as_bytes())
        .context("writing editor draft")?;
    // Release the handle before launch; editors may replace the file on save.
    let path = draft.into_temp_path();
    let status = editor
        .arg(&path)
        .status()
        .with_context(|| format!("launching editor {:?}", editor.get_program()))?;
    ensure!(
        status.success(),
        "editor exited with {status}; no changes saved"
    );
    let edited = fs::read_to_string(path).context("reading edited Markdown as UTF-8")?;
    Ok((edited != original).then_some(edited))
}

fn preferred_editor() -> Result<Command> {
    let (name, value) = ["VISUAL", "EDITOR"]
        .into_iter()
        .find_map(|name| {
            env::var_os(name)
                .filter(|v| !v.as_encoded_bytes().trim_ascii().is_empty())
                .map(|v| (name, v))
        })
        .context("set VISUAL or EDITOR to an editor command (for example, code --wait)")?;
    let value = value
        .to_str()
        .with_context(|| format!("{name} is not valid Unicode"))?;
    #[cfg(not(windows))]
    let args = shlex::split(value).with_context(|| format!("invalid quoting in {name}"))?;
    #[cfg(windows)]
    let args = winsplit::split(value.trim());
    let (program, args) = args
        .split_first()
        .filter(|(p, _)| !p.is_empty())
        .with_context(|| format!("{name} has no editor executable"))?;
    let mut command = Command::new(program);
    command.args(args);
    Ok(command)
}
