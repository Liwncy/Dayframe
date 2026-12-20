use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use directories::ProjectDirs;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_subscriber::EnvFilter;

/// Keeps the asynchronous log writer alive for the lifetime of the process.
pub struct LoggingGuard {
    _worker_guard: WorkerGuard,
}

/// Initializes file logging for the desktop application.
///
/// The log directory is located below the platform-specific local application
/// data directory. `RUST_LOG` can be used to override the default filter.
pub fn initialize() -> Result<LoggingGuard> {
    let log_directory = ProjectDirs::from("com", "Dayframe", "Dayframe")
        .map(|project_dirs| project_dirs.data_local_dir().join("logs"))
        .unwrap_or_else(|| PathBuf::from("logs"));

    fs::create_dir_all(&log_directory)
        .with_context(|| format!("create log directory {}", log_directory.display()))?;

    let file_appender = tracing_appender::rolling::daily(&log_directory, "dayframe.log");
    let (writer, worker_guard) = tracing_appender::non_blocking(file_appender);
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("dayframe=info,wgpu=warn,eframe=warn"));

    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .with_target(true)
        .with_writer(writer)
        .try_init()
        .map_err(|error| anyhow::anyhow!("install tracing subscriber: {error}"))?;

    Ok(LoggingGuard {
        _worker_guard: worker_guard,
    })
}
