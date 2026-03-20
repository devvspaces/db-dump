use anyhow::Result;
use sqlx::SqlitePool;

pub async fn run_migrations(pool: &SqlitePool) -> Result<()> {
    // Create targets table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS targets (
            id TEXT PRIMARY KEY NOT NULL,
            alias TEXT UNIQUE NOT NULL,
            host TEXT NOT NULL,
            port INTEGER NOT NULL DEFAULT 5432,
            username TEXT NOT NULL,
            password TEXT NOT NULL,
            db_name TEXT NOT NULL,
            created_at TEXT NOT NULL DEFAULT (datetime('now'))
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create schedules table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS schedules (
            id TEXT PRIMARY KEY NOT NULL,
            target_id TEXT NOT NULL,
            cron_expr TEXT NOT NULL,
            retention_days INTEGER NOT NULL DEFAULT 14,
            is_active INTEGER NOT NULL DEFAULT 1,
            compression TEXT NOT NULL DEFAULT 'gzip',
            require_ssl INTEGER NOT NULL DEFAULT 0,
            created_at TEXT NOT NULL DEFAULT (datetime('now')),
            FOREIGN KEY (target_id) REFERENCES targets(id) ON DELETE CASCADE
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create logs table
    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS logs (
            id TEXT PRIMARY KEY NOT NULL,
            schedule_id TEXT NOT NULL,
            status TEXT NOT NULL,
            file_path TEXT,
            file_size_mb REAL,
            executed_at TEXT NOT NULL DEFAULT (datetime('now')),
            completed_at TEXT,
            error_message TEXT,
            FOREIGN KEY (schedule_id) REFERENCES schedules(id) ON DELETE CASCADE
        )
        "#,
    )
    .execute(pool)
    .await?;

    // Create indices for better query performance
    sqlx::query("CREATE INDEX IF NOT EXISTS idx_schedules_target_id ON schedules(target_id)")
        .execute(pool)
        .await?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_schedules_is_active ON schedules(is_active)")
        .execute(pool)
        .await?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_logs_schedule_id ON logs(schedule_id)")
        .execute(pool)
        .await?;

    sqlx::query("CREATE INDEX IF NOT EXISTS idx_logs_executed_at ON logs(executed_at)")
        .execute(pool)
        .await?;

    Ok(())
}
