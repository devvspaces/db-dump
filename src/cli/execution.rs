use crate::daemon::{BackupExecutor, DaemonScheduler};
use crate::db::queries;
use anyhow::{Context, Result};
use sqlx::SqlitePool;
use std::path::PathBuf;
use tabled::{settings::Style, Table, Tabled};
use tracing::info;

#[derive(Tabled)]
struct LogDisplay {
    #[tabled(rename = "Time")]
    executed_at: String,
    #[tabled(rename = "Status")]
    status: String,
    #[tabled(rename = "File Size (MB)")]
    file_size: String,
    #[tabled(rename = "Duration")]
    duration: String,
    #[tabled(rename = "Error")]
    error: String,
}

pub async fn run_immediate_backup(
    pool: &SqlitePool,
    alias: &str,
    backup_dir: Option<PathBuf>,
) -> Result<()> {
    info!("Running immediate backup for '{}'", alias);

    // Get target
    let _target = queries::get_target_by_alias(pool, alias)
        .await?
        .context(format!("Target '{}' not found", alias))?;

    // Get schedules for this target
    let schedules = queries::get_schedules_by_target_alias(pool, alias).await?;

    if schedules.is_empty() {
        anyhow::bail!("No schedule configured for target '{}'. Create one first with 'schedule create'.", alias);
    }

    // Use the first schedule's settings
    let schedule = &schedules[0];

    println!("Starting backup for '{}'...", alias);

    // Execute backup
    let executor = BackupExecutor::new(pool.clone(), backup_dir);
    executor.execute_backup(schedule).await?;

    println!("✓ Backup completed successfully");

    // Show latest log
    let logs = queries::get_logs_by_alias(pool, alias, 1).await?;
    if let Some(log) = logs.first() {
        if let Some(path) = &log.file_path {
            println!("  File: {}", path);
        }
        if let Some(size) = log.file_size_mb {
            println!("  Size: {:.2} MB", size);
        }
    }

    Ok(())
}

pub async fn show_logs(pool: &SqlitePool, alias: Option<String>, limit: i32) -> Result<()> {
    let logs = match alias {
        Some(ref a) => queries::get_logs_by_alias(pool, a, limit).await?,
        None => queries::get_all_logs(pool, limit).await?,
    };

    if logs.is_empty() {
        if let Some(a) = alias {
            println!("No logs found for target '{}'.", a);
        } else {
            println!("No backup logs yet.");
        }
        return Ok(());
    }

    let display_logs: Vec<LogDisplay> = logs
        .into_iter()
        .map(|log| {
            let executed_at = log
                .executed_at
                .split('T')
                .next()
                .unwrap_or(&log.executed_at)
                .to_string()
                + " "
                + log
                    .executed_at
                    .split('T')
                    .nth(1)
                    .and_then(|t| t.split('.').next())
                    .unwrap_or("");

            let file_size = log
                .file_size_mb
                .map(|s| format!("{:.2}", s))
                .unwrap_or_else(|| "-".to_string());

            let duration = if let Some(_completed) = &log.completed_at {
                // Calculate duration
                "-"
            } else {
                "-"
            }
            .to_string();

            let error = log
                .error_message
                .clone()
                .unwrap_or_else(|| "-".to_string());

            let status_display = match log.status.as_str() {
                "SUCCESS" => "✓ Success".to_string(),
                "FAILED" => "✗ Failed".to_string(),
                "IN_PROGRESS" => "⋯ In Progress".to_string(),
                _ => log.status.clone(),
            };

            LogDisplay {
                executed_at,
                status: status_display,
                file_size,
                duration,
                error: if error.len() > 50 {
                    error.chars().take(47).collect::<String>() + "..."
                } else {
                    error
                },
            }
        })
        .collect();

    let table = Table::new(display_logs).with(Style::rounded()).to_string();
    println!("\n{}\n", table);

    Ok(())
}

pub async fn run_daemon(pool: &SqlitePool, backup_dir: Option<PathBuf>) -> Result<()> {
    println!("Starting PG Backup Manager daemon...");
    println!("Press Ctrl+C to stop");

    let scheduler = DaemonScheduler::new(pool.clone(), backup_dir);
    scheduler.run().await?;

    Ok(())
}
