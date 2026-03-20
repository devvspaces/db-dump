use crate::db::models::Target;
use crate::db::queries;
use crate::security::{encrypt_password, get_encryption_key};
use anyhow::{Context, Result};
use dialoguer::{Confirm, Input, Password};
use sqlx::SqlitePool;
use tabled::{settings::Style, Table, Tabled};

#[derive(Tabled)]
struct TargetDisplay {
    #[tabled(rename = "Alias")]
    alias: String,
    #[tabled(rename = "Host")]
    host: String,
    #[tabled(rename = "Port")]
    port: String,
    #[tabled(rename = "Database")]
    db_name: String,
    #[tabled(rename = "Username")]
    username: String,
}

pub async fn add_target(
    pool: &SqlitePool,
    alias: Option<String>,
    host: Option<String>,
    port: Option<i32>,
    username: Option<String>,
    password: Option<String>,
    db_name: Option<String>,
) -> Result<()> {
    // Collect required information (flags or interactive)
    let alias = match alias {
        Some(a) => a,
        None => Input::new()
            .with_prompt("Target alias (e.g., production_db)")
            .interact_text()?,
    };

    // Check if alias already exists
    if queries::get_target_by_alias(pool, &alias).await?.is_some() {
        anyhow::bail!("A target with alias '{}' already exists", alias);
    }

    let host = match host {
        Some(h) => h,
        None => Input::new()
            .with_prompt("Host")
            .with_initial_text("localhost")
            .interact_text()?,
    };

    let port = match port {
        Some(p) => p,
        None => {
            let input: String = Input::new()
                .with_prompt("Port")
                .with_initial_text("5432")
                .interact_text()?;
            input.parse().context("Invalid port number")?
        }
    };

    let username = match username {
        Some(u) => u,
        None => Input::new()
            .with_prompt("Username")
            .interact_text()?,
    };

    let password = match password {
        Some(p) => p,
        None => Password::new()
            .with_prompt("Password")
            .with_confirmation("Confirm password", "Passwords do not match")
            .interact()?,
    };

    let db_name = match db_name {
        Some(d) => d,
        None => Input::new()
            .with_prompt("Database name")
            .interact_text()?,
    };

    // Encrypt password
    let key = get_encryption_key()?;
    let encrypted_password = encrypt_password(&password, &key)?;

    // Create target
    let target = Target::new(alias.clone(), host, port, username, encrypted_password, db_name);

    // Save to database
    queries::insert_target(pool, &target).await?;

    println!("✓ Target '{}' added successfully", alias);

    Ok(())
}

pub async fn list_targets(pool: &SqlitePool) -> Result<()> {
    let targets = queries::get_all_targets(pool).await?;

    if targets.is_empty() {
        println!("No targets registered yet.");
        println!("Use 'pg-backup-manager target add' to add your first target.");
        return Ok(());
    }

    let display_targets: Vec<TargetDisplay> = targets
        .into_iter()
        .map(|t| TargetDisplay {
            alias: t.alias,
            host: t.host,
            port: t.port.to_string(),
            db_name: t.db_name,
            username: t.username,
        })
        .collect();

    let table = Table::new(display_targets).with(Style::rounded()).to_string();
    println!("\n{}\n", table);

    Ok(())
}

pub async fn remove_target(pool: &SqlitePool, alias: &str, force: bool) -> Result<()> {
    // Check if target exists
    let target = queries::get_target_by_alias(pool, alias)
        .await?
        .context("Target not found")?;

    // Check for associated schedules
    let schedules = queries::get_schedules_by_target_alias(pool, alias).await?;

    if !schedules.is_empty() && !force {
        println!(
            "⚠ Warning: This target has {} active schedule(s).",
            schedules.len()
        );
        println!("All associated schedules and logs will be deleted.");

        let confirmed = Confirm::new()
            .with_prompt("Are you sure you want to continue?")
            .default(false)
            .interact()?;

        if !confirmed {
            println!("Operation cancelled.");
            return Ok(());
        }
    }

    // Delete target (cascade will handle schedules and logs)
    queries::delete_target(pool, alias).await?;

    println!("✓ Target '{}' removed successfully", target.alias);

    Ok(())
}
