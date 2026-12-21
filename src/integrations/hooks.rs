//! User scripts run on package events, with details passed as environment variables:
//! `RUSTLOAD_EVENT`, `RUSTLOAD_PACKAGE_ID`, `RUSTLOAD_PACKAGE_NAME`, `RUSTLOAD_PACKAGE_DIR`,
//! `RUSTLOAD_PACKAGE_STATUS`, `RUSTLOAD_PACKAGE_SIZE`, `RUSTLOAD_FILES` (one path per line).

use std::{process::Stdio, time::Duration};

use tokio::process::Command;

use crate::{
    models::{DownloadRow, PackageRow},
    settings::NotificationEvent,
    util::{NoWindow, escape_control, log_name},
};

const TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Characters of the standard error kept to explain a failure.
const STDERR_EXCERPT: usize = 200;

pub struct PackageInfo {
    event: &'static str,
    id: i64,
    name: String,
    dir: String,
    status: &'static str,
    size: i64,
    files: Vec<String>,
}

impl PackageInfo {
    pub fn new(package: &PackageRow, files: &[DownloadRow], event: NotificationEvent) -> Self {
        let (event, status) = match event {
            NotificationEvent::PackageFinished => ("package_finished", "completed"),
            NotificationEvent::ExtractFailed => ("extract_failed", "failed"),
            _ => ("package_failed", "failed"),
        };
        Self {
            event,
            id: package.id,
            name: package.name.clone(),
            dir: package.dest_dir.clone().unwrap_or_default(),
            status,
            size: files.iter().filter_map(|f| f.size).sum(),
            files: files.iter().filter_map(|f| f.path.clone()).collect(),
        }
    }
}

/// Runs `command` through the system shell in the background.
pub fn spawn(command: String, info: PackageInfo) {
    tokio::spawn(async move {
        if let Err(error) = run(&command, &info).await {
            // Not the command: it can hold tokens.
            tracing::warn!("{} hook failed: {error}", info.event);
        }
    });
}

async fn run(command: &str, info: &PackageInfo) -> Result<(), String> {
    let mut process = if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.arg("/C").arg(command);
        cmd
    } else {
        let mut cmd = Command::new("sh");
        cmd.arg("-c").arg(command);
        cmd
    };
    process
        .no_window()
        .env("RUSTLOAD_EVENT", info.event)
        .env("RUSTLOAD_PACKAGE_ID", info.id.to_string())
        .env("RUSTLOAD_PACKAGE_NAME", &info.name)
        .env("RUSTLOAD_PACKAGE_DIR", &info.dir)
        .env("RUSTLOAD_PACKAGE_STATUS", info.status)
        .env("RUSTLOAD_PACKAGE_SIZE", info.size.to_string())
        .env("RUSTLOAD_FILES", info.files.join("\n"))
        .stdin(Stdio::null())
        .kill_on_drop(true);

    tracing::info!("running the {} hook for `{}`", info.event, log_name(&info.name));
    let output = tokio::time::timeout(TIMEOUT, process.output())
        .await
        .map_err(|_| "timed out after 30 minutes".to_owned())?
        .map_err(|e| e.to_string())?;
    for line in
        String::from_utf8_lossy(&output.stdout).lines().chain(String::from_utf8_lossy(&output.stderr).lines()).take(50)
    {
        tracing::info!("hook: {}", escape_control(line));
    }
    if output.status.success() { Ok(()) } else { Err(failure(&output.status.to_string(), &output.stderr)) }
}

/// `exit status: 1: curl: (6) Could not resolve host`: the status and the end of the errors.
fn failure(status: &str, stderr: &[u8]) -> String {
    let stderr = String::from_utf8_lossy(stderr);
    let stderr = stderr.trim();
    if stderr.is_empty() {
        return status.to_owned();
    }
    let skipped = stderr.chars().count().saturating_sub(STDERR_EXCERPT);
    let excerpt: String = stderr.chars().skip(skipped).collect();
    format!("{status}: {}{}", if skipped > 0 { "…" } else { "" }, escape_control(&excerpt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explains_failures_with_the_end_of_the_errors() {
        assert_eq!(failure("exit status: 2", b"  \n"), "exit status: 2");
        assert_eq!(failure("exit status: 1", b"no\nhost\n"), r"exit status: 1: no\nhost");
        let long = failure("exit status: 1", "é".repeat(300).as_bytes());
        assert_eq!(long, format!("exit status: 1: …{}", "é".repeat(STDERR_EXCERPT)));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn failures_do_not_repeat_the_command() {
        let info = PackageInfo {
            event: "package_finished",
            id: 1,
            name: "Movie".into(),
            dir: String::new(),
            status: "completed",
            size: 0,
            files: Vec::new(),
        };
        assert_eq!(run("echo \"$RUSTLOAD_PACKAGE_NAME\" >/dev/null", &info).await, Ok(()));
        let error = run(": secret-token; echo oops >&2; exit 3", &info).await.unwrap_err();
        assert!(error.ends_with("3: oops") && !error.contains("secret-token"), "{error}");
    }
}
