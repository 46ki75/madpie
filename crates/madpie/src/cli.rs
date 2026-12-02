use std::{
    io::{self, Write},
    path::PathBuf,
};

use anyhow::Result;
use clap::{Args, Parser, Subcommand};
use madpie_core::{Deadline, ListFilter, NewTask, Priority, Status, Task, TaskPatch, TaskStore};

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
            } => {
                store
                    .edit(
                        id,
                        TaskPatch {
                            title,
                            priority: fields.priority,
                            status: fields.status,
                            due: fields.due.map(Some).or(clear_due.then_some(None)),
                            description: fields
                                .description
                                .map(Some)
                                .or(clear_description.then_some(None)),
                        },
                    )
                    .await?;
                writeln!(stdout.lock(), "Updated task {id}")?;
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
                    due_label(&task),
                    task.description.as_deref().unwrap_or("")
                )?;
            }
            Self::List {
                all,
                resolved,
                status,
            } => {
                let filter = match status {
                    Some(status) => ListFilter::Status(status),
                    None if all => ListFilter::All,
                    None if resolved => ListFilter::Resolved,
                    None => ListFilter::Unresolved,
                };
                let tasks = store.list(filter).await?;
                let mut out = stdout.lock();
                writeln!(out, "ID\tSTATUS\tPRIORITY\tDUE\tTITLE")?;
                for task in tasks {
                    writeln!(
                        out,
                        "{}\t{}\t{}\t{}\t{}",
                        task.id,
                        task.status,
                        task.priority,
                        due_label(&task),
                        task.title.replace(['\t', '\n', '\r'], " ")
                    )?;
                }
            }
        }
        Ok(())
    }
}

fn due_label(task: &Task) -> String {
    task.due
        .map(|value| value.to_string())
        .unwrap_or_else(|| "-".into())
}
