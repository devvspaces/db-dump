use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Target {
    pub id: String,
    pub alias: String,
    pub host: String,
    pub port: i32,
    pub username: String,
    pub password: String, // Encrypted
    pub db_name: String,
    pub created_at: String,
}

impl Target {
    pub fn new(
        alias: String,
        host: String,
        port: i32,
        username: String,
        password: String,
        db_name: String,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            alias,
            host,
            port,
            username,
            password,
            db_name,
            created_at: Utc::now().to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Schedule {
    pub id: String,
    pub target_id: String,
    pub cron_expr: String,
    pub retention_days: i32,
    pub is_active: bool,
    pub compression: String,
    pub require_ssl: bool,
    pub created_at: String,
}

impl Schedule {
    pub fn new(
        target_id: String,
        cron_expr: String,
        retention_days: i32,
        compression: String,
        require_ssl: bool,
    ) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            target_id,
            cron_expr,
            retention_days,
            is_active: true,
            compression,
            require_ssl,
            created_at: Utc::now().to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum BackupStatus {
    InProgress,
    Success,
    Failed,
}

impl BackupStatus {
    pub fn as_str(&self) -> &str {
        match self {
            BackupStatus::InProgress => "IN_PROGRESS",
            BackupStatus::Success => "SUCCESS",
            BackupStatus::Failed => "FAILED",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "IN_PROGRESS" => BackupStatus::InProgress,
            "SUCCESS" => BackupStatus::Success,
            "FAILED" => BackupStatus::Failed,
            _ => BackupStatus::Failed,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Log {
    pub id: String,
    pub schedule_id: String,
    pub status: String,
    pub file_path: Option<String>,
    pub file_size_mb: Option<f64>,
    pub executed_at: String,
    pub completed_at: Option<String>,
    pub error_message: Option<String>,
}

impl Log {
    pub fn new(schedule_id: String) -> Self {
        Self {
            id: Uuid::new_v4().to_string(),
            schedule_id,
            status: BackupStatus::InProgress.as_str().to_string(),
            file_path: None,
            file_size_mb: None,
            executed_at: Utc::now().to_rfc3339(),
            completed_at: None,
            error_message: None,
        }
    }

    pub fn status(&self) -> BackupStatus {
        BackupStatus::from_str(&self.status)
    }
}

#[derive(Debug, Clone)]
pub enum CompressionType {
    Gzip,
    Bzip2,
    None,
}

impl CompressionType {
    pub fn as_str(&self) -> &str {
        match self {
            CompressionType::Gzip => "gzip",
            CompressionType::Bzip2 => "bzip2",
            CompressionType::None => "none",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "gzip" | "gz" => CompressionType::Gzip,
            "bzip2" | "bz2" => CompressionType::Bzip2,
            "none" => CompressionType::None,
            _ => CompressionType::Gzip,
        }
    }

    pub fn extension(&self) -> &str {
        match self {
            CompressionType::Gzip => ".sql.gz",
            CompressionType::Bzip2 => ".sql.bz2",
            CompressionType::None => ".sql",
        }
    }
}
