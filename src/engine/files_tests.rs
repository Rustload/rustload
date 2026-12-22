use std::sync::Arc;

use axum::{
    Router,
    body::{Body, Bytes},
    http::header,
    response::{IntoResponse, Response},
    routing::get,
};
use tokio_util::sync::CancellationToken;

use super::*;
use crate::{
    config::Config,
    db::categories::CategoryInput,
    engine::intake::{self, AddOptions},
    models::DownloadStatus,
    testing,
};

struct Bench {
    engine: Arc<Engine>,
    dir: tempfile::TempDir,
    stop: CancellationToken,
}

impl Drop for Bench {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

impl Bench {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let stop = CancellationToken::new();
        let engine = testing::engine_with(Config::for_tests(dir.path()), stop.clone()).await;
        Self { engine, dir, stop }
    }

    fn root(&self) -> PathBuf {
        self.engine.config.download_root.clone()
    }

    async fn add(&self, links: &[String], options: AddOptions) -> i64 {
        intake::add_links(&self.engine, links, &options).await.unwrap()
    }

    async fn category(&self, name: &str, layout: &str, kind: &str) -> i64 {
        let input = CategoryInput {
            name: name.into(),
            path: name.to_lowercase(),
            extensions: vec![],
            is_default: false,
            pattern: String::new(),
            kind: kind.into(),
            layout: layout.into(),
        };
        db::categories::insert(&self.engine.db, &input).await.unwrap()
    }

    async fn package(&self, id: i64) -> PackageRow {
        db::packages::get(&self.engine.db, id).await.unwrap().unwrap()
    }

    async fn files(&self, id: i64) -> Vec<DownloadRow> {
        db::downloads::list_by_package(&self.engine.db, id).await.unwrap()
    }

    async fn wait(&self, id: i64, ready: impl Fn(&PackageRow, &[DownloadRow]) -> bool) {
        for _ in 0..400 {
            if ready(&self.package(id).await, &self.files(id).await) {
                return;
            }
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
        panic!("timed out: {:?} {:?}", self.package(id).await, self.files(id).await);
    }

    /// A package with its files on the disk, finished.
    async fn finished(&self, name: &str, files: &[&str]) -> i64 {
        let links: Vec<String> = files.iter().map(|f| format!("https://host.example/{f}")).collect();
        let id = self.add(&links, AddOptions { name: Some(name.into()), ..Default::default() }).await;
        let dir = self.engine.package_dir(id, None).await.unwrap();
        std::fs::create_dir_all(&dir).unwrap();
        for file in self.files(id).await {
            let path = dir.join(naming::from_url(&file.url).unwrap());
            std::fs::write(&path, "content").unwrap();
            let update = DownloadUpdate {
                status: Some(DownloadStatus::Completed),
                filename: Some(Some(name_of(&path))),
                path: Some(Some(path.to_string_lossy().into_owned())),
                ..Default::default()
            };
            db::downloads::update(&self.engine.db, file.id, update).await.unwrap();
        }
        assert!(db::packages::complete(&self.engine.db, id, Stage::Download, None).await.unwrap());
        id
    }
}

/// 40 pieces of 1 KiB, one every 25 ms, without ranges.
async fn slow_server() -> String {
    async fn file() -> Response {
        let pieces = futures_util::stream::unfold(0, |n| async move {
            tokio::time::sleep(Duration::from_millis(25)).await;
            (n < 40).then(|| (Ok::<_, io::Error>(Bytes::from(vec![n as u8; 1024])), n + 1))
        });
        ([(header::CONTENT_LENGTH, "40960")], Body::from_stream(pieces)).into_response()
    }
    testing::serve(Router::new().route("/{name}", get(file))).await
}

fn code<T: std::fmt::Debug>(result: Result<T>) -> String {
    result.unwrap_err().to_string()
}

#[tokio::test]
async fn renames_a_download_while_it_runs() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    let server = slow_server().await;
    let running = tokio::spawn(engine.clone().run());
    let options = AddOptions { name: Some("First".into()), create_subfolder: Some(true), ..Default::default() };
    let id = bench.add(&[format!("{server}/movie.mkv")], options).await;
    engine.wake();
    bench.wait(id, |_, files| files[0].status == DownloadStatus::Downloading).await;

    let file = bench.files(id).await[0].id;
    engine.rename_download(file, "  Heat: 1995 ").await.unwrap();
    engine.rename_package(id, "Second").await.unwrap();
    let shown = &bench.files(id).await[0];
    assert_eq!((shown.filename.as_deref(), shown.status), (Some("Heat_ 1995.mkv"), DownloadStatus::Downloading));
    // Its folder waits for the end of the download.
    assert!(bench.root().join("First").exists() && !bench.root().join("Second").exists());
    assert_eq!(
        code(engine.rename_path(bench.root().join("First").to_str().unwrap(), "x").await),
        "the download `Second` still needs it"
    );

    bench.wait(id, |package, _| package.finished_at.is_some()).await;
    let path = bench.root().join("Second/Heat_ 1995.mkv");
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 40960);
    let (package, files) = (bench.package(id).await, bench.files(id).await);
    assert_eq!(files[0].path.as_deref(), path.to_str());
    assert_eq!(files[0].original_name.as_deref(), Some("movie.mkv"));
    assert_eq!((package.dest_dir.as_deref(), package.folder_name), (bench.root().join("Second").to_str(), None));
    assert!(!bench.root().join("First").exists());

    bench.stop.cancel();
    running.await.unwrap();
}

#[tokio::test]
async fn a_renamed_file_resumes() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    let server = slow_server().await;
    let running = tokio::spawn(engine.clone().run());
    let id = bench.add(&[format!("{server}/movie.mkv")], AddOptions::default()).await;
    engine.wake();
    bench.wait(id, |_, files| files[0].status == DownloadStatus::Downloading).await;
    let before = bench.files(id).await[0].temp_path.clone();
    engine.pause_package(id).await.unwrap();
    bench.wait(id, |_, files| files[0].status == DownloadStatus::Paused).await;
    engine.rename_download(bench.files(id).await[0].id, "Other.mkv").await.unwrap();
    engine.resume_package(id).await.unwrap();
    bench.wait(id, |_, files| files[0].status == DownloadStatus::Downloading).await;
    // The same partial file: what was downloaded is not lost.
    assert_eq!(bench.files(id).await[0].temp_path, before);
    bench.wait(id, |package, _| package.finished_at.is_some()).await;
    assert!(bench.files(id).await[0].path.as_deref().unwrap().ends_with("Other.mkv"));
    bench.stop.cancel();
    running.await.unwrap();
}

#[tokio::test]
async fn renames_finished_files_and_folders() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    let id = bench.finished("Trip", &["a.mkv", "b.mkv"]).await;
    let [a, b] = bench.files(id).await.try_into().unwrap();
    let dir = bench.root().join("Trip");

    engine.rename_download(a.id, "Day 1").await.unwrap();
    assert!(dir.join("Day 1.mkv").exists() && !dir.join("a.mkv").exists());
    assert_eq!(code(engine.rename_download(b.id, "day 1").await), "`day 1.mkv` already exists");
    std::fs::write(dir.join("else.mkv"), "").unwrap();
    assert_eq!(code(engine.rename_download(b.id, "else").await), "`else.mkv` already exists");
    assert_eq!(code(engine.rename_download(b.id, " .mkv ").await), "the name is empty");
    // Another case only.
    engine.rename_download(b.id, "B").await.unwrap();
    assert!(dir.join("B.mkv").exists());

    std::fs::create_dir(bench.root().join("Taken")).unwrap();
    assert_eq!(code(engine.rename_package(id, "Taken").await), "`Taken` already exists");
    assert_eq!(bench.package(id).await.name, "Trip");
    engine.rename_package(id, "Holidays").await.unwrap();
    let moved = bench.root().join("Holidays");
    assert!(moved.join("Day 1.mkv").exists() && !dir.exists());
    assert_eq!(bench.files(id).await[0].path.as_deref(), moved.join("Day 1.mkv").to_str());

    // A folder two packages share stays.
    let first = bench.finished("Same", &["c.mkv"]).await;
    bench.finished("Same", &["d.mkv"]).await;
    engine.rename_package(first, "Alone").await.unwrap();
    assert!(bench.root().join("Same/c.mkv").exists());
}

#[tokio::test]
async fn archive_parts_keep_their_names() {
    let bench = Bench::new().await;
    let links = ["x.part1.rar", "x.part2.rar", "y.zip"].map(|f| format!("https://host.example/{f}"));
    let id = bench.add(&links, AddOptions { extract: Some(true), ..Default::default() }).await;
    let files = bench.files(id).await;
    for file in &files {
        db::downloads::record_check(&bench.engine.db, file.id, naming::from_url(&file.url).as_deref(), None, None)
            .await
            .unwrap();
    }
    assert!(matches!(bench.engine.rename_download(files[1].id, "z").await, Err(FilesError::ArchivePart)));
    bench.engine.rename_download(files[2].id, "z").await.unwrap();
    assert_eq!(bench.files(id).await[2].filename.as_deref(), Some("z.zip"));
}

#[tokio::test]
async fn moves_finished_packages() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    let shows = bench.category("Shows", "{title}/Season {season}", "").await;
    let music = bench.category("Music", "", "").await;
    let id = bench.finished("Dark.S01E02.1080p", &["dark.s01e02.mkv"]).await;
    // Unpacked there, known to nobody else.
    std::fs::write(bench.root().join("Dark.S01E02.1080p/notes.txt"), "").unwrap();

    engine.move_package(id, shows).await.unwrap();
    let season = bench.root().join("shows/Dark/Season 01");
    assert!(season.join("dark.s01e02.mkv").exists() && season.join("notes.txt").exists());
    assert!(!bench.root().join("Dark.S01E02.1080p").exists());
    let package = bench.package(id).await;
    assert_eq!((package.category_id, package.dest_dir.as_deref()), (Some(shows), season.to_str()));
    assert_eq!(bench.files(id).await[0].path.as_deref(), season.join("dark.s01e02.mkv").to_str());

    // From a folder shared with the rest of the season: its own file only.
    std::fs::write(season.join("other.mkv"), "").unwrap();
    engine.move_package(id, music).await.unwrap();
    assert!(bench.root().join("music/Dark.S01E02.1080p/dark.s01e02.mkv").exists());
    assert!(season.join("other.mkv").exists());

    let queued = bench.add(&["https://host.example/q.mkv".into()], AddOptions::default()).await;
    assert!(matches!(engine.move_package(queued, music).await, Err(FilesError::Busy(_))));
    assert!(matches!(engine.move_package(id, 99).await, Err(FilesError::NotFound(_))));
}

#[tokio::test]
async fn copies_to_another_disk() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    let id = bench.finished("Album", &["1.flac"]).await;
    let (from, to) = (bench.root().join("Album"), bench.root().join("elsewhere/Album"));
    std::fs::create_dir_all(from.join("covers")).unwrap();
    std::fs::write(from.join("covers/front.jpg"), "jpg").unwrap();
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    let job = |cancel: CancellationToken| {
        Arc::new(Move {
            id: 1,
            name: "Album".into(),
            to: to.clone(),
            paths: vec![from.clone(), to.clone()],
            done: AtomicU64::new(0),
            total: AtomicU64::new(10),
            cancel,
        })
    };
    let items = || vec![Item { from: from.clone(), to: to.clone() }];

    let stopped = CancellationToken::new();
    stopped.cancel();
    engine.clone().run_move(job(stopped), items(), None).await;
    assert!(from.join("1.flac").exists() && !to.exists());
    assert_eq!(std::fs::read_dir(to.parent().unwrap()).unwrap().count(), 0);

    let copy = job(CancellationToken::new());
    engine.clone().run_move(copy.clone(), items(), None).await;
    assert!(!from.exists());
    assert_eq!(std::fs::read(to.join("covers/front.jpg")).unwrap(), b"jpg");
    assert_eq!(copy.done.load(Ordering::Relaxed), 10);
    assert_eq!(bench.files(id).await[0].path.as_deref(), to.join("1.flac").to_str());
    assert_eq!(db::kv_get(&engine.db, PENDING_COPIES).await.unwrap().as_deref(), Some("[]"));

    // Rustload stopped in the middle of a copy.
    let left = to.with_file_name(format!("{MOVE_PREFIX}1-1"));
    std::fs::create_dir(&left).unwrap();
    db::kv_set(&engine.db, PENDING_COPIES, &serde_json::to_string(&[&left, &from]).unwrap()).await.unwrap();
    engine.clean_copies().await.unwrap();
    assert!(!left.exists());
}

#[tokio::test]
async fn manages_the_users_folders() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    bench.category("Music", "", "").await;
    let root = bench.root();
    let at = |path: &str| root.join(path).to_string_lossy().into_owned();
    for dir in ["music", "a/b"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join("a/z.txt"), "12345").unwrap();
    std::fs::write(root.join("a/x.mkv.3.rlpart"), "").unwrap();

    let (_, entries) = engine.browse(&at("a")).await.unwrap();
    let names: Vec<(&str, Option<u64>)> = entries.iter().map(|e| (e.name.as_str(), e.size)).collect();
    assert_eq!(names, [("b", None), ("z.txt", Some(5))]);

    engine.create_folder(&at("a"), "new").await.unwrap();
    assert!(matches!(engine.create_folder(&at("a"), "new").await, Err(FilesError::Taken(_))));
    engine.rename_path(&at("a/z.txt"), "y.txt").await.unwrap();
    engine.move_paths(&[at("a/y.txt"), at("a/new")], &at("music")).await.unwrap();
    assert!(root.join("music/y.txt").exists() && root.join("music/new").is_dir());
    assert!(matches!(engine.move_paths(&[at("a")], &at("a/b")).await, Err(FilesError::IntoItself)));
    engine.delete_paths(&[at("music/y.txt"), at("a")]).await.unwrap();
    assert!(!root.join("a").exists() && !root.join("music/y.txt").exists());

    // The folders themselves.
    for path in [at("music"), at("")] {
        assert!(matches!(engine.delete_paths(&[path]).await, Err(FilesError::Root)));
    }
}

#[tokio::test]
async fn stays_in_the_users_folders() {
    let bench = Bench::new().await;
    let engine = &bench.engine;
    let root = bench.root();
    let secret = bench.dir.path().join("secret");
    std::fs::create_dir_all(&secret).unwrap();
    std::fs::write(secret.join("key"), "").unwrap();
    std::fs::write(root.join("file"), "").unwrap();
    let outside = |result: Result<()>| assert!(matches!(result, Err(FilesError::Outside(_))), "{result:?}");
    let at = |path: &str| root.join(path).to_string_lossy().into_owned();
    let secret_path = secret.to_string_lossy().into_owned();
    for path in [secret_path.clone(), "/".into(), "file".into(), String::new(), at("../secret/key"), at("x.rlpart")] {
        outside(engine.browse(&path).await.map(|_| ()));
        outside(engine.delete_paths(std::slice::from_ref(&path)).await);
        outside(engine.move_paths(&[at("file")], &path).await);
        outside(engine.rename_path(&path, "x").await.map(|_| ()));
    }
    // Neither the name of a new file nor a link leads out.
    let renamed = engine.rename_path(&at("file"), "../../secret/x").await.unwrap();
    assert_eq!(renamed.parent(), Some(root.as_path()));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&secret, root.join("link")).unwrap();
        outside(engine.browse(&at("link")).await.map(|_| ()));
        outside(engine.delete_paths(&[at("link/key")]).await);
        outside(engine.create_folder(&at("link"), "x").await.map(|_| ()));
        outside(engine.move_paths(&[renamed.to_string_lossy().into_owned()], &at("link")).await);
        // Deleting the link leaves what it leads to.
        engine.delete_paths(&[at("link")]).await.unwrap();
        assert!(secret.join("key").exists() && !root.join("link").exists());
    }
}
