use super::models::{BackupStatus, Log, Schedule, Target};
use anyhow::Result;
use sqlx::SqlitePool;

// ========== Target Queries ==========

pub async fn insert_target(pool: &SqlitePool, target: &Target) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO targets (id, alias, host, port, username, password, db_name, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
    )
    .bind(&target.id)
    .bind(&target.alias)
    .bind(&target.host)
    .bind(target.port)
    .bind(&target.username)
    .bind(&target.password)
    .bind(&target.db_name)
    .bind(&target.created_at)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_all_targets(pool: &SqlitePool) -> Result<Vec<Target>> {
    let targets = sqlx::query_as::<_, Target>("SELECT * FROM targets ORDER BY created_at DESC")
        .fetch_all(pool)
        .await?;

    Ok(targets)
}

pub async fn get_target_by_alias(pool: &SqlitePool, alias: &str) -> Result<Option<Target>> {
    let target = sqlx::query_as::<_, Target>("SELECT * FROM targets WHERE alias = ?1")
        .bind(alias)
        .fetch_optional(pool)
        .await?;

    Ok(target)
}

pub async fn get_target_by_id(pool: &SqlitePool, id: &str) -> Result<Option<Target>> {
    let target = sqlx::query_as::<_, Target>("SELECT * FROM targets WHERE id = ?1")
        .bind(id)
        .fetch_optional(pool)
        .await?;

    Ok(target)
}

pub async fn delete_target(pool: &SqlitePool, alias: &str) -> Result<()> {
    sqlx::query("DELETE FROM targets WHERE alias = ?1")
        .bind(alias)
        .execute(pool)
        .await?;

    Ok(())
}

// ========== Schedule Queries ==========

pub async fn insert_schedule(pool: &SqlitePool, schedule: &Schedule) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO schedules (id, target_id, cron_expr, retention_days, is_active, compression, require_ssl, created_at)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
    )
    .bind(&schedule.id)
    .bind(&schedule.target_id)
    .bind(&schedule.cron_expr)
    .bind(schedule.retention_days)
    .bind(schedule.is_active)
    .bind(&schedule.compression)
    .bind(schedule.require_ssl)
    .bind(&schedule.created_at)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_all_schedules(pool: &SqlitePool) -> Result<Vec<Schedule>> {
    let schedules = sqlx::query_as::<_, Schedule>(
        "SELECT * FROM schedules ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(schedules)
}

pub async fn get_schedules_by_target_alias(
    pool: &SqlitePool,
    alias: &str,
) -> Result<Vec<Schedule>> {
    let schedules = sqlx::query_as::<_, Schedule>(
        r#"
        SELECT s.* FROM schedules s
        INNER JOIN targets t ON s.target_id = t.id
        WHERE t.alias = ?1
        ORDER BY s.created_at DESC
        "#,
    )
    .bind(alias)
    .fetch_all(pool)
    .await?;

    Ok(schedules)
}

pub async fn get_active_schedules(pool: &SqlitePool) -> Result<Vec<Schedule>> {
    let schedules = sqlx::query_as::<_, Schedule>(
        "SELECT * FROM schedules WHERE is_active = 1 ORDER BY created_at DESC",
    )
    .fetch_all(pool)
    .await?;

    Ok(schedules)
}

pub async fn toggle_schedule_active(pool: &SqlitePool, alias: &str, active: bool) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE schedules
        SET is_active = ?1
        WHERE target_id IN (SELECT id FROM targets WHERE alias = ?2)
        "#,
    )
    .bind(active)
    .bind(alias)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_schedule_by_id(pool: &SqlitePool, id: &str) -> Result<Option<Schedule>> {
    let schedule = sqlx::query_as::<_, Schedule>("SELECT * FROM schedules WHERE id = ?1")
        .bind(id)
        .fetch_optional(pool)
        .await?;

    Ok(schedule)
}

// ========== Log Queries ==========

pub async fn insert_log(pool: &SqlitePool, log: &Log) -> Result<()> {
    sqlx::query(
        r#"
        INSERT INTO logs (id, schedule_id, status, file_path, file_size_mb, executed_at, completed_at, error_message)
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        "#,
    )
    .bind(&log.id)
    .bind(&log.schedule_id)
    .bind(&log.status)
    .bind(&log.file_path)
    .bind(log.file_size_mb)
    .bind(&log.executed_at)
    .bind(&log.completed_at)
    .bind(&log.error_message)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_log_success(
    pool: &SqlitePool,
    log_id: &str,
    file_path: String,
    file_size_mb: f64,
) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE logs
        SET status = ?1, file_path = ?2, file_size_mb = ?3, completed_at = datetime('now')
        WHERE id = ?4
        "#,
    )
    .bind(BackupStatus::Success.as_str())
    .bind(file_path)
    .bind(file_size_mb)
    .bind(log_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn update_log_failed(pool: &SqlitePool, log_id: &str, error_message: String) -> Result<()> {
    sqlx::query(
        r#"
        UPDATE logs
        SET status = ?1, error_message = ?2, completed_at = datetime('now')
        WHERE id = ?3
        "#,
    )
    .bind(BackupStatus::Failed.as_str())
    .bind(error_message)
    .bind(log_id)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_logs_by_alias(pool: &SqlitePool, alias: &str, limit: i32) -> Result<Vec<Log>> {
    let logs = sqlx::query_as::<_, Log>(
        r#"
        SELECT l.* FROM logs l
        INNER JOIN schedules s ON l.schedule_id = s.id
        INNER JOIN targets t ON s.target_id = t.id
        WHERE t.alias = ?1
        ORDER BY l.executed_at DESC
        LIMIT ?2
        "#,
    )
    .bind(alias)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(logs)
}

pub async fn get_all_logs(pool: &SqlitePool, limit: i32) -> Result<Vec<Log>> {
    let logs = sqlx::query_as::<_, Log>(
        "SELECT * FROM logs ORDER BY executed_at DESC LIMIT ?1",
    )
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(logs)
}
