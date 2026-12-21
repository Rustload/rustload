//! What the app remembers between runs, next to the server's own data.

use std::{
    fs::{self, OpenOptions},
    io::{self, Write},
    path::Path,
};

use serde::{Deserialize, Serialize};

const FILE: &str = "desktop.json";

/// How the app is used, chosen on first start.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Mode {
    /// Rustload downloads on this computer.
    Local,
    /// The app drives a Rustload server elsewhere, with its API key.
    Server { url: String, api_key: String },
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    pub mode: Option<Mode>,
    /// Port of the local interface last time: the browser extension keeps working with it.
    pub port: Option<u16>,
    /// Closing the window once explained that Rustload keeps downloading.
    pub background_hint_shown: bool,
    /// The interface window as it was last closed, in logical pixels: the same size at any
    /// display scale.
    pub window: Option<WindowSize>,
    /// The update that could not be installed: it is not tried again by itself.
    pub failed_update: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct WindowSize {
    pub width: f64,
    pub height: f64,
    pub maximized: bool,
}

impl Prefs {
    pub fn load(dir: &Path) -> Self {
        fs::read(dir.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        if let Ok(bytes) = serde_json::to_vec_pretty(self) {
            let _ = write_private(&dir.join(FILE), &bytes);
        }
    }
}

/// Writes a file only the user can read: this one holds the API key of a server.
fn write_private(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(path)?;
    // One written by an earlier version keeps its permissions otherwise.
    #[cfg(unix)]
    file.set_permissions(std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    file.write_all(bytes)
}
