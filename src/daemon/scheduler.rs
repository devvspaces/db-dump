use super::executor::BackupExecutor;
use crate::db::queries;
use crate::utils::cron::CronValidator;
use anyhow::Result;
use chrono::Utc;
use sqlx::SqlitePool;
use std::path::PathBuf;
use std::time::Duration;
use tokio::time;
use tracing::{error, info, warn};

pub struct DaemonScheduler {
    pool: SqlitePool,
    executor: BackupExecutor,
    tick_interval: Duration,
}

impl DaemonScheduler {
    pub fn new(pool: SqlitePool, backup_dir: Option<PathBuf>) -> Self {
        let executor = BackupExecutor::new(pool.clone(), backup_dir);

        Self {
            pool,
            executor,
            tick_interval: Duration::from_secs(60), // Check every 60 seconds
        }
    }

    /// Starts the daemon scheduler loop
    pub async fn run(&self) -> Result<()> {
        info!("Starting PG Backup Manager daemon");
        info!("Checking for scheduled backups every {:?}", self.tick_interval);

        let mut interval = time::interval(self.tick_interval);

        loop {
            interval.tick().await;

            if let Err(e) = self.check_and_execute_jobs().await {
                error!("Error checking/executing jobs: {}", e);
            }
        }
    }

    /// Checks for due jobs and executes them
    async fn check_and_execute_jobs(&self) -> Result<()> {
        let now = Utc::now();

        // Get all active schedules
        let schedules = queries::get_active_schedules(&self.pool).await?;

        if schedules.is_empty() {
            return Ok(());
        }

        info!("Checking {} active schedule(s)", schedules.len());

        for schedule in schedules {
            // Check if this schedule is due
            match CronValidator::matches(&schedule.cron_expr, now) {
                Ok(true) => {
                    info!(
                        "Schedule {} is due (cron: {}), executing backup",
                        schedule.id, schedule.cron_expr
                    );

                    // Execute backup in a separate task to allow concurrent backups
                    let executor = self.executor.clone();
                    let schedule_clone = schedule.clone();

                    tokio::spawn(async move {
                        if let Err(e) = executor.execute_backup(&schedule_clone).await {
                            error!("Backup execution failed for schedule {}: {}", schedule_clone.id, e);
                        }
                    });
                }
                Ok(false) => {
                    // Not due yet
                }
                Err(e) => {
                    warn!(
                        "Invalid cron expression for schedule {}: {}",
                        schedule.id, e
                    );
                }
            }
        }

        Ok(())
    }
}

