//! 7-Zip command line driver (RAR, 7z, ZIP, tar, split files).

use std::{
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use tokio::{
    io::{AsyncBufReadExt, AsyncReadExt, BufReader},
    process::Command,
};
use tokio_util::sync::CancellationToken;

use super::{ExtractError, Progress, space::SpaceGuard};
use crate::util::NoWindow;

/// Listing reads the headers only: slower means something is wrong, and the extraction is watched.
const LIST_TIMEOUT: Duration = Duration::from_secs(60);
const MAX_LISTING: u64 = 64 * 1024 * 1024;

const CANDIDATES: [&str; 3] = ["7zz", "7z", "7za"];

/// Looks for a 7-Zip binary in `bin_dir` (installed by Rustload), then in `PATH` (and Homebrew's
/// folders on macOS) and the default install folder on Windows.
pub fn find(bin_dir: &Path) -> Option<PathBuf> {
    let mut dirs = vec![bin_dir.to_path_buf()];
    dirs.extend(crate::util::tool_dirs());
    if cfg!(windows) {
        dirs.push(PathBuf::from(r"C:\Program Files\7-Zip"));
    }
    for name in CANDIDATES {
        let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_owned() };
        if let Some(found) = dirs.iter().map(|dir| dir.join(&file)).find(|p| p.is_file()) {
            return Some(found);
        }
    }
    None
}

pub async fn extract(
    tool: &Path,
    archive: &Path,
    dest: &Path,
    password: Option<&str>,
    space: &SpaceGuard,
    progress: Progress,
    cancel: &CancellationToken,
) -> Result<(), ExtractError> {
    run(tool, archive, dest, password, space, progress.clone(), cancel).await?;

    // `x.tar.gz` unpacks to `x.tar` with 7-Zip: unpack the inner tarball too.
    if is_compressed_tarball(archive)
        && let Some(inner) = single_tar(dest)?
    {
        run(tool, &inner, dest, None, space, progress, cancel).await?;
        tokio::fs::remove_file(&inner).await?;
    }
    Ok(())
}

fn command(tool: &Path, action: &str, password: Option<&str>) -> Command {
    let mut command = Command::new(tool);
    command
        .no_window()
        .arg(action)
        .arg("-sccUTF-8")
        // "-" is never a real password: 7-Zip fails fast with "Wrong password" instead of asking.
        .arg(format!("-p{}", password.unwrap_or("-")))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// Total size of the files of `archive` as its headers tell, `None` when they cannot be read (wrong
/// password, not an archive: extracting it explains why).
async fn announced_size(tool: &Path, archive: &Path, password: Option<&str>) -> Option<u64> {
    let mut child =
        command(tool, "l", password).args(["-slt", "-ba", "--"]).arg(archive).stderr(Stdio::null()).spawn().ok()?;
    let mut lines = BufReader::new(child.stdout.take()?.take(MAX_LISTING)).split(b'\n');
    let listing = async {
        let mut total = 0u64;
        while let Ok(Some(line)) = lines.next_segment().await {
            total = total.saturating_add(entry_size(&line).unwrap_or(0));
        }
        child.wait().await.ok()?.success().then_some(total)
    };
    tokio::time::timeout(LIST_TIMEOUT, listing).await.ok().flatten()
}

/// `Size = 1234`, one of the properties listed for each entry.
fn entry_size(line: &[u8]) -> Option<u64> {
    std::str::from_utf8(line.strip_prefix(b"Size = ")?).ok()?.trim().parse().ok()
}

async fn run(
    tool: &Path,
    archive: &Path,
    dest: &Path,
    password: Option<&str>,
    space: &SpaceGuard,
    progress: Progress,
    cancel: &CancellationToken,
) -> Result<(), ExtractError> {
    let size = tokio::select! {
        _ = cancel.cancelled() => return Err(ExtractError::Cancelled),
        size = announced_size(tool, archive, password) => size,
    };
    if let Some(size) = size {
        space.admit(size)?;
    }
    let mut child = command(tool, "x", password)
        .args(["-y", "-aoa", "-bso0", "-bsp1"])
        .arg(format!("-o{}", dest.display()))
        .arg("--")
        .arg(archive)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| ExtractError::Failed(format!("cannot start {}: {e}", tool.display())))?;

    let mut stdout = child.stdout.take().expect("piped stdout");
    let mut stderr = child.stderr.take().expect("piped stderr");
    let progress_reader = async move {
        let mut buffer = [0u8; 1024];
        let mut digits = String::new();
        while let Ok(read) = stdout.read(&mut buffer).await {
            if read == 0 {
                break;
            }
            for &byte in &buffer[..read] {
                match byte {
                    b'0'..=b'9' => digits.push(byte as char),
                    b'%' => {
                        if let Ok(percent) = digits.parse::<u32>() {
                            progress(f64::from(percent.min(100)) / 100.0);
                        }
                        digits.clear();
                    }
                    _ => digits.clear(),
                }
            }
        }
    };
    let error_reader = async move {
        let mut output = String::new();
        let _ = stderr.read_to_string(&mut output).await;
        output
    };

    let outcome = tokio::select! {
        _ = cancel.cancelled() => Err(ExtractError::Cancelled),
        error = space.watch() => Err(error),
        outcome = async { tokio::join!(child.wait(), progress_reader, error_reader) } => Ok(outcome),
    };
    let (status, (), errors) = match outcome {
        Ok(outcome) => outcome,
        Err(error) => {
            // Waited for: it would otherwise write into the folder being removed.
            let _ = child.kill().await;
            return Err(error);
        }
    };
    let status = status?;

    // 0 = success, 1 = warnings only (e.g. a locked file), 2+ = fatal.
    match status.code() {
        Some(0 | 1) => Ok(()),
        _ if errors.to_ascii_lowercase().contains("wrong password") => Err(ExtractError::WrongPassword),
        _ if errors.contains("Is not archive") || errors.contains("Can not open the file as archive") => {
            Err(ExtractError::NotArchive)
        }
        _ if errors.contains("Missing volume") || errors.contains("Unexpected end of archive") => {
            Err(ExtractError::Failed("the archive is incomplete or a volume is missing".into()))
        }
        _ => {
            let message = errors
                .lines()
                .map(str::trim)
                .rfind(|l| !l.is_empty() && !l.starts_with("7-Zip") && !l.starts_with("Scanning"))
                .unwrap_or("extraction failed")
                .to_owned();
            Err(ExtractError::Failed(message))
        }
    }
}

fn is_compressed_tarball(archive: &Path) -> bool {
    let name = archive.file_name().map(|n| n.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    [".tar.gz", ".tgz", ".tar.bz2", ".tbz", ".tbz2", ".tar.xz", ".txz", ".tar.zst", ".tzst"]
        .iter()
        .any(|ext| name.ends_with(ext))
}

/// The only entry of `dir`, if it is a `.tar` file.
fn single_tar(dir: &Path) -> std::io::Result<Option<PathBuf>> {
    let entries: Vec<PathBuf> = std::fs::read_dir(dir)?.filter_map(Result::ok).map(|e| e.path()).collect();
    Ok(match entries.as_slice() {
        [only] if only.extension().is_some_and(|e| e.eq_ignore_ascii_case("tar")) => Some(only.clone()),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_entry_sizes() {
        assert_eq!(entry_size(b"Size = 3000000"), Some(3_000_000));
        assert_eq!(entry_size(b"Size = 12\r"), Some(12));
        for other in ["Packed Size = 12", "Size = ", "Path = Size = 5", "Size = -1"] {
            assert_eq!(entry_size(other.as_bytes()), None, "{other}");
        }
    }
}
