//! Task semantics shared by CLI and future transports.

use chrono::DateTime;
use madpie_core::{Deadline, NewTask, Priority, Status, TaskError, TaskPatch, TaskStore};

#[test]
fn overdue_uses_local_day_for_dates_and_absolute_time_for_instants()
-> Result<(), Box<dyn std::error::Error>> {
    let date: Deadline = "2028-02-29".parse()?;
    let instant: Deadline = "2028-02-29T23:00:00-05:00".parse()?;
    let now = DateTime::parse_from_rfc3339("2028-02-29T23:30:00-05:00")?;
    assert!(!date.is_past_at(now));
    assert!(date.is_past_at(now.to_utc()));
    assert!(instant.is_past_at(now));
    assert!(!instant.is_past_at(DateTime::parse_from_rfc3339("2028-03-01T04:00:00Z")?));
    Ok(())
}

#[tokio::test]
async fn store_returns_typed_failures_and_handles_concurrent_first_open()
-> Result<(), Box<dyn std::error::Error>> {
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("new directory/tasks #%25.sqlite3");
    let (a, b) = tokio::try_join!(TaskStore::open(&path), TaskStore::open(&path))?;
    assert!(path.is_file());
    assert!(matches!(
        a.add(NewTask::new("\t ")).await,
        Err(TaskError::BlankTitle)
    ));
    let task = a.add(NewTask::new("First task")).await?;
    assert_eq!(task.priority, Priority::Unset);
    assert_eq!(task.status, Status::Inbox);
    assert_eq!(task.due, None);
    assert_eq!(task.description, None);
    assert_eq!(b.edit(task.id, TaskPatch::default()).await?, task);
    assert!(matches!(b.get(42).await, Err(TaskError::NotFound(42))));
    Ok(())
}
