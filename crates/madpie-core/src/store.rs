use std::path::Path;

use chrono::{DateTime, NaiveDate, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, ConnectOptions, Database, DatabaseConnection, DbErr,
    EntityTrait, QueryFilter, QueryOrder, Set, SqliteTransactionMode, TransactionOptions,
    TransactionTrait,
};
use sea_orm_migration::MigratorTrait;

use crate::{Deadline, ListFilter, NewTask, Status, Task, TaskPatch, entity, migration::Migrator};

/// Failures shared by all callers of the task store.
#[derive(Debug, thiserror::Error)]
pub enum TaskError {
    /// No task has this ID.
    #[error("task {0} not found")]
    NotFound(i64),
    /// The requested title is empty or whitespace-only.
    #[error("title cannot be blank")]
    BlankTitle,
    /// The database directory could not be prepared.
    #[error("could not prepare database path: {0}")]
    Path(#[from] std::io::Error),
    /// SQLite or a schema migration failed.
    #[error(transparent)]
    Database(#[from] DbErr),
}

/// SQLite-backed task operations. Clones share the database connection pool.
#[derive(Clone)]
pub struct TaskStore(DatabaseConnection);

impl TaskStore {
    /// Open a database file, creating parent directories and applying pending migrations.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, TaskError> {
        let path = std::path::absolute(path)?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // Pass the filename as a path, not a URL: `?`, `%`, etc. may be literal characters.
        let mut options = ConnectOptions::new("sqlite://");
        options.map_sqlx_sqlite_opts(move |opts| opts.filename(&path).create_if_missing(true));
        let db = Database::connect(options).await?;
        // Serialize first-run migrations across processes; commit DDL and its version together.
        let txn = db
            .begin_with_options(TransactionOptions {
                sqlite_transaction_mode: Some(SqliteTransactionMode::Immediate),
                ..Default::default()
            })
            .await?;
        Migrator::up(&txn, None).await?;
        txn.commit().await?;
        Ok(Self(db))
    }

    /// Insert a new task and return the persisted task with its generated ID.
    pub async fn add(&self, input: NewTask) -> Result<Task, TaskError> {
        let (date, at) = due_columns(input.due);
        let model = entity::ActiveModel {
            title: Set(title(input.title)?),
            description: Set(input.description),
            priority: Set(input.priority),
            status: Set(input.status),
            due_date: Set(date),
            due_at: Set(at),
            ..Default::default()
        };
        Ok(model.insert(&self.0).await?.into())
    }

    /// Fetch a task by its stable ID.
    pub async fn get(&self, id: i64) -> Result<Task, TaskError> {
        entity::Entity::find_by_id(id)
            .one(&self.0)
            .await?
            .map(Task::from)
            .ok_or(TaskError::NotFound(id))
    }

    /// Apply only the supplied changes, in one update. An empty patch returns the existing task.
    pub async fn edit(&self, id: i64, patch: TaskPatch) -> Result<Task, TaskError> {
        let mut model = entity::ActiveModel {
            id: Set(id),
            ..Default::default()
        };
        if let Some(value) = patch.title {
            model.title = Set(title(value)?);
        }
        if let Some(value) = patch.description {
            model.description = Set(value);
        }
        if let Some(value) = patch.status {
            model.status = Set(value);
        }
        if let Some(value) = patch.priority {
            model.priority = Set(value);
        }
        if let Some(value) = patch.due {
            let (date, at) = due_columns(value);
            model.due_date = Set(date);
            model.due_at = Set(at);
        }
        match model.update(&self.0).await {
            Ok(model) => Ok(model.into()),
            Err(DbErr::RecordNotUpdated | DbErr::RecordNotFound(_)) => Err(TaskError::NotFound(id)),
            Err(err) => Err(err.into()),
        }
    }

    /// List matching tasks in ascending ID order.
    pub async fn list(&self, filter: ListFilter) -> Result<Vec<Task>, TaskError> {
        let query = entity::Entity::find();
        let status = entity::Column::Status;
        let query = match filter {
            ListFilter::Unresolved => query.filter(status.is_not_in(Status::RESOLVED)),
            ListFilter::Resolved => query.filter(status.is_in(Status::RESOLVED)),
            ListFilter::Status(value) => query.filter(status.eq(value)),
            ListFilter::All => query,
        };
        Ok(query
            .order_by_asc(entity::Column::Id)
            .all(&self.0)
            .await?
            .into_iter()
            .map(Task::from)
            .collect())
    }
}

fn title(value: String) -> Result<String, TaskError> {
    if value.trim().is_empty() {
        Err(TaskError::BlankTitle)
    } else {
        Ok(value)
    }
}

fn due_columns(value: Option<Deadline>) -> (Option<NaiveDate>, Option<DateTime<Utc>>) {
    match value {
        Some(Deadline::Date(day)) => (Some(day), None),
        Some(Deadline::At(instant)) => (None, Some(instant)),
        None => (None, None),
    }
}

impl From<entity::Model> for Task {
    fn from(row: entity::Model) -> Self {
        Self {
            id: row.id,
            title: row.title,
            description: row.description,
            priority: row.priority,
            status: row.status,
            due: row
                .due_date
                .map(Deadline::Date)
                .or_else(|| row.due_at.map(Deadline::At)),
        }
    }
}
