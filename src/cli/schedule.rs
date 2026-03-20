use crate::db::models::{CompressionType, Schedule};
use crate::db::queries;
use crate::utils::cron::CronValidator;
use anyhow::{Context, Result};
use dialoguer::{Input, Select};
use sqlx::SqlitePool;
use tabled::{settings::Style, Table, Tabled};

#[derive(Tabled)]
struct ScheduleDisplay {
    #[tabled(rename = "Target")]
    target_alias: String,
    #[tabled(rename = "Cron Expression")]
    cron_expr: String,
    #[tabled(rename = "Description")]
    description: String,
    #[tabled(rename = "Retention (days)")]
    retention_days: String,
    #[tabled(rename = "Compression")]
    compression: String,
    #[tabled(rename = "SSL")]
    require_ssl: String,
    #[tabled(rename = "Status")]
    status: String,
}

pub async fn create_schedule(
    pool: &SqlitePool,
    alias: &str,
    cron: Option<String>,
    retention: Option<i32>,
    compression: Option<String>,
    require_ssl: Option<bool>,
) -> Result<()> {
    // Verify target exists
    let target = queries::get_target_by_alias(pool, alias)
        .await?
        .context(format!("Target '{}' not found", alias))?;

    // Get cron expression
    let cron_expr = match cron {
        Some(c) => c,
        None => {
            println!("\nCommon cron expressions:");
            println!("  Every hour:        0 * * * *");
            println!("  Daily at midnight: 0 0 * * *");
            println!("  Daily at 2am:      0 2 * * *");
            println!("  Every 6 hours:     0 */6 * * *");
            println!("  Weekly (Sunday):   0 0 * * 0");
            println!();

            loop {
                let expr: String = Input::new()
                    .with_prompt("Cron expression")
                    .interact_text()?;

                match CronValidator::validate(&expr) {
                    Ok(_) => {
                        if let Ok(desc) = CronValidator::describe(&expr) {
                            println!("  → Schedule: {}", desc);
                        }
                        break expr;
                    }
                    Err(e) => {
                        println!("Invalid cron expression: {}", e);
                        println!("Please try again.");
                    }
                }
            }
        }
    };

    // Validate cron expression
    CronValidator::validate(&cron_expr)?;

    // Get retention days
    let retention_days = match retention {
        Some(r) => r,
        None => {
            let input: String = Input::new()
                .with_prompt("Retention period (days)")
                .with_initial_text("14")
                .interact_text()?;
            input.parse().context("Invalid retention days")?
        }
    };

    // Get compression type
    let compression_type = match compression {
        Some(c) => CompressionType::from_str(&c),
        None => {
            let options = vec!["gzip (recommended)", "bzip2 (better compression)", "none"];
            let selection = Select::new()
                .with_prompt("Compression method")
                .items(&options)
                .default(0)
                .interact()?;

            match selection {
                0 => CompressionType::Gzip,
                1 => CompressionType::Bzip2,
                2 => CompressionType::None,
                _ => CompressionType::Gzip,
            }
        }
    };

    // Get SSL requirement
    let ssl_required = match require_ssl {
        Some(ssl) => ssl,
        None => {
            use dialoguer::Confirm;
            Confirm::new()
                .with_prompt("Require SSL/TLS for database connection?")
                .default(false)
                .interact()?
        }
    };

    // Create schedule
    let schedule = Schedule::new(
        target.id,
        cron_expr.clone(),
        retention_days,
        compression_type.as_str().to_string(),
        ssl_required,
    );

    // Save to database
    queries::insert_schedule(pool, &schedule).await?;

    println!("✓ Schedule created successfully for target '{}'", alias);
    println!("  SSL Required: {}", if ssl_required { "Yes" } else { "No" });

    if let Ok(desc) = CronValidator::describe(&cron_expr) {
        println!("  Schedule: {}", desc);
    }

    if let Ok(next) = CronValidator::next_run(&cron_expr) {
        println!("  Next run: {}", next.format("%Y-%m-%d %H:%M:%S %Z"));
    }

    Ok(())
}

pub async fn list_schedules(pool: &SqlitePool, alias: Option<String>) -> Result<()> {
    let schedules = match alias {
        Some(ref a) => queries::get_schedules_by_target_alias(pool, a).await?,
        None => queries::get_all_schedules(pool).await?,
    };

    if schedules.is_empty() {
        if let Some(a) = alias {
            println!("No schedules found for target '{}'.", a);
        } else {
            println!("No schedules configured yet.");
            println!("Use 'pg-backup-manager schedule create <alias>' to create one.");
        }
        return Ok(());
    }

    // Build display with target information
    let mut display_schedules = Vec::new();

    for schedule in schedules {
        let target = queries::get_target_by_id(pool, &schedule.target_id)
            .await?
            .context("Target not found")?;

        let description = CronValidator::describe(&schedule.cron_expr)
            .unwrap_or_else(|_| "Invalid cron".to_string());

        let status = if schedule.is_active {
            "Active".to_string()
        } else {
            "Paused".to_string()
        };

        display_schedules.push(ScheduleDisplay {
            target_alias: target.alias,
            cron_expr: schedule.cron_expr,
            description,
            retention_days: schedule.retention_days.to_string(),
            compression: schedule.compression,
            require_ssl: if schedule.require_ssl { "Yes" } else { "No" }.to_string(),
            status,
        });
    }

    let table = Table::new(display_schedules)
        .with(Style::rounded())
        .to_string();
    println!("\n{}\n", table);

    Ok(())
}

pub async fn pause_schedule(pool: &SqlitePool, alias: &str, unpause: bool) -> Result<()> {
    // Verify target exists
    queries::get_target_by_alias(pool, alias)
        .await?
        .context(format!("Target '{}' not found", alias))?;

    // Toggle schedule status
    let active = unpause;
    queries::toggle_schedule_active(pool, alias, active).await?;

    if unpause {
        println!("✓ Schedule for '{}' resumed", alias);
    } else {
        println!("✓ Schedule for '{}' paused", alias);
    }

    Ok(())
}
