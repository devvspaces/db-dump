pub mod models;
pub mod queries;
pub mod schema;

use anyhow::Result;
use sqlx::sqlite::SqlitePoolOptions;
use sqlx::SqlitePool;
use std::path::PathBuf;

pub async fn init_db(db_path: Option<PathBuf>) -> Result<SqlitePool> {
    let path = db_path.unwrap_or_else(|| {
        let mut path = dirs::home_dir().expect("Failed to get home directory");
        path.push(".pg-backup-manager");
        std::fs::create_dir_all(&path).expect("Failed to create app directory");
        path.push("backup_manager.db");
        path
    });

    let db_url = format!("sqlite://{}?mode=rwc", path.display());

    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(&db_url)
        .await?;

    // Run migrations
    schema::run_migrations(&pool).await?;

    Ok(pool)
}
