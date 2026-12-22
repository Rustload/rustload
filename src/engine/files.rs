//! Files once they are on the disk: the names the user gives them, moves between folders, and the
//! folders the interface shows.
//!
//! Everything stays inside the user's folders (the download root and the categories), never touches
//! what an unfinished download still needs, and never replaces a file. Paths keep the spelling the
//! database has; links on the disk are only followed to check where they lead.

use std::{
    io,
    path::{Component, Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, UNIX_EPOCH},
};

use serde::Serialize;
use tokio_util::sync::CancellationToken;

use super::{
    Engine, media, naming,
    storage::{self, Subject},
};
use crate::{
    db::{self, downloads::DownloadUpdate, packages::PackageUpdate},
    events::{Notice, NoticeLevel},
    extract,
    models::{DownloadRow, PackageRow, Stage},
    util::{log_name, space_shortage},
};

#[derive(Debug, thiserror::Error)]
pub enum FilesError {
    #[error("{0} not found")]
    NotFound(String),
    #[error("{0} is not in one of your folders")]
    Outside(String),
    #[error("the name is empty")]
    InvalidName,
    #[error("`{0}` already exists")]
    Taken(String),
    #[error("the download `{0}` still needs it")]
    Busy(String),
    #[error("Sonarr or Radarr sent this download and looks for it under its name")]
    Followed,
    #[error("the parts of an archive keep their name until they are extracted")]
    ArchivePart,
    #[error("one of your folders cannot be renamed, moved or deleted here")]
    Root,
    #[error("a folder cannot go into itself")]
    IntoItself,
    #[error("{0}")]
    Disk(String),
    #[error(transparent)]
    Internal(#[from] anyhow::Error),
}

type Result<T> = std::result::Result<T, FilesError>;

impl From<io::Error> for FilesError {
    fn from(error: io::Error) -> Self {
        Self::Disk(format!("disk error: {error}"))
    }
}

/// One of the user's folders.
#[derive(Debug, Serialize)]
pub struct Root {
    /// Name of the category, `None` for a download root no category points to.
    pub name: Option<String>,
    pub path: PathBuf,
    pub missing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Folder,
    File,
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub kind: EntryKind,
    pub name: String,
    pub path: PathBuf,
    /// Of a file.
    pub size: Option<u64>,
    pub modified: Option<u64>,
}

/// A move to another disk, which copies.
pub struct Move {
    id: u64,
    name: String,
    to: PathBuf,
    paths: Vec<PathBuf>,
    done: AtomicU64,
    total: AtomicU64,
    cancel: CancellationToken,
}

#[derive(Debug, Serialize)]
pub struct MoveView {
    id: u64,
    name: String,
    to: PathBuf,
    done: u64,
    total: u64,
}

#[derive(Default)]
pub struct Moves {
    next: AtomicU64,
    running: Mutex<Vec<Arc<Move>>>,
}

impl Moves {
    pub fn list(&self) -> Vec<MoveView> {
        let running = self.running.lock().expect("poisoned");
        let view = |m: &Arc<Move>| MoveView {
            id: m.id,
            name: m.name.clone(),
            to: m.to.clone(),
            done: m.done.load(Ordering::Relaxed),
            total: m.total.load(Ordering::Relaxed),
        };
        running.iter().map(view).collect()
    }

    /// Stops a move; what is already there stays there.
    pub fn cancel(&self, id: u64) -> bool {
        let running = self.running.lock().expect("poisoned");
        running.iter().find(|m| m.id == id).inspect(|m| m.cancel.cancel()).is_some()
    }

    fn uses(&self, path: &Path) -> Option<String> {
        let running = self.running.lock().expect("poisoned");
        let touches = |m: &&Arc<Move>| m.paths.iter().any(|p| p.starts_with(path) || path.starts_with(p));
        running.iter().find(touches).map(|m| m.name.clone())
    }
}

struct Item {
    from: PathBuf,
    to: PathBuf,
}

/// Where a package is once its files are moved.
struct Place {
    package_id: i64,
    category_id: i64,
    from: Option<PathBuf>,
    dir: PathBuf,
}

/// Rustload's own files next to the downloads: unfinished ones and copies in progress.
const MOVE_PREFIX: &str = ".rustload-move-";
/// Copies to delete if Rustload stops in the middle of one.
const PENDING_COPIES: &str = "pending_copies";

fn is_own(name: &str) -> bool {
    name.starts_with(".rustload-") || name.ends_with(".rlpart")
}

fn name_of(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

/// Whether `to` belongs to something else than `from` (file systems ignoring case find `from`
/// itself under another spelling).
fn is_taken(from: &Path, to: &Path) -> bool {
    std::fs::symlink_metadata(to).is_ok()
        && !(from.to_string_lossy().to_lowercase() == to.to_string_lossy().to_lowercase()
            && from.canonicalize().is_ok_and(|a| to.canonicalize().is_ok_and(|b| a == b)))
}

impl Engine {
    // ----- names ----------------------------------------------------------------------------

    /// Gives a file another name, whatever its state: now if it is on the disk, else when it gets
    /// there. Its extension stays.
    pub async fn rename_download(&self, id: i64, name: &str) -> Result<()> {
        let _guard = self.names.lock().await;
        let file = db::downloads::get(&self.db, id).await?.ok_or_else(|| FilesError::NotFound("file".into()))?;
        let package = db::packages::get(&self.db, file.package_id)
            .await?
            .ok_or_else(|| FilesError::NotFound("download".into()))?;
        if db::arr::category_of(&self.db, package.id).await?.is_some() {
            return Err(FilesError::Followed);
        }
        if matches!(package.stage, Stage::Verify | Stage::Extract) {
            return Err(FilesError::Busy(package.name));
        }
        // Stored as soon as the file has its place, before the download is over.
        let placed = file.path.clone().map(PathBuf::from).filter(|_| file.status.is_done() || file.status.is_active());
        let known = file.filename.clone().or_else(|| naming::from_url(&file.url));
        let current = placed.as_deref().map(name_of).or_else(|| known.clone()).unwrap_or_default();
        let suffix = naming::suffix(&current);
        let stem = naming::strip_suffix(name.trim(), suffix).trim();
        if stem.is_empty() || stem == suffix {
            return Err(FilesError::InvalidName);
        }
        let new_name = naming::sanitize(&format!("{stem}{suffix}"));
        if new_name == current {
            return Ok(());
        }

        let files = db::downloads::list_by_package(&self.db, package.id).await?;
        let others: Vec<&DownloadRow> = files.iter().filter(|f| f.id != id && f.rel_dir == file.rel_dir).collect();
        let to_extract = package.extract && (package.finished_at.is_none() || package.error.is_some());
        if to_extract && extract::is_volume(&current, others.iter().filter_map(|f| f.filename.as_deref())) {
            return Err(FilesError::ArchivePart);
        }
        let same =
            |f: &&DownloadRow| f.filename.as_deref().is_some_and(|n| n.to_lowercase() == new_name.to_lowercase());
        if others.iter().any(same) {
            return Err(FilesError::Taken(new_name));
        }
        let dir = match (&placed, &package.dest_dir) {
            (Some(path), _) => path.parent().map(Path::to_path_buf),
            (None, Some(dir)) => Some(Path::new(dir).join(naming::sanitize_relative_dir(&file.rel_dir))),
            (None, None) => None,
        };
        if let Some(dir) = &dir
            && is_taken(&dir.join(&current), &dir.join(&new_name))
        {
            return Err(FilesError::Taken(new_name));
        }

        if let Some(path) = &placed {
            let to = path.with_file_name(&new_name);
            if !path.exists() {
                return Err(FilesError::NotFound(path.display().to_string()));
            }
            tokio::fs::rename(path, &to).await?;
            if file.media.is_some() {
                rename_companions(path, &to).await;
            }
            db::paths::relocate(&self.db, path, &to).await?;
        }
        let update = DownloadUpdate {
            custom_name: Some(Some(naming::strip_suffix(&new_name, suffix).to_owned())),
            original_name: Some(file.original_name.or(known)),
            filename: Some(Some(new_name.clone())),
            ..Default::default()
        };
        db::downloads::update(&self.db, id, update).await?;
        tracing::info!("{} renamed {}", log_name(&current), log_name(&new_name));
        self.events.queue_changed();
        self.events.history_changed();
        Ok(())
    }

    /// Gives a package another name, and its folder with it: now, or once it is finished if files
    /// are being written there.
    pub async fn rename_package(&self, id: i64, name: &str) -> Result<()> {
        // Files that start wait for it, and then find the new folder.
        let _guard = self.dir_lock.lock().await;
        let package = db::packages::get(&self.db, id).await?.ok_or_else(|| FilesError::NotFound("download".into()))?;
        let mut update = PackageUpdate { name: Some(name.to_owned()), name_locked: Some(true), ..Default::default() };
        if let Some(dir) = self.own_folder(&package).await? {
            let folder = naming::sanitize(name);
            if self.is_working(&package).await? {
                update.folder_name = Some(Some(folder));
            } else {
                self.rename_folder(&dir, &folder).await?;
                update.folder_name = Some(None);
            }
        }
        Ok(db::packages::update(&self.db, id, update).await?)
    }

    /// The folder made for this package alone, which bears its name.
    async fn own_folder(&self, package: &PackageRow) -> Result<Option<PathBuf>> {
        let Some(dir) = package.dest_dir.as_deref().map(PathBuf::from) else { return Ok(None) };
        let named = package.folder_name.is_some() || name_of(&dir) == naming::sanitize(&package.name);
        if !named
            || !package.create_subfolder
            || self.is_root(&dir).await?
            || db::arr::category_of(&self.db, package.id).await?.is_some()
            || db::paths::shared(&self.db, package.id, &dir).await?
        {
            return Ok(None);
        }
        // `Heat (1995)` in a movie library is the folder of the movie, not of the download.
        let category = match package.category_id {
            Some(id) => db::categories::get(&self.db, id).await?,
            None => None,
        };
        Ok(category.is_none_or(|c| c.layout.is_empty()).then_some(dir))
    }

    async fn is_working(&self, package: &PackageRow) -> Result<bool> {
        if matches!(package.stage, Stage::Verify | Stage::Extract) {
            return Ok(true);
        }
        let files = db::downloads::list_by_package(&self.db, package.id).await?;
        Ok(files.iter().any(|f| self.live.is_running(f.id)))
    }

    async fn rename_folder(&self, dir: &Path, name: &str) -> Result<()> {
        let to = dir.with_file_name(name);
        if to == dir {
            return Ok(());
        }
        if is_taken(dir, &to) {
            return Err(FilesError::Taken(name.to_owned()));
        }
        if dir.exists() {
            tokio::fs::rename(dir, &to).await?;
        }
        db::paths::relocate(&self.db, dir, &to).await?;
        Ok(())
    }

    /// Gives the folder of a package that is about to finish the name it waited for.
    pub(super) async fn settle_folder(&self, id: i64) -> anyhow::Result<()> {
        let _guard = self.dir_lock.lock().await;
        let Some(package) = db::packages::get(&self.db, id).await? else { return Ok(()) };
        let Some(name) = &package.folder_name else { return Ok(()) };
        let renamed = match self.own_folder(&package).await {
            Ok(Some(dir)) => self.rename_folder(&dir, name).await,
            other => other.map(|_| ()),
        };
        if let Err(error) = renamed {
            tracing::warn!("the folder of `{}` keeps its name: {error}", log_name(&package.name));
        }
        db::packages::update(&self.db, id, PackageUpdate { folder_name: Some(None), ..Default::default() }).await
    }

    // ----- moves ----------------------------------------------------------------------------

    /// Moves a finished package to another category, sorted there as if it had been chosen at first.
    pub async fn move_package(self: &Arc<Self>, id: i64, category_id: i64) -> Result<()> {
        let package = db::packages::get(&self.db, id).await?.ok_or_else(|| FilesError::NotFound("download".into()))?;
        if package.finished_at.is_none() {
            return Err(FilesError::Busy(package.name));
        }
        if db::arr::category_of(&self.db, id).await?.is_some() {
            return Err(FilesError::Followed);
        }
        let categories = db::categories::list(&self.db).await?;
        let category =
            categories.iter().find(|c| c.id == category_id).ok_or_else(|| FilesError::NotFound("folder".into()))?;
        storage::check_mount(&self.config, category).await.map_err(|e| FilesError::Disk(e.to_string()))?;

        let files = db::downloads::list_by_package(&self.db, id).await?;
        let subject = Subject {
            name: &package.name,
            texts: Vec::new(),
            files: files.iter().filter_map(|f| f.filename.as_deref()).collect(),
        };
        let root = &self.config.download_root;
        let subfolder = package.create_subfolder;
        let (_, dir) = storage::destination(root, &categories, Some(category_id), &subject, subfolder).await;
        if storage::in_config_dir(&self.config, &dir).await {
            return Err(FilesError::Disk(storage::config_folder_error(&dir)));
        }

        let from = package.dest_dir.as_deref().map(PathBuf::from);
        let mut items = Vec::new();
        if from.as_ref() != Some(&dir) {
            for path in self.package_paths(&package, &files).await? {
                self.check_free(&path, true).await?;
                let below = from.as_deref().and_then(|from| path.strip_prefix(from).ok()).map(Path::to_path_buf);
                let to = dir.join(below.unwrap_or_else(|| name_of(&path).into()));
                let to = naming::unique_path(to.parent().unwrap_or(&dir), &name_of(&to));
                items.push(Item { from: path, to });
            }
            if items.is_empty() {
                return Err(FilesError::NotFound("files".into()));
            }
        }
        let place = Place { package_id: id, category_id, from, dir: dir.clone() };
        self.start_move(package.name.clone(), dir, items, Some(place)).await
    }

    /// What a finished package left on the disk.
    async fn package_paths(&self, package: &PackageRow, files: &[DownloadRow]) -> Result<Vec<PathBuf>> {
        let mut paths = Vec::new();
        if let Some(dir) = self.own_folder(package).await? {
            let Ok(mut entries) = tokio::fs::read_dir(&dir).await else { return Ok(paths) };
            while let Some(entry) = entries.next_entry().await? {
                paths.push(entry.path());
            }
            paths.sort();
            return Ok(paths);
        }
        for file in files {
            let Some(path) = file.completed_path().filter(|p| p.exists()) else { continue };
            if file.media.is_some() {
                paths.extend(companions(&path).await);
            }
            paths.push(path);
        }
        if let Some(dir) = &package.dest_dir {
            let extracted: Vec<String> =
                package.extracted.as_deref().and_then(|json| serde_json::from_str(json).ok()).unwrap_or_default();
            // Names written by Rustload, checked all the same: they are joined to a folder.
            let names = extracted.iter().map(Path::new).filter(|p| p.components().all(is_plain));
            paths.extend(names.map(|name| Path::new(dir).join(name)).filter(|p| p.exists()));
        }
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    /// Moves files and folders into another folder.
    pub async fn move_paths(self: &Arc<Self>, paths: &[String], to: &str) -> Result<()> {
        let to = self.locate_folder(to).await?;
        let mut items: Vec<Item> = Vec::new();
        for path in paths {
            let from = self.locate_existing(path).await?;
            self.check_free(&from, true).await?;
            if to.starts_with(&from) {
                return Err(FilesError::IntoItself);
            }
            let target = to.join(name_of(&from));
            if target == from {
                continue;
            }
            if is_taken(&from, &target) || items.iter().any(|i| i.to == target) {
                return Err(FilesError::Taken(name_of(&from)));
            }
            items.push(Item { from, to: target });
        }
        let Some(first) = items.first() else { return Ok(()) };
        let name = name_of(&first.from);
        self.start_move(name, to, items, None).await
    }

    /// Renames what stays on the same disk at once; the rest is copied in the background.
    async fn start_move(
        self: &Arc<Self>,
        name: String,
        dir: PathBuf,
        items: Vec<Item>,
        place: Option<Place>,
    ) -> Result<()> {
        let mut to_copy = Vec::new();
        for item in items {
            if let Some(parent) = item.to.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            match tokio::fs::rename(&item.from, &item.to).await {
                Ok(()) => db::paths::relocate(&self.db, &item.from, &item.to).await?,
                Err(error) if error.kind() == io::ErrorKind::CrossesDevices => to_copy.push(item),
                Err(error) => return Err(error.into()),
            }
        }
        if to_copy.is_empty() {
            if let Some(place) = place {
                self.settle_place(place).await?;
            }
            self.files_changed();
            return Ok(());
        }

        let sources: Vec<PathBuf> = to_copy.iter().map(|i| i.from.clone()).collect();
        let total = tokio::task::spawn_blocking(move || sources.iter().map(|p| tree_size(p)).sum::<u64>())
            .await
            .map_err(|e| FilesError::Internal(e.into()))?;
        let reserve = self.settings.get().storage.min_free_mib.saturating_mul(1024 * 1024);
        if let Ok(free) = fs4::available_space(&dir)
            && free < total.saturating_add(reserve)
        {
            let shortage = space_shortage(total, free, reserve);
            return Err(FilesError::Disk(format!("not enough disk space in {}: {shortage}", dir.display())));
        }
        let job = Arc::new(Move {
            id: self.moves.next.fetch_add(1, Ordering::Relaxed) + 1,
            name,
            to: dir,
            paths: to_copy.iter().flat_map(|i| [i.from.clone(), i.to.clone()]).collect(),
            done: AtomicU64::new(0),
            total: AtomicU64::new(total),
            cancel: self.shutdown.child_token(),
        });
        self.moves.running.lock().expect("poisoned").push(job.clone());
        self.files_changed();
        self.tasks.spawn(self.clone().run_move(job, to_copy, place));
        Ok(())
    }

    async fn run_move(self: Arc<Self>, job: Arc<Move>, items: Vec<Item>, place: Option<Place>) {
        tracing::info!("moving {} to {}", log_name(&job.name), job.to.display());
        let done = CancellationToken::new();
        let copy = async {
            let mut result = Ok(());
            for item in &items {
                result = self.copy_item(&job, item).await;
                if result.is_err() {
                    break;
                }
            }
            if result.is_ok()
                && let Some(place) = place
            {
                result = self.settle_place(place).await;
            }
            done.cancel();
            result
        };
        let report = async {
            loop {
                tokio::select! {
                    _ = done.cancelled() => break,
                    _ = tokio::time::sleep(Duration::from_secs(1)) => self.files_changed(),
                }
            }
        };
        let (result, ()) = tokio::join!(copy, report);
        self.moves.running.lock().expect("poisoned").retain(|m| m.id != job.id);
        match result {
            Ok(()) => self.events.notice(
                Notice::new(NoticeLevel::Success, "move_finished", format!("{} moved", job.name))
                    .param("name", &job.name),
            ),
            Err(_) if job.cancel.is_cancelled() => tracing::info!("move of {} stopped", log_name(&job.name)),
            Err(error) => {
                tracing::error!("cannot move {}: {error}", log_name(&job.name));
                self.events.notice(
                    Notice::new(NoticeLevel::Error, "move_failed", format!("{} was not moved: {error}", job.name))
                        .param("name", &job.name)
                        .param("error", error.to_string()),
                );
            }
        }
        self.files_changed();
    }

    /// Copies under a name of its own, so that nothing sees half a file, then deletes the original.
    async fn copy_item(&self, job: &Arc<Move>, item: &Item) -> Result<()> {
        let temp = item.to.with_file_name(format!("{MOVE_PREFIX}{}-{}", job.id, crate::util::now()));
        self.remember_copy(Some(&temp)).await?;
        let (from, to, target, job) = (item.from.clone(), temp.clone(), item.to.clone(), job.clone());
        let copied = tokio::task::spawn_blocking(move || {
            copy_tree(&from, &to, &job)?;
            if std::fs::symlink_metadata(&target).is_ok() {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            std::fs::rename(&to, &target)
        })
        .await
        .map_err(|e| FilesError::Internal(e.into()))?;
        if let Err(error) = copied {
            remove(&temp).await.ok();
            self.remember_copy(None).await?;
            return Err(error.into());
        }
        self.remember_copy(None).await?;
        db::paths::relocate(&self.db, &item.from, &item.to).await?;
        // The copy is complete: a leftover is no reason to fail.
        if let Err(error) = remove(&item.from).await {
            tracing::warn!("cannot delete {} once copied: {error}", item.from.display());
        }
        Ok(())
    }

    async fn remember_copy(&self, temp: Option<&Path>) -> Result<()> {
        // One copy per move, and moves are rare: the list is rebuilt from what is running.
        let mut pending = self.pending_copies.lock().await;
        match temp {
            Some(temp) => pending.push(temp.to_string_lossy().into_owned()),
            None => pending.retain(|temp| Path::new(temp).exists()),
        }
        let json = serde_json::to_string(&*pending).unwrap_or_default();
        Ok(db::kv_set(&self.db, PENDING_COPIES, &json).await?)
    }

    /// Deletes the copies a crash or a restart interrupted: the originals are still there.
    pub(super) async fn clean_copies(&self) -> anyhow::Result<()> {
        let Some(json) = db::kv_get(&self.db, PENDING_COPIES).await? else { return Ok(()) };
        for temp in serde_json::from_str::<Vec<PathBuf>>(&json).unwrap_or_default() {
            if name_of(&temp).starts_with(MOVE_PREFIX) && temp.exists() {
                tracing::info!("deleting the interrupted copy {}", temp.display());
                remove(&temp).await.ok();
            }
        }
        db::kv_set(&self.db, PENDING_COPIES, "[]").await
    }

    async fn settle_place(&self, place: Place) -> Result<()> {
        let update = PackageUpdate {
            category_id: Some(Some(place.category_id)),
            dest_dir: Some(Some(place.dir.to_string_lossy().into_owned())),
            ..Default::default()
        };
        db::packages::update(&self.db, place.package_id, update).await?;
        // The folders left empty: the package's, then the show's.
        let mut left = place.from.filter(|from| *from != place.dir);
        while let Some(dir) = left {
            if self.is_root(&dir).await? || self.locate(&dir.to_string_lossy()).await.is_err() {
                break;
            }
            storage::remove_empty_dirs(&dir).await;
            if dir.exists() {
                break;
            }
            left = dir.parent().map(Path::to_path_buf);
        }
        self.events.history_changed();
        Ok(())
    }

    fn files_changed(&self) {
        self.events.emit("files", serde_json::json!({ "moves": self.moves.list() }));
    }

    // ----- folders --------------------------------------------------------------------------

    /// The user's folders: the download root, then the categories elsewhere or below it.
    pub async fn file_roots(&self) -> Result<Vec<Root>> {
        let root = &self.config.download_root;
        let mut roots: Vec<Root> = Vec::new();
        for category in db::categories::list(&self.db).await? {
            let path = plain(&storage::category_path(root, &category));
            if !roots.iter().any(|r| r.path == path) {
                let missing = storage::missing_mount(root, &category).await.is_some();
                roots.push(Root { name: Some(category.name), path, missing });
            }
        }
        let path = plain(root);
        if !roots.iter().any(|r| r.path == path) {
            roots.insert(0, Root { name: None, path, missing: false });
        }
        Ok(roots)
    }

    /// Whether `path` is one of the user's folders, or contains one.
    async fn is_root(&self, path: &Path) -> Result<bool> {
        Ok(self.file_roots().await?.iter().any(|r| r.path.starts_with(path)))
    }

    /// A path sent by the interface, once sure that it is inside one of the user's folders, links on
    /// the disk included, and not Rustload's own. The last component may not exist.
    async fn locate(&self, raw: &str) -> Result<PathBuf> {
        let outside = || FilesError::Outside(raw.to_owned());
        let path = plain(Path::new(raw));
        if path.components().any(|c| c == Component::ParentDir) || raw.contains('\0') {
            return Err(outside());
        }
        let roots = self.file_roots().await?;
        let root = roots.iter().find(|r| path.starts_with(&r.path)).ok_or_else(outside)?;
        let below = path.strip_prefix(&root.path).unwrap_or(&path);
        if below.components().any(|c| is_own(&c.as_os_str().to_string_lossy())) {
            return Err(outside());
        }
        // A link is handled as such: only the folder it is in has to be inside.
        let folder = if path == root.path { path.clone() } else { path.parent().unwrap_or(&path).to_path_buf() };
        self.check_inside(folder, &roots, raw).await?;
        if storage::in_config_dir(&self.config, &path).await {
            return Err(outside());
        }
        Ok(path)
    }

    async fn check_inside(&self, folder: PathBuf, roots: &[Root], raw: &str) -> Result<()> {
        let roots: Vec<PathBuf> = roots.iter().map(|r| r.path.clone()).collect();
        let real = tokio::task::spawn_blocking(move || {
            let real = folder.canonicalize().ok()?;
            Some(roots.iter().filter_map(|r| r.canonicalize().ok()).any(|root| real.starts_with(root)))
        });
        match real.await.map_err(|e| FilesError::Internal(e.into()))? {
            Some(true) => Ok(()),
            Some(false) => Err(FilesError::Outside(raw.to_owned())),
            None => Err(FilesError::NotFound(raw.to_owned())),
        }
    }

    /// A folder to look or write into: a link has to lead inside too.
    async fn locate_folder(&self, raw: &str) -> Result<PathBuf> {
        let path = self.locate(raw).await?;
        self.check_inside(path.clone(), &self.file_roots().await?, raw).await?;
        if path.is_dir() { Ok(path) } else { Err(FilesError::NotFound(raw.to_owned())) }
    }

    async fn locate_existing(&self, raw: &str) -> Result<PathBuf> {
        let path = self.locate(raw).await?;
        match tokio::fs::symlink_metadata(&path).await {
            Ok(_) => Ok(path),
            Err(_) => Err(FilesError::NotFound(raw.to_owned())),
        }
    }

    /// Refuses what a download or a move still needs. `followed`: Sonarr and Radarr count too.
    async fn check_free(&self, path: &Path, followed: bool) -> Result<()> {
        if self.is_root(path).await? {
            return Err(FilesError::Root);
        }
        let user = db::paths::user_of(&self.db, path, followed).await?;
        match user.or_else(|| self.moves.uses(path)) {
            Some(name) => Err(FilesError::Busy(name)),
            None => Ok(()),
        }
    }

    /// The content of a folder, sub-folders first.
    pub async fn browse(&self, raw: &str) -> Result<(PathBuf, Vec<Entry>)> {
        let path = self.locate_folder(raw).await?;
        let (dir, config_dir) = (path.clone(), self.config.config_dir.clone());
        let entries = tokio::task::spawn_blocking(move || list(&dir, &config_dir))
            .await
            .map_err(|e| FilesError::Internal(e.into()))??;
        Ok((path, entries))
    }

    pub async fn create_folder(&self, parent: &str, name: &str) -> Result<PathBuf> {
        let parent = self.locate_folder(parent).await?;
        let path = parent.join(checked_name(name)?);
        self.locate(&path.to_string_lossy()).await?;
        match tokio::fs::create_dir(&path).await {
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(FilesError::Taken(name_of(&path))),
            Err(error) => Err(error.into()),
            Ok(()) => {
                self.files_changed();
                Ok(path)
            }
        }
    }

    pub async fn rename_path(&self, raw: &str, name: &str) -> Result<PathBuf> {
        let from = self.locate_existing(raw).await?;
        self.check_free(&from, true).await?;
        let to = from.with_file_name(checked_name(name)?);
        if to == from {
            return Ok(from);
        }
        self.locate(&to.to_string_lossy()).await?;
        if is_taken(&from, &to) {
            return Err(FilesError::Taken(name_of(&to)));
        }
        tokio::fs::rename(&from, &to).await?;
        db::paths::relocate(&self.db, &from, &to).await?;
        self.events.history_changed();
        self.files_changed();
        Ok(to)
    }

    /// Deletes files and folders for good.
    pub async fn delete_paths(&self, paths: &[String]) -> Result<()> {
        let mut checked = Vec::new();
        for raw in paths {
            let path = self.locate_existing(raw).await?;
            self.check_free(&path, false).await?;
            checked.push(path);
        }
        for path in checked {
            match remove(&path).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error.into()),
                _ => tracing::info!("deleted {}", path.display()),
            }
        }
        self.files_changed();
        Ok(())
    }
}

fn checked_name(name: &str) -> Result<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(FilesError::InvalidName);
    }
    Ok(naming::sanitize(name))
}

fn is_plain(component: Component<'_>) -> bool {
    matches!(component, Component::Normal(_))
}

/// Without trailing or doubled separators, as paths are compared with those of the database.
fn plain(path: &Path) -> PathBuf {
    path.components().collect()
}

fn list(dir: &Path, config_dir: &Path) -> io::Result<Vec<Entry>> {
    let config_dir = config_dir.canonicalize().ok();
    let mut entries = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // Follows links: a link to a folder opens like one, if it leads somewhere allowed.
        let metadata = entry.path().metadata().or_else(|_| entry.metadata());
        let (Ok(metadata), false) = (metadata, is_own(&name)) else { continue };
        if metadata.is_dir() && config_dir.is_some() && entry.path().canonicalize().ok() == config_dir {
            continue;
        }
        let modified = metadata.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok());
        entries.push(Entry {
            kind: if metadata.is_dir() { EntryKind::Folder } else { EntryKind::File },
            path: entry.path(),
            size: metadata.is_file().then_some(metadata.len()),
            modified: modified.map(|d| d.as_secs()),
            name,
        });
    }
    entries.sort_by_cached_key(|e| (e.kind, e.name.to_lowercase()));
    Ok(entries)
}

/// The files yt-dlp saved next to a video (`Title [id].fr.vtt`).
async fn companions(video: &Path) -> Vec<PathBuf> {
    let (Some(dir), name) = (video.parent(), name_of(video)) else { return Vec::new() };
    let prefix = format!("{}.", naming::split_extension(&name).0);
    let mut found = Vec::new();
    let Ok(mut entries) = tokio::fs::read_dir(dir).await else { return found };
    while let Ok(Some(entry)) = entries.next_entry().await {
        let other = entry.file_name().to_string_lossy().into_owned();
        if other != name && other.starts_with(&prefix) && media::is_companion(&other) {
            found.push(entry.path());
        }
    }
    found
}

async fn rename_companions(from: &Path, to: &Path) {
    // `from` is gone, its companions are found by its name.
    let (old, new) = (name_of(from), name_of(to));
    let (old, new) = (naming::split_extension(&old).0, naming::split_extension(&new).0);
    for path in companions(from).await {
        let target = path.with_file_name(format!("{new}{}", &name_of(&path)[old.len()..]));
        if is_taken(&path, &target) {
            continue;
        }
        if let Err(error) = tokio::fs::rename(&path, &target).await {
            tracing::warn!("cannot rename {}: {error}", path.display());
        }
    }
}

/// Deletes a file, a folder with its content, or a link without following it.
async fn remove(path: &Path) -> io::Result<()> {
    if tokio::fs::symlink_metadata(path).await?.is_dir() {
        tokio::fs::remove_dir_all(path).await
    } else {
        tokio::fs::remove_file(path).await
    }
}

fn tree_size(path: &Path) -> u64 {
    let Ok(metadata) = path.symlink_metadata() else { return 0 };
    if !metadata.is_dir() {
        return metadata.len();
    }
    std::fs::read_dir(path).map(|entries| entries.flatten().map(|e| tree_size(&e.path())).sum()).unwrap_or(0)
}

fn copy_tree(from: &Path, to: &Path, job: &Move) -> io::Result<()> {
    let metadata = from.symlink_metadata()?;
    if metadata.is_dir() {
        std::fs::create_dir(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()), job)?;
        }
        return Ok(());
    }
    if metadata.is_symlink() {
        #[cfg(unix)]
        return std::os::unix::fs::symlink(std::fs::read_link(from)?, to);
        #[cfg(not(unix))]
        return Err(io::Error::new(io::ErrorKind::Unsupported, "links cannot go to another disk"));
    }
    copy_file(from, to, &metadata, job)
}

fn copy_file(from: &Path, to: &Path, metadata: &std::fs::Metadata, job: &Move) -> io::Result<()> {
    use io::{Read, Write};
    let mut source = std::fs::File::open(from)?;
    let mut copy = std::fs::File::create_new(to)?;
    let mut buffer = vec![0; 1024 * 1024];
    loop {
        if job.cancel.is_cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "stopped"));
        }
        let read = source.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        copy.write_all(&buffer[..read])?;
        job.done.fetch_add(read as u64, Ordering::Relaxed);
    }
    // Some network shares keep neither.
    let _ = copy.set_permissions(metadata.permissions());
    if let Ok(modified) = metadata.modified() {
        let _ = copy.set_modified(modified);
    }
    // On the disk before the original goes.
    copy.sync_all()
}

#[cfg(test)]
#[path = "files_tests.rs"]
mod tests;
