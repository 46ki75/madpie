use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub(super) struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager.get_connection().execute_unprepared(
            "CREATE TABLE tasks (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                title TEXT NOT NULL CHECK (length(trim(title)) > 0),
                description TEXT,
                priority TEXT NOT NULL DEFAULT 'unset'
                    CHECK (priority IN ('unset','urgent','high','medium','low')),
                status TEXT NOT NULL DEFAULT 'inbox'
                    CHECK (status IN ('inbox','backlog','planned','in-progress','blocked','cancel','duplicate','done')),
                due_date DATE,
                due_at DATETIME,
                CHECK (due_date IS NULL OR due_at IS NULL)
            )"
        ).await?;
        Ok(())
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .get_connection()
            .execute_unprepared("DROP TABLE tasks")
            .await?;
        Ok(())
    }
}
