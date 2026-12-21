//! Free space during an extraction. A small archive can hold a huge amount of data (by accident or
//! on purpose), and a full disk breaks more than the extraction.

use std::{path::PathBuf, sync::Arc, time::Duration};

use super::ExtractError;
use crate::util::human_bytes;

/// Fast disks write a few hundred MiB in this time, less than the space usually kept free.
const WATCH_INTERVAL: Duration = Duration::from_millis(200);

/// Keeps `min_free` bytes free where an archive is extracted (`storage.min_free_mib`).
#[derive(Clone)]
pub struct SpaceGuard {
    min_free: u64,
    /// Free space now, `None` when it cannot be read.
    free: Arc<dyn Fn() -> Option<u64> + Send + Sync>,
}

impl SpaceGuard {
    pub fn new(dir: PathBuf, min_free: u64) -> Self {
        Self::with(min_free, move || fs4::available_space(&dir).ok())
    }

    pub fn with(min_free: u64, free: impl Fn() -> Option<u64> + Send + Sync + 'static) -> Self {
        Self { min_free, free: Arc::new(free) }
    }

    /// Refuses content that does not fit, before anything is written.
    pub fn admit(&self, needed: u64) -> Result<(), ExtractError> {
        match (self.free)() {
            Some(free) if needed > free.saturating_sub(self.min_free) => Err(ExtractError::NoSpace(format!(
                "{} needed, {} free{}",
                human_bytes(needed),
                human_bytes(free),
                if self.min_free > 0 {
                    format!(" of which {} are kept free", human_bytes(self.min_free))
                } else {
                    String::new()
                }
            ))),
            _ => Ok(()),
        }
    }

    /// Stops an extraction that ate into the space to keep: the size announced by an archive may be
    /// missing or false, and downloads write at the same time.
    pub fn check(&self) -> Result<(), ExtractError> {
        match (self.free)() {
            Some(free) if free < self.min_free => Err(ExtractError::NoSpace(format!(
                "stopped with {} free, {} are kept free",
                human_bytes(free),
                human_bytes(self.min_free)
            ))),
            _ => Ok(()),
        }
    }

    /// Resolves to the error of [`Self::check`] once it fails.
    pub async fn watch(&self) -> ExtractError {
        loop {
            tokio::time::sleep(WATCH_INTERVAL).await;
            if let Err(error) = self.check() {
                return error;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIB: u64 = 1024 * 1024;

    #[test]
    fn keeps_the_minimum_free() {
        let guard = |min_free, free| SpaceGuard::with(min_free, move || free);
        assert!(guard(10 * MIB, Some(30 * MIB)).admit(20 * MIB).is_ok());
        let error = guard(10 * MIB, Some(30 * MIB)).admit(20 * MIB + 1).unwrap_err().to_string();
        assert_eq!(error, "not enough disk space: 20.0 MiB needed, 30.0 MiB free of which 10.0 MiB are kept free");
        assert!(guard(10 * MIB, Some(5 * MIB)).admit(1).is_err());
        assert!(guard(0, Some(MIB)).admit(MIB).is_ok() && guard(0, Some(MIB)).admit(2 * MIB).is_err());

        assert!(guard(10 * MIB, Some(10 * MIB)).check().is_ok());
        let error = guard(10 * MIB, Some(9 * MIB)).check().unwrap_err().to_string();
        assert_eq!(error, "not enough disk space: stopped with 9.0 MiB free, 10.0 MiB are kept free");
        assert!(guard(0, Some(0)).check().is_ok());
        assert!(guard(10, None).admit(u64::MAX).is_ok() && guard(10, None).check().is_ok());
    }
}
