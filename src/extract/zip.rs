//! Built-in ZIP extraction, used when 7-Zip is not installed.

use std::{
    fs::File,
    io::{self, BufReader, Read, Write},
    path::{Path, PathBuf},
};

use tokio_util::sync::CancellationToken;
use zip::{ZipArchive, result::ZipError};

use super::{ExtractError, Progress, space::SpaceGuard};
use crate::util::log_name;

/// Bytes written between two looks at the free space.
const CHECK_EVERY: u64 = 64 * 1024 * 1024;
/// Counted for each entry on top of its content: many empty files fill a disk too.
const ENTRY_COST: u64 = 4096;

pub async fn extract(
    archive: &Path,
    dest: &Path,
    password: Option<&str>,
    space: &SpaceGuard,
    progress: Progress,
    cancel: &CancellationToken,
) -> Result<(), ExtractError> {
    let (archive, dest, password) = (archive.to_path_buf(), dest.to_path_buf(), password.map(str::to_owned));
    let limits = Limits { space: space.clone(), cancel: cancel.clone(), unchecked: 0 };
    tokio::task::spawn_blocking(move || extract_blocking(&archive, &dest, password.as_deref(), &progress, limits))
        .await
        .map_err(|e| ExtractError::Failed(e.to_string()))?
}

/// What stops an extraction before its end.
struct Limits {
    space: SpaceGuard,
    cancel: CancellationToken,
    /// Bytes written since the last look at the free space.
    unchecked: u64,
}

impl Limits {
    fn written(&mut self, bytes: u64) -> Result<(), ExtractError> {
        if self.cancel.is_cancelled() {
            return Err(ExtractError::Cancelled);
        }
        self.unchecked += bytes;
        if self.unchecked >= CHECK_EVERY {
            self.unchecked = 0;
            self.space.check()?;
        }
        Ok(())
    }
}

fn extract_blocking(
    archive: &Path,
    dest: &Path,
    password: Option<&str>,
    progress: &Progress,
    mut limits: Limits,
) -> Result<(), ExtractError> {
    let mut zip = ZipArchive::new(BufReader::new(File::open(archive)?)).map_err(zip_error)?;
    if let Some(size) = zip.decompressed_size() {
        limits.space.admit(u64::try_from(size).unwrap_or(u64::MAX))?;
    }
    let total = zip.len().max(1);
    let mut buffer = vec![0; 256 * 1024];
    for index in 0..zip.len() {
        limits.written(ENTRY_COST)?;
        let mut entry = match password {
            Some(password) => zip.by_index_decrypt(index, password.as_bytes()),
            None => zip.by_index(index),
        }
        .map_err(zip_error)?;
        // `enclosed_name` rejects absolute paths and `..` traversal.
        let Some(relative) = entry.enclosed_name() else {
            tracing::warn!("skipped unsafe path in archive: {}", log_name(&String::from_utf8_lossy(entry.name_raw())));
            continue;
        };
        let target: PathBuf = dest.join(relative);
        if entry.is_dir() {
            std::fs::create_dir_all(&target)?;
        } else if entry.is_symlink() {
            tracing::warn!("skipped symlink in archive: {}", log_name(&String::from_utf8_lossy(entry.name_raw())));
        } else {
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let mut out = File::create(&target)?;
            loop {
                let read = match entry.read(&mut buffer) {
                    Ok(0) => break,
                    Ok(read) => read,
                    Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                    Err(e) => {
                        let garbled = matches!(e.kind(), io::ErrorKind::InvalidData | io::ErrorKind::InvalidInput);
                        return Err(if garbled && password.is_some() {
                            ExtractError::WrongPassword
                        } else {
                            ExtractError::Io(e)
                        });
                    }
                };
                out.write_all(&buffer[..read])?;
                limits.written(read as u64)?;
            }
        }
        progress((index + 1) as f64 / total as f64);
    }
    Ok(())
}

fn zip_error(error: ZipError) -> ExtractError {
    match error {
        ZipError::InvalidPassword => ExtractError::WrongPassword,
        ZipError::UnsupportedArchive(message) if message == ZipError::PASSWORD_REQUIRED => ExtractError::WrongPassword,
        ZipError::Io(error) => ExtractError::Io(error),
        ZipError::InvalidArchive(_) => ExtractError::NotArchive,
        other => ExtractError::Failed(other.to_string()),
    }
}
