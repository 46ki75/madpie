use std::{fs, io, path::Path};

use anyhow::{Context, Result, bail};
use madpie_core::{NewTask, Task};
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Frontmatter {
    title: String,
    status: Option<String>,
    priority: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    due: Option<String>,
}

pub(crate) fn read_task(path: &Path) -> Result<NewTask> {
    let document = if path == Path::new("-") {
        io::read_to_string(io::stdin().lock()).context("reading Markdown from stdin")?
    } else {
        fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?
    };
    parse(&document)
}

fn parse(document: &str) -> Result<NewTask> {
    let (yaml, body) = split_frontmatter(document)?;
    let meta: Frontmatter = yaml_serde::from_str(yaml).context("invalid task frontmatter")?;
    let mut task = NewTask::new(meta.title);
    if let Some(status) = meta.status {
        task.status = status
            .parse()
            .with_context(|| format!("invalid status: {status}"))?;
    }
    if let Some(priority) = meta.priority {
        task.priority = priority
            .parse()
            .with_context(|| format!("invalid priority: {priority}"))?;
    }
    task.due = meta
        .due
        .map(|s| s.parse())
        .transpose()
        .context("invalid due date")?;
    task.description = (!body.is_empty()).then(|| body.to_owned());
    Ok(task)
}

fn split_frontmatter(document: &str) -> Result<(&str, &str)> {
    let content = document
        .strip_prefix("---\n")
        .or_else(|| document.strip_prefix("---\r\n"))
        .context("expected YAML frontmatter starting with a line containing ---")?;
    let mut offset = 0;
    for line in content.split_inclusive('\n') {
        if matches!(line, "---\n" | "---\r\n" | "---") {
            return Ok((&content[..offset], &content[offset + line.len()..]));
        }
        offset += line.len();
    }
    bail!("missing closing --- line for task frontmatter")
}

pub(crate) fn export(task: &Task) -> Result<String> {
    let meta = Frontmatter {
        title: task.title.clone(),
        status: Some(task.status.to_string()),
        priority: Some(task.priority.to_string()),
        due: task.due.map(|due| due.to_string()),
    };
    let yaml = yaml_serde::to_string(&meta).context("encoding task frontmatter")?;
    Ok(format!(
        "---\n{yaml}---\n{}",
        task.description.as_deref().unwrap_or("")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use madpie_core::{Priority, Status};

    #[test]
    fn title_only_defaults() -> Result<()> {
        let task = parse("---\ntitle: Test\n---")?;
        assert_eq!(
            (task.priority, task.status),
            (Priority::Unset, Status::Inbox)
        );
        assert_eq!((task.due, task.description), (None, None));
        Ok(())
    }

    #[test]
    fn invalid_frontmatter_is_rejected() {
        for yaml in [
            "status: done",
            "title: [",
            "title: Test\nid: 42",
            "title: Test\nstatus: resolved",
            "title: Test\npriority: highest",
            "title: Test\ndue: 2033-02-29",
        ] {
            assert!(parse(&format!("---\n{yaml}\n---\n")).is_err(), "{yaml}");
        }
        assert!(parse("no frontmatter").is_err());
        assert!(parse("---\ntitle: Unclosed\n").is_err());
    }
}
