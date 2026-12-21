//! The requests of Sonarr and Radarr (`QBittorrentProxyV2`), against a debrid service that has
//! every torrent already.

use std::{
    io::Write,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use async_trait::async_trait;
use reqwest::{RequestBuilder, StatusCode, multipart};
use serde_json::{Value, json};

use super::tests::{Api, answer};
use crate::{
    db::{
        self,
        packages::{PackageUpdate, get as package},
    },
    debrid::{
        self, AccountStatus, DebridError, DebridService, HostMatcher, ProviderInfo, RemoteFile, TransferState,
        TransferStatus, Unlocked,
    },
    models::Stage,
    settings::Settings,
};

const HASH: &str = "c12fe1c06bba254a9dc9f519b335aa7c1367a88a";

fn magnet(hash: &str, name: &str) -> String {
    format!("magnet:?xt=urn:btih:{}&dn={name}&tr=udp%3A%2F%2Ftracker", hash.to_uppercase())
}

/// Every transfer is ready and holds `files`, unless `error` says otherwise.
struct Cached {
    server: String,
    files: Vec<String>,
    error: Option<String>,
    log: Arc<Mutex<Vec<String>>>,
}

impl Cached {
    fn note(&self, line: String) {
        self.log.lock().unwrap().push(line);
    }
}

#[async_trait]
impl DebridService for Cached {
    fn info(&self) -> ProviderInfo {
        debrid::provider("alldebrid").unwrap()
    }

    async fn account_status(&self) -> Result<AccountStatus, DebridError> {
        Err(DebridError::Unsupported)
    }

    async fn supported_hosts(&self) -> Result<HostMatcher, DebridError> {
        Ok(HostMatcher::default())
    }

    async fn unlock(&self, link: &str, _password: Option<&str>) -> Result<Unlocked, DebridError> {
        Ok(Unlocked { url: link.into(), filename: None, size: None, hash: None })
    }

    async fn add_magnet(&self, magnet: &str) -> Result<String, DebridError> {
        if magnet.contains("Refused") {
            return Err(DebridError::LinkDown("not allowed".into()));
        }
        self.note("magnet".into());
        Ok("42".into())
    }

    async fn add_torrent(&self, file_name: &str, _data: Vec<u8>) -> Result<String, DebridError> {
        self.note(format!("torrent {file_name}"));
        Ok("42".into())
    }

    async fn transfer_status(&self, _id: &str) -> Result<TransferStatus, DebridError> {
        Ok(TransferStatus {
            state: if self.error.is_some() { TransferState::Error } else { TransferState::Ready },
            status_text: self.error.clone().unwrap_or_default(),
            name: Some("a name of the service".into()),
            size: Some(10),
            progress: 1.0,
            speed: 0,
            seeders: None,
        })
    }

    async fn transfer_files(&self, _id: &str) -> Result<Vec<RemoteFile>, DebridError> {
        let file = |path: &String| RemoteFile {
            path: path.clone(),
            size: None,
            link: format!("{}/{}", self.server, path.rsplit('/').next().unwrap()),
        };
        Ok(self.files.iter().map(file).collect())
    }

    async fn delete_transfer(&self, id: &str) -> Result<(), DebridError> {
        self.note(format!("delete {id}"));
        Ok(())
    }
}

/// Rustload with the setting on, a debrid account, and the application's session.
struct Arr {
    api: Api,
    cookie: String,
    log: Arc<Mutex<Vec<String>>>,
}

impl Arr {
    async fn start(files: &[&str], error: Option<&str>) -> Self {
        let api = Api::start(|_, _| {}).await;
        enable(&api, |_| {}).await;
        let log = Arc::default();
        let service = Cached {
            server: file_server().await,
            files: files.iter().map(|f| (*f).to_owned()).collect(),
            error: error.map(str::to_owned),
            log: Arc::clone(&log),
        };
        api.state.engine.debrid.add_for_tests(Arc::new(service)).await;
        let cookie = login(&api, &api.api_key()).await.1.expect("logged in");
        Self { api, cookie, log }
    }

    /// Lets the engine work.
    fn run(&self) {
        tokio::spawn(self.api.state.engine.clone().run());
    }

    async fn get(&self, path: &str) -> (u16, Value) {
        answer(get(&self.api, path).header("cookie", &self.cookie)).await
    }

    /// Status and text of the answer.
    async fn post(&self, path: &str, form: &[(&str, &str)]) -> (u16, String) {
        text(post(&self.api, path).header("cookie", &self.cookie).form(form)).await
    }

    async fn torrents(&self, category: &str) -> Vec<Value> {
        let (status, torrents) = self.get(&format!("/torrents/info?category={category}")).await;
        assert_eq!(status, 200);
        torrents.as_array().unwrap().clone()
    }

    async fn wait_for(&self, category: &str, state: &str) -> Value {
        for _ in 0..200 {
            let torrents = self.torrents(category).await;
            if torrents[0]["state"] == state {
                return torrents[0].clone();
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("never `{state}`: {:?}", self.torrents(category).await);
    }

    fn root(&self) -> PathBuf {
        self.api.state.config.download_root.clone()
    }
}

async fn enable(api: &Api, change: impl FnOnce(&mut Settings)) {
    let settings = &api.state.engine.settings;
    settings.modify(|s| (s.integrations.arr.enabled = true, change(s)).1).await.unwrap();
}

fn get(api: &Api, path: &str) -> RequestBuilder {
    // Without the header of the interface.
    api.http.get(format!("http://{}/api/v2{path}", api.state.address))
}

fn post(api: &Api, path: &str) -> RequestBuilder {
    api.http.post(format!("http://{}/api/v2{path}", api.state.address))
}

async fn text(request: RequestBuilder) -> (u16, String) {
    let response = request.send().await.unwrap();
    (response.status().as_u16(), response.text().await.unwrap())
}

/// Text of the answer, and the session cookie.
async fn login(api: &Api, password: &str) -> (String, Option<String>) {
    let request = post(api, "/auth/login").form(&[("username", "sonarr"), ("password", password)]);
    let response = request.send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let cookie = response.headers().get("set-cookie").map(|c| c.to_str().unwrap().split(';').next().unwrap().into());
    (response.text().await.unwrap(), cookie)
}

/// `episode.zip` holds `episode.mkv`; any other name is a plain file.
async fn file_server() -> String {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    zip.start_file("episode.mkv", zip::write::SimpleFileOptions::default()).unwrap();
    zip.write_all(b"video").unwrap();
    let archive = zip.finish().unwrap().into_inner();
    let app = axum::Router::new().fallback(move |uri: axum::http::Uri| {
        let data = if uri.path().ends_with(".zip") { archive.clone() } else { b"data".to_vec() };
        async { ([("content-type", "application/octet-stream")], data) }
    });
    crate::testing::serve(app).await
}

#[tokio::test]
async fn sonarr_downloads_imports_and_removes_an_episode() {
    let arr = Arr::start(&["Show.S01E01/episode.zip", "Show.S01E01/Subs/en.srt"], None).await;
    let root = arr.root();

    // "Test": versions, preferences, category, list.
    let version = text(get(&arr.api, "/app/webapiVersion").header("cookie", &arr.cookie)).await;
    assert_eq!(version, (200, "2.9.3".into()));
    let preferences = arr.get("/app/preferences").await.1;
    assert_eq!((&preferences["dht"], &preferences["max_ratio_enabled"]), (&json!(true), &json!(false)));
    assert_eq!(preferences["save_path"], root.to_str().unwrap());
    assert!(arr.get("/torrents/categories").await.1.get("tv-sonarr").is_none());
    assert_eq!(arr.post("/torrents/createCategory", &[("category", "tv-sonarr")]).await.0, 200);
    let category = &arr.get("/torrents/categories").await.1["tv-sonarr"];
    assert_eq!(category["savePath"], root.join("tv-sonarr").to_str().unwrap());
    assert!(root.join("tv-sonarr").is_dir());
    assert!(arr.torrents("tv-sonarr").await.is_empty());

    // A release, with the magnet as sent by .NET (`True`, `False`).
    let link = magnet(HASH, "Show.S01E01.1080p.WEB.h264-GRP");
    let form = [("urls", link.as_str()), ("category", "tv-sonarr"), ("paused", "False"), ("ratioLimit", "1.5")];
    assert_eq!(arr.post("/torrents/add", &form).await, (200, "Ok.".into()));
    assert_eq!(arr.get(&format!("/torrents/properties?hash={HASH}")).await.0, 200);
    assert_eq!(arr.post("/torrents/topPrio", &[("hashes", HASH)]).await.0, 200);
    assert_eq!(arr.post("/torrents/setShareLimits", &[("hashes", HASH), ("ratioLimit", "1")]).await.0, 200);
    let waiting = arr.torrents("tv-sonarr").await.remove(0);
    assert_eq!((&waiting["hash"], &waiting["state"]), (&json!(HASH), &json!("metaDL")));
    assert_eq!(waiting["eta"], 8_640_000);
    assert!(arr.torrents("radarr").await.is_empty());
    // Sent again while it downloads.
    assert_eq!(arr.post("/torrents/add", &form).await.0, 409);

    arr.run();
    let done = arr.wait_for("tv-sonarr", "pausedUP").await;
    let folder = root.join("tv-sonarr").join("Show.S01E01.1080p.WEB.h264-GRP");
    assert_eq!(done["name"], "Show.S01E01.1080p.WEB.h264-GRP");
    assert_eq!(done["save_path"], root.join("tv-sonarr").to_str().unwrap());
    assert_eq!(done["content_path"], folder.to_str().unwrap());
    assert_eq!((&done["progress"], &done["amount_left"]), (&json!(1.0), &json!(0)));
    // The application removes it: ratio limit reached.
    assert_eq!((&done["ratio"], &done["ratio_limit"]), (&json!(0), &json!(0)));
    assert_eq!(std::fs::read(folder.join("episode.mkv")).unwrap(), b"video");
    assert!(folder.join("Subs/en.srt").is_file());
    let files = arr.get(&format!("/torrents/files?hash={HASH}")).await.1;
    assert_eq!(files[1]["name"], "Show.S01E01.1080p.WEB.h264-GRP/Subs/en.srt");

    // Finished: cleaning the history does not hide it from the application.
    let session = arr.api.log_in().await;
    let clear = arr.api.request(reqwest::Method::DELETE, "/api/history").header("cookie", &session);
    assert_eq!(answer(clear).await.0, 204);
    assert_eq!(arr.torrents("tv-sonarr").await.len(), 1);

    // Imported: another category, then removed with its data, extracted files included.
    let imported = [("hashes", HASH), ("category", "tv-imported")];
    assert_eq!(arr.post("/torrents/setCategory", &imported).await.0, 200);
    assert!(arr.torrents("tv-sonarr").await.is_empty());
    assert_eq!(arr.torrents("tv-imported").await[0]["content_path"], folder.to_str().unwrap());
    let upper = HASH.to_uppercase();
    assert_eq!(arr.post("/torrents/delete", &[("hashes", &upper), ("deleteFiles", "true")]).await.0, 200);
    assert!(arr.torrents("tv-imported").await.is_empty());
    assert!(!folder.exists() && root.join("tv-sonarr").is_dir());
    assert_eq!(arr.get(&format!("/torrents/properties?hash={HASH}")).await.0, 404);
    let (_, history) = answer(arr.api.get("/api/history").header("cookie", &session)).await;
    assert_eq!(history["total"], 0);
}

#[tokio::test]
async fn radarr_uploads_a_torrent_file() {
    let arr = Arr::start(&["Film.2024.mkv"], None).await;
    // Radarr with a category named like one of Rustload.
    let films = db::categories::CategoryInput {
        name: "Radarr".into(),
        path: "films".into(),
        extensions: Vec::new(),
        is_default: false,
        kind: "movies".into(),
        layout: "{title} ({year})".into(),
        pattern: String::new(),
    };
    let films = db::categories::insert(&arr.api.state.engine.db, &films).await.unwrap();
    let add = |data: Vec<u8>| {
        let form = multipart::Form::new()
            .part("torrents", multipart::Part::bytes(data).file_name("Film 2024.torrent"))
            .text("category", "radarr")
            .text("paused", "False");
        text(post(&arr.api, "/torrents/add").header("cookie", &arr.cookie).multipart(form))
    };
    let info = "d6:lengthi4e4:name13:Film.2024.mkv12:piece lengthi16384e6:pieces1:xe";
    let hash = {
        use sha1::Digest;
        hex::encode(sha1::Sha1::digest(info))
    };
    assert_eq!(add(b"<html>not found</html>".to_vec()).await.0, 415);
    assert!(arr.log.lock().unwrap().is_empty());

    // A folder left by something else: it is not shared.
    let films_dir = arr.root().join("films");
    std::fs::create_dir_all(films_dir.join("Film.2024")).unwrap();
    std::fs::write(films_dir.join("Film.2024/mine.txt"), "").unwrap();
    assert_eq!(add(format!("d8:announce3:url4:info{info}e").into_bytes()).await, (200, "Ok.".into()));
    assert_eq!(*arr.log.lock().unwrap(), ["torrent Film 2024.torrent"]);
    arr.run();
    let done = arr.wait_for("radarr", "pausedUP").await;
    assert_eq!(done["hash"], hash.as_str());
    let folder = films_dir.join("Film.2024 (2)");
    assert_eq!(done["content_path"], folder.to_str().unwrap());
    assert_eq!(done["save_path"], films_dir.to_str().unwrap());
    let engine = &arr.api.state.engine;
    let linked = db::arr::find(&engine.db, &hash).await.unwrap().unwrap();
    assert_eq!(linked.package.category_id, Some(films));

    // Sent again once finished (the file was lost): the new one takes its place.
    assert_eq!(add(format!("d8:announce3:url4:info{info}e").into_bytes()).await.1, "Ok.");
    let torrents = arr.torrents("radarr").await;
    assert_eq!(torrents.len(), 1);
    arr.wait_for("radarr", "pausedUP").await;

    // Without `deleteFiles`, they stay.
    let folder = PathBuf::from(arr.torrents("radarr").await[0]["content_path"].as_str().unwrap());
    assert_eq!(arr.post("/torrents/delete", &[("hashes", &hash)]).await.0, 200);
    assert!(folder.join("Film.2024.mkv").is_file() && films_dir.join("Film.2024/mine.txt").is_file());
    assert!(arr.torrents("radarr").await.is_empty());
}

/// A long magnet comes in a multipart form without file.
#[tokio::test]
async fn reports_what_the_debrid_service_refuses() {
    let arr = Arr::start(&[], Some("no seeders")).await;
    let link = format!("{}{}", magnet(HASH, "Old.Show"), "&tr=udp%3A%2F%2Ftracker.example".repeat(60));
    let form = || multipart::Form::new().text("urls", link.clone()).text("category", "tv");
    let add = || text(post(&arr.api, "/torrents/add").header("cookie", &arr.cookie).multipart(form()));
    assert_eq!(add().await, (200, "Ok.".into()));
    arr.run();
    let failed = arr.wait_for("tv", "error").await;
    assert_eq!(failed["progress"], 0.5);

    // Another try replaces it, once its transfer is deleted: services may reuse the id.
    assert_eq!(add().await.1, "Ok.");
    assert_eq!(*arr.log.lock().unwrap(), ["magnet", "delete 42", "magnet"]);
    arr.wait_for("tv", "error").await;
    assert_eq!(db::packages::list_queue(&arr.api.state.engine.db).await.unwrap().len(), 1);
    assert_eq!(arr.post("/torrents/delete", &[("hashes", HASH), ("deleteFiles", "true")]).await.0, 200);
    assert!(arr.torrents("tv").await.is_empty());

    // Refused at once: the application tries another release.
    for urls in [&magnet(HASH, "Refused"), "magnet:?dn=no-hash", "https://example.com/a.torrent", ""] {
        assert_eq!(arr.post("/torrents/add", &[("urls", urls)]).await, (200, "Fails.".into()), "{urls}");
    }
    assert!(db::packages::list_queue(&arr.api.state.engine.db).await.unwrap().is_empty());
}

#[tokio::test]
async fn describes_every_stage() {
    let arr = Arr::start(&[], None).await;
    let db = &arr.api.state.engine.db;
    let link = magnet(HASH, "A");
    assert_eq!(arr.post("/torrents/add", &[("urls", &link), ("stopped", "true")]).await.1, "Ok.");
    let id = db::arr::find(db, HASH).await.unwrap().unwrap().package.id;
    let describe = async || {
        let torrent = arr.get(&format!("/torrents/info?hashes={HASH}")).await.1[0].clone();
        (torrent["state"].as_str().unwrap().to_owned(), torrent["progress"].as_f64().unwrap(), torrent["eta"].clone())
    };
    assert_eq!(describe().await.0, "pausedDL");
    assert_eq!(arr.post("/torrents/resume", &[("hashes", HASH)]).await.0, 200);
    assert_eq!(describe().await.0, "metaDL");
    assert!(!package(db, id).await.unwrap().unwrap().paused);

    for (progress, speed, seeders, expected) in [
        (0.0, 0, json!(null), ("metaDL".to_owned(), 0.0, json!(8_640_000))),
        (0.2, 0, json!(0), ("stalledDL".to_owned(), 0.1, json!(8_640_000))),
        (0.5, 100, json!(3), ("downloading".to_owned(), 0.25, json!(5))),
    ] {
        let state =
            json!({ "status": "", "progress": progress, "speed": speed, "seeders": seeders, "size": 1000 }).to_string();
        let update = PackageUpdate { remote_state: Some(Some(state)), ..Default::default() };
        db::packages::update(db, id, update).await.unwrap();
        assert_eq!(describe().await, expected);
    }

    let stage = async |stage| {
        db::packages::update(db, id, PackageUpdate { stage: Some(stage), ..Default::default() }).await.unwrap();
    };
    db::downloads::insert_many(db, id, &[db::downloads::NewDownload::link("https://a.example/a.rar".into())])
        .await
        .unwrap();
    stage(Stage::Download).await;
    assert_eq!(describe().await.0, "queuedDL");
    assert_eq!(arr.post("/torrents/stop", &[("hashes", HASH)]).await.0, 200);
    assert_eq!(describe().await.0, "pausedDL");
    // Not finished until the archives are extracted.
    for next in [Stage::Verify, Stage::Extract] {
        stage(next).await;
        assert_eq!(describe().await.0, "checkingUP");
    }
    db::packages::complete(db, id, Stage::Extract, Some("wrong password")).await.unwrap();
    assert_eq!(describe().await.0, "error");
}

#[tokio::test]
async fn is_off_by_default() {
    let api = Api::start(|_, _| {}).await;
    let key = api.api_key();
    for path in ["/app/webapiVersion", "/torrents/info", "/unknown"] {
        assert_eq!(answer(get(&api, path).bearer_auth(&key)).await.0, 404, "{path}");
    }
    assert_eq!(text(post(&api, "/auth/login").form(&[("password", &key)])).await.0, 404);
}

#[tokio::test]
async fn asks_for_the_api_key() {
    // Even without the login of the interface: any web site could send these forms.
    let api = Api::start(|config, _| config.auth_enabled = false).await;
    enable(&api, |_| {}).await;
    let version = |cookie: &str| text(get(&api, "/app/webapiVersion").header("cookie", cookie));
    // What makes the applications log in.
    assert_eq!(version("").await.0, 403);
    assert_eq!(text(post(&api, "/torrents/add").form(&[("urls", "magnet:?")])).await.0, 403);
    assert_eq!(login(&api, "wrong").await, ("Fails.".into(), None));
    assert_eq!(login(&api, "").await, ("Fails.".into(), None));

    let key = api.api_key();
    let (answer, cookie) = login(&api, &key).await;
    let cookie = cookie.unwrap();
    assert_eq!(answer, "Ok.");
    assert_eq!(version(&cookie).await.0, 200);
    assert_eq!(text(get(&api, "/app/version").bearer_auth(&key)).await, (200, "v4.6.7".into()));
    assert_eq!(text(get(&api, "/app/version").bearer_auth("wrong")).await.0, 403);
    // Another site reaching this server through its own name (DNS rebinding).
    let rebound = get(&api, "/app/version").bearer_auth(&key).header("host", "evil.example.net");
    assert_eq!(text(rebound).await.0, 403);

    assert_eq!(text(post(&api, "/auth/logout").header("cookie", &cookie)).await.0, 200);
    assert_eq!(version(&cookie).await.0, 403);

    // A new key closes the sessions of the old one.
    let cookie = login(&api, &key).await.1.unwrap();
    api.state.engine.settings.regenerate_api_key().await.unwrap();
    assert_eq!(version(&cookie).await.0, 403);
    assert_eq!(login(&api, &key).await.0, "Fails.");
}

#[tokio::test]
async fn limits_wrong_keys() {
    let api = Api::start(|_, _| {}).await;
    enable(&api, |_| {}).await;
    let attempt = |key: String| text(post(&api, "/auth/login").form(&[("username", "a"), ("password", &key)]));
    let answers = futures_util::future::join_all((0..25).map(|_| attempt("wrong".into()))).await;
    assert_eq!(answers.iter().filter(|(status, _)| *status == 403).count(), 5);
    assert_eq!(attempt(api.api_key()).await.0, 403);
    // Without locking the user out of the interface.
    let login = json!({ "username": "admin", "password": "wrong password" });
    assert_eq!(answer(api.post("/api/auth/login", &login)).await.0, 401);
}

#[tokio::test]
async fn the_session_opens_nothing_else() {
    let arr = Arr::start(&[], None).await;
    let token = arr.cookie.strip_prefix("SID=").unwrap();
    for cookie in [arr.cookie.clone(), format!("rustload_session={token}")] {
        for path in ["/api/packages", "/api/history", "/api/settings", "/api/categories", "/api/events", "/api/system"]
        {
            assert_eq!(answer(arr.api.get(path).header("cookie", &cookie)).await.0, 401, "{path}");
        }
        let add = arr.api.post("/api/packages", &json!({ "links": "https://a.example/a" })).header("cookie", &cookie);
        assert_eq!(answer(add).await.0, 401);
        assert_eq!(arr.api.get("/metrics").header("cookie", &cookie).send().await.unwrap().status(), 404);
    }
    // Nor does the session of the interface open this one.
    let session = arr.api.log_in().await;
    assert_eq!(answer(get(&arr.api, "/torrents/info").header("cookie", session)).await.0, 403);
}

/// Folders come from names the application sends.
#[tokio::test]
async fn categories_stay_in_the_download_root() {
    let api = Api::start(|config, dir| config.download_root = dir.to_path_buf()).await;
    enable(&api, |_| {}).await;
    let cookie = login(&api, &api.api_key()).await.1.unwrap();
    let create =
        |name: &str| text(post(&api, "/torrents/createCategory").header("cookie", &cookie).form(&[("category", name)]));
    for name in ["", "config", "a\nb", &"x".repeat(101)] {
        assert_eq!(create(name).await.0, 409, "{name}");
    }
    assert_eq!(create("../up").await.0, 200);
    let (_, categories) = answer(get(&api, "/torrents/categories").header("cookie", &cookie)).await;
    let root = &api.state.config.download_root;
    assert_eq!(categories["../up"]["savePath"], root.join(".._up").to_str().unwrap());
    assert_eq!(categories["Downloads"]["savePath"], root.to_str().unwrap());
}
