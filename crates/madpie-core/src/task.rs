use std::{fmt, str::FromStr};

use chrono::{DateTime, NaiveDate, SecondsFormat, TimeZone, Utc};
use sea_orm::{DeriveActiveEnum, EnumIter};
use strum::{Display, EnumString};

/// Relative importance of a task. `Unset` is distinct from `Low`.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Display, EnumString, EnumIter, DeriveActiveEnum,
)]
#[strum(serialize_all = "kebab-case")]
#[sea_orm(rs_type = "String", db_type = "Text", rename_all = "kebab-case")]
pub enum Priority {
    /// No priority assigned.
    #[default]
    Unset,
    /// Needs immediate attention.
    Urgent,
    /// High priority.
    High,
    /// Medium priority.
    Medium,
    /// Low priority.
    Low,
}

/// Workflow status, stored as a single value. Any transition is permitted.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Display, EnumString, EnumIter, DeriveActiveEnum,
)]
#[strum(serialize_all = "kebab-case")]
#[sea_orm(rs_type = "String", db_type = "Text", rename_all = "kebab-case")]
pub enum Status {
    /// Captured but not yet triaged.
    #[default]
    Inbox,
    /// Deferred for later consideration.
    Backlog,
    /// Selected for future work.
    Planned,
    /// Work has started.
    InProgress,
    /// Waiting on a dependency.
    Blocked,
    /// Closed without completing the task.
    Cancel,
    /// Closed because another task covers the work.
    Duplicate,
    /// Completed.
    Done,
}

impl Status {
    pub(crate) const RESOLVED: [Self; 3] = [Self::Cancel, Self::Duplicate, Self::Done];

    /// Whether this status removes a task from the default unresolved list.
    pub fn is_resolved(self) -> bool {
        Self::RESOLVED.contains(&self)
    }
}

/// A local calendar day or a precise instant. Dates are not converted to midnight.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deadline {
    /// Due through the end of this date in the user's timezone.
    Date(NaiveDate),
    /// Due at this instant, normalized to UTC.
    At(DateTime<Utc>),
}

impl Deadline {
    /// Compare to the caller's clock; its timezone determines the local day.
    pub fn is_past_at<Tz: TimeZone>(self, now: DateTime<Tz>) -> bool {
        match self {
            Self::Date(day) => day < now.date_naive(),
            Self::At(instant) => instant < now,
        }
    }
}

/// A deadline did not specify a calendar day or a timestamp with an offset.
#[derive(Debug, thiserror::Error)]
#[error("expected YYYY-MM-DD or an RFC 3339 timestamp with a UTC offset")]
pub struct InvalidDeadline;

impl FromStr for Deadline {
    type Err = InvalidDeadline;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Ok(date) = s.parse::<NaiveDate>()
            && s.len() == 10
            && date.to_string() == s
        {
            return Ok(Self::Date(date));
        }
        DateTime::parse_from_rfc3339(s)
            .map(|datetime| Self::At(datetime.to_utc()))
            .map_err(|_| InvalidDeadline)
    }
}

impl fmt::Display for Deadline {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Date(date) => date.fmt(f),
            Self::At(instant) => f.write_str(&instant.to_rfc3339_opts(SecondsFormat::AutoSi, true)),
        }
    }
}

/// Persisted task returned by the store.
#[derive(Debug, PartialEq, Eq)]
pub struct Task {
    /// Database-assigned stable identifier.
    pub id: i64,
    /// Nonblank task title.
    pub title: String,
    /// Optional free-form notes.
    pub description: Option<String>,
    /// Assigned priority or `Unset`.
    pub priority: Priority,
    /// Current workflow status.
    pub status: Status,
    /// Optional deadline, preserving date-only precision.
    pub due: Option<Deadline>,
}

/// Input for creating a task. Use [`NewTask::new`] for title-only capture.
#[derive(Debug)]
pub struct NewTask {
    /// Required nonblank title.
    pub title: String,
    /// Optional free-form notes.
    pub description: Option<String>,
    /// Defaults to `Unset`.
    pub priority: Priority,
    /// Defaults to `Inbox`.
    pub status: Status,
    /// Optional calendar day or instant.
    pub due: Option<Deadline>,
}

impl NewTask {
    /// Create a task request with all fields except the title at their defaults.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: None,
            priority: Priority::default(),
            status: Status::default(),
            due: None,
        }
    }
}

/// Partial update. An absent field leaves the stored value unchanged.
#[derive(Debug, Default)]
pub struct TaskPatch {
    /// Replacement nonblank title.
    pub title: Option<String>,
    /// Replace notes, or clear with `Some(None)`.
    pub description: Option<Option<String>>,
    /// Replacement priority (`Unset` removes an assignment).
    pub priority: Option<Priority>,
    /// Replacement status.
    pub status: Option<Status>,
    /// Replace a deadline, or clear with `Some(None)`.
    pub due: Option<Option<Deadline>>,
}

/// Select which tasks appear in a list.
#[derive(Clone, Copy, Debug, Default)]
pub enum ListFilter {
    /// Tasks not yet resolved.
    #[default]
    Unresolved,
    /// All resolved statuses.
    Resolved,
    /// A single exact status, resolved or not.
    Status(Status),
    /// No status filter.
    All,
}
