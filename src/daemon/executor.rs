use crate::db::models::{CompressionType, Log, Schedule, Target};
use crate::db::queries;
use crate::security::{decrypt_password, get_encryption_key};
use anyhow::{Context, Result};
use chrono::Utc;
use sqlx::SqlitePool;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use tokio::fs;
use tracing::{error, info, warn};

#[derive(Clone)]
pub struct BackupExecutor {
    pool: SqlitePool,
    backup_dir: PathBuf,
}

impl BackupExecutor {
    pub fn new(pool: SqlitePool, backup_dir: Option<PathBuf>) -> Self {
        let backup_dir = backup_dir.unwrap_or_else(|| {
            let mut path = dirs::home_dir().expect("Failed to get home directory");
            path.push(".pg-backup-manager");
            path.push("backups");
            path
        });

        Self { pool, backup_dir }
    }

    /// Executes a backup for a given schedule
    pub async fn execute_backup(&self, schedule: &Schedule) -> Result<()> {
        info!("Starting backup for schedule {}", schedule.id);

        // Get target details
        let target = queries::get_target_by_id(&self.pool, &schedule.target_id)
            .await?
            .context("Target not found")?;

        // Create log entry
        let log = Log::new(schedule.id.clone());
        queries::insert_log(&self.pool, &log).await?;

        // Execute backup
        match self.perform_backup(&target, schedule).await {
            Ok((file_path, file_size_mb)) => {
                info!("Backup completed successfully: {}", file_path);
                queries::update_log_success(&self.pool, &log.id, file_path, file_size_mb).await?;
            }
            Err(e) => {
                error!("Backup failed: {}", e);
                queries::update_log_failed(&self.pool, &log.id, e.to_string()).await?;
                return Err(e);
            }
        }

        // Prune old backups
        if let Err(e) = self.prune_old_backups(&target, schedule).await {
            warn!("Failed to prune old backups: {}", e);
        }

        Ok(())
    }

    /// Performs the actual backup using pg_dump
    async fn perform_backup(
        &self,
        target: &Target,
        schedule: &Schedule,
    ) -> Result<(String, f64)> {
        // Ensure backup directory exists
        fs::create_dir_all(&self.backup_dir).await?;

        // Create target-specific subdirectory
        let target_dir = self.backup_dir.join(&target.alias);
        fs::create_dir_all(&target_dir).await?;

        // Generate filename with timestamp
        let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
        let compression = CompressionType::from_str(&schedule.compression);
        let filename = format!("{}_{}{}", target.db_name, timestamp, compression.extension());
        let file_path = target_dir.join(&filename);

        // Decrypt password
        let key = get_encryption_key()?;
        let password = decrypt_password(&target.password, &key)?;

        // Build pg_dump command
        let mut cmd = Command::new("pg_dump");
        cmd.arg("-h").arg(&target.host)
            .arg("-p").arg(target.port.to_string())
            .arg("-U").arg(&target.username)
            .arg("-d").arg(&target.db_name)
            .arg("--no-password")
            .env("PGPASSWORD", password)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // Set SSL mode based on schedule configuration
        if schedule.require_ssl {
            cmd.env("PGSSLMODE", "require");
            info!("SSL required for connection");
        } else {
            cmd.env("PGSSLMODE", "prefer");
        }

        info!("Executing pg_dump for {}", target.alias);

        // Execute pg_dump
        let mut child = cmd.spawn()
            .context("Failed to spawn pg_dump process")?;

        // Get stdout and write to compressed file
        let stdout = child.stdout.take()
            .context("Failed to capture stdout")?;

        // Create compressed writer
        let mut writer = crate::utils::compression::CompressionHandler::create_pipe_writer(
            &file_path,
            &compression,
        )?;

        // Stream stdout to compressed file
        let mut reader = std::io::BufReader::new(stdout);
        std::io::copy(&mut reader, &mut writer)
            .context("Failed to write backup data")?;

        writer.flush()?;
        drop(writer);

        // Wait for process to complete
        let output = child.wait_with_output()
            .context("Failed to wait for pg_dump")?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("pg_dump failed: {}", stderr);
        }

        // Calculate file size
        let metadata = fs::metadata(&file_path).await?;
        let file_size_mb = metadata.len() as f64 / (1024.0 * 1024.0);

        Ok((file_path.display().to_string(), file_size_mb))
    }

    /// Prunes old backups based on retention policy
    async fn prune_old_backups(&self, target: &Target, schedule: &Schedule) -> Result<()> {
        let target_dir = self.backup_dir.join(&target.alias);

        if !target_dir.exists() {
            return Ok(());
        }

        let retention_seconds = schedule.retention_days as i64 * 24 * 3600;
        let cutoff_time = Utc::now().timestamp() - retention_seconds;

        let mut entries = fs::read_dir(&target_dir).await?;

        while let Some(entry) = entries.next_entry().await? {
            let path = entry.path();

            if path.is_file() {
                if let Ok(metadata) = fs::metadata(&path).await {
                    if let Ok(modified) = metadata.modified() {
                        let modified_timestamp = modified
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs() as i64;

                        if modified_timestamp < cutoff_time {
                            info!("Pruning old backup: {}", path.display());
                            if let Err(e) = fs::remove_file(&path).await {
                                warn!("Failed to remove old backup {}: {}", path.display(), e);
                            }
                        }
                    }
                }
            }
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_backup_directory_creation() {
        let temp_dir = std::env::temp_dir().join("pg-backup-test");
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        let executor = BackupExecutor::new(pool, Some(temp_dir.clone()));

        assert_eq!(executor.backup_dir, temp_dir);
    }
}
