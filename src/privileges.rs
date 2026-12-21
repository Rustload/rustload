//! File ownership and permissions.
//!
//! Docker images conventionally start as root and switch to the `PUID`/`PGID` given by the user, so
//! that every file Rustload writes belongs to that user. `UMASK` controls the permission bits of
//! new files (`022` → 644/755, `002` → 664/775 for shared groups), except those holding secrets (the
//! database, the logs, cookies): only their owner reads them, whatever `UMASK` says.

use std::{fs::File, path::Path, sync::OnceLock};

use anyhow::Result;

use crate::config::Config;

#[cfg_attr(not(unix), allow(dead_code))]
static UMASK: OnceLock<u32> = OnceLock::new();

/// Applies `UMASK` and drops root privileges. Returns human readable notes to log once logging is
/// initialised (this runs before the log directory may be created, so it cannot log itself).
pub fn apply(config: &Config) -> Result<Vec<String>> {
    imp::apply(config)
}

/// Process umask, captured at startup.
#[cfg_attr(not(unix), allow(dead_code))]
pub fn umask() -> u32 {
    *UMASK.get().unwrap_or(&0o022)
}

/// Gives a file or directory the permissions a freshly created one would get, regardless of the
/// mode stored in an archive (some archives carry `0600` or `0700` entries).
pub fn normalize_permissions(path: &Path, is_dir: bool) -> std::io::Result<()> {
    imp::normalize_permissions(path, is_dir)
}

/// Creates the config folder for its owner only. One that exists keeps its permissions: it may be
/// a volume shared on purpose.
pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    if let Some(parent) = dir.parent() {
        std::fs::create_dir_all(parent)?;
    }
    imp::create_private_dir(dir)
}

/// Opens a file for writing, created if needed, that only its owner can read.
pub fn open_private(path: &Path) -> std::io::Result<File> {
    let file = imp::private_options().write(true).create(true).truncate(false).open(path)?;
    // It may exist with other permissions.
    make_private(path);
    Ok(file)
}

/// Leaves a file to its owner only. File systems without permissions refuse: nothing to do then.
pub fn make_private(path: &Path) {
    if let Err(error) = imp::make_private(path)
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::debug!("cannot restrict the permissions of {}: {error}", path.display());
    }
}

#[cfg(unix)]
mod imp {
    use std::{
        fs::{self, DirBuilder, OpenOptions},
        os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt},
        path::Path,
    };

    use anyhow::{Context, Result};
    #[cfg(not(target_vendor = "apple"))]
    use nix::unistd::{chown, setgid, setgroups, setuid};
    use nix::{
        sys::stat::{Mode, umask},
        unistd::{Gid, Uid, getuid},
    };

    use super::UMASK;
    use crate::config::Config;

    pub fn apply(config: &Config) -> Result<Vec<String>> {
        let mut notes = Vec::new();

        let mask = match config.umask {
            Some(mask) => {
                umask(Mode::from_bits_truncate(mask as nix::libc::mode_t));
                notes.push(format!("umask set to {mask:03o}"));
                mask
            }
            None => {
                let current = umask(Mode::empty());
                umask(current);
                current.bits() as u32
            }
        };
        let _ = UMASK.set(mask);

        super::create_private_dir(&config.config_dir)
            .with_context(|| format!("cannot create {}", config.config_dir.display()))?;
        if !getuid().is_root() {
            return Ok(notes);
        }
        let Some(uid) = config.puid else {
            notes.push("running as root: set PUID/PGID so that downloaded files belong to your user".into());
            return Ok(notes);
        };
        let gid = config.pgid.unwrap_or(uid);
        let (uid, gid) = (Uid::from_raw(uid), Gid::from_raw(gid));
        drop_privileges(config, uid, gid)?;
        notes.push(format!("dropped privileges to uid={uid} gid={gid}"));
        Ok(notes)
    }

    #[cfg(not(target_vendor = "apple"))]
    fn drop_privileges(config: &Config, uid: Uid, gid: Gid) -> Result<()> {
        fs::create_dir_all(&config.download_root)
            .with_context(|| format!("cannot create {}", config.download_root.display()))?;
        // The state directory is small and fully ours: fix it recursively (files may have been
        // created by an earlier run as root). The download root is only fixed at the top level.
        chown_recursive(&config.config_dir, uid, gid)?;
        chown(&config.download_root, Some(uid), Some(gid))
            .with_context(|| format!("cannot chown {}", config.download_root.display()))?;

        setgroups(&[gid]).context("setgroups failed")?;
        setgid(gid).context("setgid failed")?;
        setuid(uid).context("setuid failed")?;
        Ok(())
    }

    /// macOS offers no safe way to clear root's supplementary groups, and `PUID`/`PGID` are meant
    /// for Linux containers: refuse rather than run with root's groups.
    #[cfg(target_vendor = "apple")]
    fn drop_privileges(_: &Config, _: Uid, _: Gid) -> Result<()> {
        anyhow::bail!("PUID/PGID are supported on Linux only: start Rustload as the user who should own the files")
    }

    #[cfg(not(target_vendor = "apple"))]
    fn chown_recursive(path: &Path, uid: Uid, gid: Gid) -> Result<()> {
        chown(path, Some(uid), Some(gid)).with_context(|| format!("cannot chown {}", path.display()))?;
        if path.is_dir() {
            for entry in fs::read_dir(path)? {
                let entry = entry?;
                if !entry.file_type()?.is_symlink() {
                    chown_recursive(&entry.path(), uid, gid)?;
                }
            }
        }
        Ok(())
    }

    pub fn normalize_permissions(path: &Path, is_dir: bool) -> std::io::Result<()> {
        let base = if is_dir { 0o777 } else { 0o666 };
        fs::set_permissions(path, fs::Permissions::from_mode(base & !super::umask()))
    }

    pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
        DirBuilder::new().mode(0o700).create(dir)
    }

    pub fn private_options() -> OpenOptions {
        let mut options = OpenOptions::new();
        options.mode(0o600);
        options
    }

    pub fn make_private(path: &Path) -> std::io::Result<()> {
        if fs::metadata(path)?.permissions().mode() & 0o777 == 0o600 {
            return Ok(());
        }
        fs::set_permissions(path, fs::Permissions::from_mode(0o600))
    }
}

#[cfg(not(unix))]
mod imp {
    use std::{fs::OpenOptions, path::Path};

    use anyhow::Result;

    use crate::config::Config;

    pub fn apply(config: &Config) -> Result<Vec<String>> {
        if config.puid.is_some() || config.pgid.is_some() || config.umask.is_some() {
            return Ok(vec!["PUID/PGID/UMASK are only supported on Linux; ignored".into()]);
        }
        Ok(Vec::new())
    }

    pub fn normalize_permissions(_path: &Path, _is_dir: bool) -> std::io::Result<()> {
        Ok(())
    }

    pub fn create_private_dir(dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir(dir)
    }

    pub fn private_options() -> OpenOptions {
        OpenOptions::new()
    }

    /// Files inherit the permissions of the folder, private to the user in their profile.
    pub fn make_private(_path: &Path) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    use super::*;

    fn mode(path: &Path) -> u32 {
        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn keeps_secrets_to_their_owner() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("new").join("config");
        create_private_dir(&config).unwrap();
        assert_eq!(mode(&config), 0o700);
        assert_ne!(mode(config.parent().unwrap()), 0o700);

        let file = config.join("secret");
        drop(open_private(&file).unwrap());
        assert_eq!(mode(&file), 0o600);
        std::fs::write(&file, "kept").unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
        drop(open_private(&file).unwrap());
        assert_eq!((mode(&file), std::fs::read_to_string(&file).unwrap().as_str()), (0o600, "kept"));

        // A folder of the user stays as it is.
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o755)).unwrap();
        create_private_dir(&config).unwrap();
        assert_eq!(mode(&config), 0o755);
    }
}
