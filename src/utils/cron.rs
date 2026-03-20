use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use cron::Schedule;
use std::str::FromStr;

pub struct CronValidator;

impl CronValidator {
    /// Validates a cron expression
    pub fn validate(expr: &str) -> Result<()> {
        Schedule::from_str(expr)
            .context("Invalid cron expression")?;
        Ok(())
    }

    /// Checks if a cron expression matches the current time
    pub fn matches(expr: &str, now: DateTime<Utc>) -> Result<bool> {
        let schedule = Schedule::from_str(expr)
            .context("Invalid cron expression")?;

        // Get the next scheduled time before 'now'
        // If it's within the last minute, consider it a match
        if let Some(next) = schedule.after(&now).next() {
            let diff = (next.timestamp() - now.timestamp()).abs();
            return Ok(diff < 60); // Within 60 seconds
        }

        // Check if we're at a scheduled time by looking at the upcoming event
        if let Some(upcoming) = schedule.upcoming(Utc).next() {
            let diff = (upcoming.timestamp() - now.timestamp()).abs();
            return Ok(diff < 60);
        }

        Ok(false)
    }

    /// Gets the next scheduled run time
    pub fn next_run(expr: &str) -> Result<DateTime<Utc>> {
        let schedule = Schedule::from_str(expr)
            .context("Invalid cron expression")?;

        schedule
            .upcoming(Utc)
            .next()
            .context("Failed to calculate next run time")
    }

    /// Provides human-readable description of cron schedule
    pub fn describe(expr: &str) -> Result<String> {
        let schedule = Schedule::from_str(expr)
            .context("Invalid cron expression")?;

        let next = schedule.upcoming(Utc).next()
            .context("Failed to calculate next run")?;

        let parts: Vec<&str> = expr.split_whitespace().collect();
        if parts.len() != 5 {
            return Ok(format!("Custom schedule (next run: {})", next.format("%Y-%m-%d %H:%M:%S UTC")));
        }

        let description = match (parts[0], parts[1], parts[2], parts[3], parts[4]) {
            ("0", "0", "*", "*", "*") => "Daily at midnight",
            ("*/15", "*", "*", "*", "*") => "Every 15 minutes",
            ("*/30", "*", "*", "*", "*") => "Every 30 minutes",
            ("0", "*", "*", "*", "*") => "Every hour",
            ("0", "0", "*", "*", "0") => "Weekly on Sunday at midnight",
            ("0", "0", "1", "*", "*") => "Monthly on the 1st at midnight",
            ("0", hour, "*", "*", "*") => return Ok(format!("Daily at {}:00", hour)),
            _ => return Ok(format!("Custom: {} (next run: {})", expr, next.format("%Y-%m-%d %H:%M:%S UTC"))),
        };

        Ok(description.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_valid_cron() {
        assert!(CronValidator::validate("0 0 * * *").is_ok());
        assert!(CronValidator::validate("*/15 * * * *").is_ok());
        assert!(CronValidator::validate("0 14 * * *").is_ok());
    }

    #[test]
    fn test_validate_invalid_cron() {
        assert!(CronValidator::validate("invalid").is_err());
        assert!(CronValidator::validate("60 * * * *").is_err());
    }

    #[test]
    fn test_next_run() {
        let expr = "0 0 * * *";
        let next = CronValidator::next_run(expr).unwrap();
        assert!(next > Utc::now());
    }

    #[test]
    fn test_describe() {
        assert_eq!(CronValidator::describe("0 0 * * *").unwrap(), "Daily at midnight");
        assert_eq!(CronValidator::describe("*/15 * * * *").unwrap(), "Every 15 minutes");
    }
}
