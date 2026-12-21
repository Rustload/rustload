//! Downloads sent by Sonarr, Radarr, Lidarr or Prowlarr (`api/arr.rs`).
//!
//! The application sorts and renames the files itself: each of its packages gets a folder of its
//! own, `<category folder>/<release name>`, that nothing else is written to. The application finds
//! the files there, and removing the download with its data removes that folder, extracted files
//! included.

use std::path::{Path, PathBuf};

use tokio::sync::Mutex;

use super::{
    Engine,
    intake::{self, AddOptions, IntakeError},
    magnet, naming,
    storage::{category_path, check_mount, config_folder_error, in_config_dir},
    task::{TaskError, create_dir},
    torrent,
};
use crate::{
    db::{
        self,
        arr::{ArrLink, ArrPackage},
        packages::PackageUpdate,
    },
    models::{CategoryRow, PackageRow, PackageStatus},
    util::log_name,
};

/// One addition at a time: a torrent sent twice at once must not start twice at the debrid service.
static ADDING: Mutex<()> = Mutex::const_new(());

const MAX_CATEGORY_LEN: usize = 100;

#[derive(Debug, thiserror::Error)]
pub enum ArrError {
    #[error("this is not a magnet link with a BitTorrent v1 info-hash")]
    InvalidMagnet,
    #[error("this is not a .torrent file with a BitTorrent v1 info-hash")]
    InvalidTorrent,
    #[error("invalid category name")]
    InvalidCategory,
    #[error("this torrent is already being downloaded")]
    Duplicate,
    #[error(transparent)]
    Intake(#[from] IntakeError),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

pub enum Content {
    Magnet(String),
    Torrent { file_name: String, data: Vec<u8> },
}

/// Sends a magnet or a torrent to the debrid service. `paused`: `None` follows the settings.
pub async fn add(engine: &Engine, content: Content, category: &str, paused: Option<bool>) -> Result<i64, ArrError> {
    let category = check_category(category)?;
    let (hash, name) = match &content {
        Content::Magnet(uri) => {
            let magnet = magnet::parse(uri).ok_or(ArrError::InvalidMagnet)?;
            (magnet.info_hash.ok_or(ArrError::InvalidMagnet)?, magnet.name)
        }
        Content::Torrent { data, .. } => {
            let torrent = torrent::parse(data).ok_or(ArrError::InvalidTorrent)?;
            let name =
                torrent.name.map(|n| if torrent.single_file { naming::split_extension(&n).0.to_owned() } else { n });
            (torrent.info_hash, name)
        }
    };

    let _guard = ADDING.lock().await;
    let previous = db::arr::find(&engine.db, &hash).await?;
    if let Some(ArrPackage { package, .. }) = previous.filter(|previous| previous.package.finished_at.is_none()) {
        if !has_failed(engine, &package).await? {
            return Err(ArrError::Duplicate);
        }
        // Another try. Before the new transfer: services may give it the same id as the failed one.
        delete(engine, &package, true).await?;
    }

    let categories = db::categories::list(&engine.db).await.map_err(ArrError::Internal)?;
    let options = AddOptions {
        name,
        category_id: matching(&categories, category).map(|c| c.id),
        create_subfolder: Some(true),
        // The application only imports extracted files.
        extract: Some(true),
        paused,
        arr: Some(ArrLink { hash, category: category.to_owned() }),
        ..Default::default()
    };
    Ok(match content {
        Content::Magnet(uri) => intake::add_magnet(engine, &uri, &options).await?,
        Content::Torrent { file_name, data } => intake::add_torrent(engine, &file_name, data, &options).await?,
    })
}

async fn has_failed(engine: &Engine, package: &PackageRow) -> anyhow::Result<bool> {
    let files = db::downloads::list_by_package(&engine.db, package.id).await?;
    Ok(engine.package_status(package, &files) == PackageStatus::Failed)
}

/// Removes a package, from the queue or the history. `files` also deletes its folder.
pub async fn delete(engine: &Engine, package: &PackageRow, files: bool) -> anyhow::Result<()> {
    engine.delete_package(package.id, files).await?;
    let Some(dir) = &package.dest_dir else { return Ok(()) };
    // Another package may use it too: added again from the interface, or sorted into a show of the
    // same name.
    if !files || db::packages::uses_folder(&engine.db, dir).await? {
        return Ok(());
    }
    let dir = Path::new(dir);
    if let Err(error) = tokio::fs::remove_dir_all(dir).await
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!("cannot delete {}: {error}", dir.display());
    }
    Ok(())
}

/// Changes the category the application sees. Files do not move; a package that has not started
/// goes to the folder of its new category.
pub async fn set_category(engine: &Engine, package: &PackageRow, category: &str) -> Result<(), ArrError> {
    let category = check_category(category)?;
    db::arr::set_category(&engine.db, package.id, category).await?;
    if package.dest_dir.is_none() {
        let categories = db::categories::list(&engine.db).await?;
        let category_id = Some(matching(&categories, category).map(|c| c.id));
        db::packages::update(&engine.db, package.id, PackageUpdate { category_id, ..Default::default() }).await?;
        engine.events.queue_changed();
    }
    Ok(())
}

/// Stores a category and creates its folder, which the applications check for.
pub async fn create_category(engine: &Engine, name: &str) -> Result<(), ArrError> {
    let name = check_category(name)?;
    if name.is_empty() {
        return Err(ArrError::InvalidCategory);
    }
    let categories = db::categories::list(&engine.db).await?;
    if matching(&categories, name).is_none() {
        let dir = category_dir(&engine.config.download_root, &categories, name);
        if in_config_dir(&engine.config, &dir).await {
            tracing::warn!("category `{}` refused: {}", log_name(name), config_folder_error(&dir));
            return Err(ArrError::InvalidCategory);
        }
        if let Err(error) = tokio::fs::create_dir_all(&dir).await {
            tracing::warn!("cannot create folder {}: {error}", dir.display());
        }
    }
    Ok(db::arr::add_category(&engine.db, name).await?)
}

fn check_category(name: &str) -> Result<&str, ArrError> {
    let name = name.trim();
    if name.chars().count() > MAX_CATEGORY_LEN || name.chars().any(char::is_control) {
        return Err(ArrError::InvalidCategory);
    }
    Ok(name)
}

/// The category of Rustload with the name the application uses.
fn matching<'a>(categories: &'a [CategoryRow], name: &str) -> Option<&'a CategoryRow> {
    categories.iter().find(|c| c.name.trim().to_lowercase() == name.to_lowercase())
}

/// Where the packages of a category go: the folder of the Rustload category of that name, or else
/// a folder named after it in the download root.
pub fn category_dir(root: &Path, categories: &[CategoryRow], name: &str) -> PathBuf {
    match matching(categories, name) {
        Some(category) => category_path(root, category),
        None if name.is_empty() => root.to_path_buf(),
        None => root.join(naming::sanitize(name)),
    }
}

impl Engine {
    /// [`Self::package_dir`] of a package sent by an application. Called with `dir_lock` held.
    pub(super) async fn arr_package_dir(&self, package: &PackageRow, label: &str) -> Result<PathBuf, TaskError> {
        let root = &self.config.download_root;
        let categories = db::categories::list(&self.db).await?;
        // The one chosen in the interface meanwhile comes first.
        let category = package
            .category_id
            .and_then(|id| categories.iter().find(|c| c.id == id))
            .or_else(|| matching(&categories, label));
        if let Some(category) = category {
            check_mount(&self.config, category).await?;
        }
        let base = category.map_or_else(|| category_dir(root, &[], label), |category| category_path(root, category));
        let name = naming::sanitize(&package.name);
        if in_config_dir(&self.config, &base.join(&name)).await {
            return Err(TaskError::Fatal(config_folder_error(&base.join(&name))));
        }
        create_dir(&base).await?;
        let dir = new_folder(&base, &name)
            .await
            .map_err(|error| TaskError::Fatal(format!("cannot create a folder in {}: {error}", base.display())))?;
        let update = PackageUpdate {
            dest_dir: Some(Some(dir.to_string_lossy().into_owned())),
            category_id: Some(category.map(|c| c.id)),
            ..Default::default()
        };
        db::packages::update(&self.db, package.id, update).await?;
        Ok(dir)
    }
}

/// Creates `name` in `base`, numbered if it exists: a package never shares its folder, which is
/// deleted with it.
async fn new_folder(base: &Path, name: &str) -> std::io::Result<PathBuf> {
    let mut dir = base.join(name);
    let mut number = 1;
    loop {
        match tokio::fs::create_dir(&dir).await {
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                number += 1;
                dir = base.join(format!("{name} ({number})"));
            }
            result => return result.map(|()| dir),
        }
    }
}
