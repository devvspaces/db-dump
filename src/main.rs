mod cli;
mod daemon;
mod db;
mod security;
mod utils;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;
use tracing_subscriber::{EnvFilter, FmtSubscriber};

#[derive(Parser)]
#[command(name = "pg-backup-manager")]
#[command(about = "PostgreSQL Backup Manager - Automated backup tool for remote databases", long_about = None)]
#[command(version)]
struct Cli {
    /// Database file path (optional, defaults to ~/.pg-backup-manager/backup_manager.db)
    #[arg(long, global = true)]
    db_path: Option<PathBuf>,

    /// Backup directory (optional, defaults to ~/.pg-backup-manager/backups)
    #[arg(long, global = true)]
    backup_dir: Option<PathBuf>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Manage database targets
    Target {
        #[command(subcommand)]
        action: TargetAction,
    },
    /// Manage backup schedules
    Schedule {
        #[command(subcommand)]
        action: ScheduleAction,
    },
    /// Run an immediate backup
    Run {
        /// Target alias
        alias: String,
    },
    /// View backup logs
    Logs {
        /// Target alias (optional, shows all if not specified)
        alias: Option<String>,

        /// Number of logs to show
        #[arg(short, long, default_value = "10")]
        limit: i32,
    },
    /// Daemon management
    Daemon {
        #[command(subcommand)]
        action: DaemonAction,
    },
}

#[derive(Subcommand)]
enum TargetAction {
    /// Add a new database target
    Add {
        /// Target alias
        #[arg(long)]
        alias: Option<String>,

        /// Host address
        #[arg(long)]
        host: Option<String>,

        /// Port number
        #[arg(long)]
        port: Option<i32>,

        /// Database username
        #[arg(long)]
        username: Option<String>,

        /// Database password
        #[arg(long)]
        password: Option<String>,

        /// Database name
        #[arg(long)]
        db_name: Option<String>,
    },
    /// List all targets
    List,
    /// Remove a target
    Remove {
        /// Target alias
        alias: String,

        /// Force removal without confirmation
        #[arg(short, long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum ScheduleAction {
    /// Create a new backup schedule
    Create {
        /// Target alias
        alias: String,

        /// Cron expression
        #[arg(long)]
        cron: Option<String>,

        /// Retention period in days
        #[arg(long)]
        retention: Option<i32>,

        /// Compression type (gzip, bzip2, none)
        #[arg(long)]
        compression: Option<String>,

        /// Require SSL/TLS for database connection
        #[arg(long)]
        require_ssl: Option<bool>,
    },
    /// List all schedules
    List {
        /// Filter by target alias
        alias: Option<String>,
    },
    /// Pause a schedule
    Pause {
        /// Target alias
        alias: String,
    },
    /// Resume a paused schedule
    Resume {
        /// Target alias
        alias: String,
    },
}

#[derive(Subcommand)]
enum DaemonAction {
    /// Start the daemon
    Start,
    /// Generate and install launchd plist (macOS)
    Install,
    /// Uninstall launchd plist (macOS)
    Uninstall,
}

#[tokio::main]
async fn main() -> Result<()> {
    // Initialize logging
    let subscriber = FmtSubscriber::builder()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .finish();

    tracing::subscriber::set_global_default(subscriber)?;

    let cli = Cli::parse();

    // Initialize database
    let pool = db::init_db(cli.db_path.clone()).await?;

    match cli.command {
        Commands::Target { action } => match action {
            TargetAction::Add {
                alias,
                host,
                port,
                username,
                password,
                db_name,
            } => {
                cli::add_target(&pool, alias, host, port, username, password, db_name).await?;
            }
            TargetAction::List => {
                cli::list_targets(&pool).await?;
            }
            TargetAction::Remove { alias, force } => {
                cli::remove_target(&pool, &alias, force).await?;
            }
        },

        Commands::Schedule { action } => match action {
            ScheduleAction::Create {
                alias,
                cron,
                retention,
                compression,
                require_ssl,
            } => {
                cli::create_schedule(&pool, &alias, cron, retention, compression, require_ssl).await?;
            }
            ScheduleAction::List { alias } => {
                cli::list_schedules(&pool, alias).await?;
            }
            ScheduleAction::Pause { alias } => {
                cli::pause_schedule(&pool, &alias, false).await?;
            }
            ScheduleAction::Resume { alias } => {
                cli::pause_schedule(&pool, &alias, true).await?;
            }
        },

        Commands::Run { alias } => {
            cli::run_immediate_backup(&pool, &alias, cli.backup_dir).await?;
        }

        Commands::Logs { alias, limit } => {
            cli::show_logs(&pool, alias, limit).await?;
        }

        Commands::Daemon { action } => match action {
            DaemonAction::Start => {
                cli::run_daemon(&pool, cli.backup_dir).await?;
            }
            DaemonAction::Install => {
                install_launchd(&cli.db_path, &cli.backup_dir)?;
            }
            DaemonAction::Uninstall => {
                uninstall_launchd()?;
            }
        },
    }

    Ok(())
}

fn install_launchd(db_path: &Option<PathBuf>, backup_dir: &Option<PathBuf>) -> Result<()> {
    let home = dirs::home_dir().expect("Failed to get home directory");
    let plist_path = home.join("Library/LaunchAgents/com.pg-backup-manager.plist");

    // Get the current binary path
    let binary_path = std::env::current_exe()?;

    // Build command with optional arguments
    let mut program_arguments = vec![
        binary_path.to_str().unwrap().to_string(),
        "daemon".to_string(),
        "start".to_string(),
    ];

    if let Some(db) = db_path {
        program_arguments.push("--db-path".to_string());
        program_arguments.push(db.to_str().unwrap().to_string());
    }

    if let Some(backup) = backup_dir {
        program_arguments.push("--backup-dir".to_string());
        program_arguments.push(backup.to_str().unwrap().to_string());
    }

    let plist_content = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>com.pg-backup-manager</string>
    <key>ProgramArguments</key>
    <array>
{}
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>KeepAlive</key>
    <true/>
    <key>StandardOutPath</key>
    <string>{}/Library/Logs/pg-backup-manager.log</string>
    <key>StandardErrorPath</key>
    <string>{}/Library/Logs/pg-backup-manager.err</string>
</dict>
</plist>"#,
        program_arguments
            .iter()
            .map(|arg| format!("        <string>{}</string>", arg))
            .collect::<Vec<_>>()
            .join("\n"),
        home.display(),
        home.display()
    );

    // Ensure LaunchAgents directory exists
    std::fs::create_dir_all(plist_path.parent().unwrap())?;

    // Write plist file
    std::fs::write(&plist_path, plist_content)?;

    println!("✓ Launchd plist installed at: {}", plist_path.display());
    println!("\nTo start the daemon now, run:");
    println!("  launchctl load {}", plist_path.display());
    println!("\nTo stop the daemon, run:");
    println!("  launchctl unload {}", plist_path.display());

    Ok(())
}

fn uninstall_launchd() -> Result<()> {
    let home = dirs::home_dir().expect("Failed to get home directory");
    let plist_path = home.join("Library/LaunchAgents/com.pg-backup-manager.plist");

    if plist_path.exists() {
        // Try to unload first (will fail if not loaded, which is fine)
        let _ = std::process::Command::new("launchctl")
            .arg("unload")
            .arg(&plist_path)
            .output();

        std::fs::remove_file(&plist_path)?;
        println!("✓ Launchd plist removed");
    } else {
        println!("No launchd plist found to remove");
    }

    Ok(())
}
