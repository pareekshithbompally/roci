//! The tracing subscriber the apps install at launch: logs go to a file in the logs folder, never the terminal.

use std::path::Path;

use crate::ApiError;

/// The environment variable `tracing`'s filter reads (the usual one).
const RUST_LOG_VAR: &str = "RUST_LOG";
/// The variable that lowers the native engines' threshold (core's `models::native_log`).
const LLAMA_LOG_VAR: &str = "LLAMA_LOG";

/// Warnings and errors, and where each spoken turn's time went: the one line a slow voice is judged by.
const DEFAULT_FILTER: &str = "warn,roci_api::conversation::times=info";

/// Sends logs to `<logs>/<file_name>`, appending.
pub fn start_logging(logs: &Path, file_name: &str) -> Result<(), ApiError> {
    let io_error = |e: std::io::Error| ApiError::new("io", e.to_string());
    std::fs::create_dir_all(logs).map_err(io_error)?;
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(file_name))
        .map_err(io_error)?;
    let mut filter = std::env::var(RUST_LOG_VAR).unwrap_or_else(|_| DEFAULT_FILTER.to_string());
    if let Ok(level) = std::env::var(LLAMA_LOG_VAR) {
        filter.push_str(&format!(",llama={level},transcribe={level}"));
    }
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new(filter))
        .with_writer(std::sync::Mutex::new(file))
        .with_ansi(false)
        .try_init()
        .map_err(|e| ApiError::new("internal", e.to_string()))
}
