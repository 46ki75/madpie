use std::{
    io::{self, Write},
    path::PathBuf,
};

use anyhow::Result;
use clap::{Args, ColorChoice, Parser, Subcommand};
use madpie_core::{Deadline, ListFilter, NewTask, Priority, Status, TaskPatch, TaskStore};

use crate::{editor, list, markdown};

#[derive(Parser)]
#[command(version, about = "Manage tasks in a local SQLite database")]
pub(crate) struct Cli {
    /// Path to the SQLite database file.
    #[arg(long, global = true, env = "MADPIE_DB", value_name = "PATH")]
    pub db: Option<PathBuf>,
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub(crate) enum Command {
    /// Capture a task (default: inbox, unset priority).
    Add {
        title: String,
        #[command(flatten)]
        fields: Fields,
    },
    /// Update a task. Omitted fields retain their values.
    Edit {
        id: i64,
        #[arg(long)]
        title: Option<String>,
        #[command(flatten)]
        fields: Fields,
        /// Remove the deadline.
        #[arg(long, conflicts_with = "due")]
        clear_due: bool,
        /// Remove the description.
        #[arg(long, conflicts_with = "description")]
        clear_description: bool,
        /// Edit the Markdown description in VISUAL or EDITOR.
        #[arg(short = 'e', long, conflicts_with_all = ["description", "clear_description"])]
        editor: bool,
    },
    /// Write one task as Markdown with YAML frontmatter to stdout.
    Export { id: i64 },
    /// Create a new task from Markdown with YAML frontmatter.
    Import {
        /// Path to the Markdown file, or '-' to read from standard input (stdin).
        file: PathBuf,
    },
    /// Show all fields of one task.
    Show { id: i64 },
    /// List tasks in ID order (default: unresolved only).
    List {
        /// Include both unresolved and resolved tasks.
        #[arg(long, conflicts_with_all = ["resolved", "status"])]
        all: bool,
        /// Show only canceled, duplicate, or completed tasks.
        #[arg(long, conflicts_with = "status")]
        resolved: bool,
        /// Highlight blocked tasks, urgent priorities, and overdue deadlines (auto respects NO_COLOR).
        #[arg(long, value_enum, default_value_t = ColorChoice::Auto)]
        color: ColorChoice,
        /// Show only tasks with this exact status.
        #[arg(long)]
        status: Option<Status>,
    },
}

#[derive(Args)]
pub(crate) struct Fields {
    /// Free-form task notes.
    #[arg(long)]
    description: Option<String>,
    /// unset, urgent, high, medium, or low.
    #[arg(long)]
    priority: Option<Priority>,
    /// inbox, backlog, planned, in-progress, blocked, cancel, duplicate, or done.
    #[arg(long)]
    status: Option<Status>,
    /// Calendar date (YYYY-MM-DD) or RFC 3339 timestamp with an explicit offset.
    #[arg(long)]
    due: Option<Deadline>,
}

impl Command {
    pub(crate) async fn run(self, store: &TaskStore) -> Result<()> {
        let stdout = io::stdout();
        match self {
            Self::Add { title, fields } => {
                let task = store
                    .add(NewTask {
                        title,
                        priority: fields.priority.unwrap_or_default(),
                        status: fields.status.unwrap_or_default(),
                        description: fields.description,
                        due: fields.due,
                    })
                    .await?;
                writeln!(stdout.lock(), "Added task {}", task.id)?;
            }
            Self::Edit {
                id,
                title,
                fields,
                clear_due,
                clear_description,
                editor,
            } => {
                let description = if editor {
                    let original = store.get(id).await?.description;
                    let edited = editor::edit(original.as_deref().unwrap_or(""))?;
                    if edited.is_none()
                        && title.is_none()
                        && fields.priority.is_none()
                        && fields.status.is_none()
                        && fields.due.is_none()
                        && !clear_due
                    {
                        writeln!(stdout.lock(), "Task {id} unchanged")?;
                        return Ok(());
                    }
                    edited.map(|body| (!body.is_empty()).then_some(body))
                } else {
                    fields
                        .description
                        .map(Some)
                        .or(clear_description.then_some(None))
                };
                store
                    .edit(
                        id,
                        TaskPatch {
                            title,
                            priority: fields.priority,
                            status: fields.status,
                            due: fields.due.map(Some).or(clear_due.then_some(None)),
                            description,
                        },
                    )
                    .await?;
                writeln!(stdout.lock(), "Updated task {id}")?;
            }
            Self::Export { id } => {
                let document = markdown::export(&store.get(id).await?)?;
                stdout.lock().write_all(document.as_bytes())?;
            }
            Self::Import { file } => {
                let task = store.add(markdown::read_task(&file)?).await?;
                writeln!(stdout.lock(), "Added task {}", task.id)?;
            }
            Self::Show { id } => {
                let task = store.get(id).await?;
                writeln!(
                    stdout.lock(),
                    "ID: {}\nTitle: {}\nStatus: {}\nPriority: {}\nDue: {}\nDescription: {}",
                    task.id,
                    task.title,
                    task.status,
                    task.priority,
                    list::due_label(task.due),
                    task.description.as_deref().unwrap_or("")
                )?;
            }
            Self::List {
                all,
                resolved,
                status,
                color,
            } => {
                let filter = match status {
                    Some(status) => ListFilter::Status(status),
                    None if all => ListFilter::All,
                    None if resolved => ListFilter::Resolved,
                    None => ListFilter::Unresolved,
                };
                let tasks = store.list(filter).await?;
                list::print(&tasks, color)?;
            }
        }
        Ok(())
    }
}
