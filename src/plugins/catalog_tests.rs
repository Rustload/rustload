//! The catalogue, and the plugins it holds against servers answering like the real ones.

use std::path::Path;

use axum::{
    Json, Router,
    http::{StatusCode, Uri},
    response::{IntoResponse, Response},
};

use super::{
    catalog::Index,
    tests::{Recorder, announce, announce_packages, enable},
    *,
};
use crate::{config::Config, engine::Engine, testing, util::sha256_hex};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("plugins/catalog")
}

fn source(id: &str) -> String {
    std::fs::read_to_string(folder().join(format!("{id}.js"))).unwrap()
}

/// An engine with a plugin of the catalogue, turned on.
async fn with(dir: &Path, id: &str, settings: Value) -> Arc<Engine> {
    let engine = testing::engine(dir).await;
    engine.plugins.install(source(id)).await.unwrap();
    enable(&engine, id, settings).await.unwrap();
    engine
}

/// What `index.json` says is what the files say.
#[tokio::test]
async fn the_index_describes_the_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let mut ids: Vec<String> = std::fs::read_dir(folder())
        .unwrap()
        .filter_map(|entry| entry.unwrap().file_name().to_str()?.strip_suffix(".js").map(str::to_owned))
        .collect();
    ids.sort();
    let mut index = Index::default();
    for id in ids {
        let source = source(&id);
        let entry = engine.plugins.install(source.clone()).await.unwrap();
        let manifest = entry.plugin.manifest.as_ref().unwrap();
        assert_eq!(manifest.id, id);
        for text in manifest.settings.iter().map(|setting| &setting.label).chain([&manifest.description]) {
            assert!(matches!(text, Text::Translated(texts) if texts.contains_key("en") && texts.contains_key("fr")));
        }
        index.plugins.push(CatalogEntry {
            id,
            name: manifest.name.clone(),
            description: manifest.description.clone(),
            version: manifest.version.clone(),
            homepage: manifest.homepage.clone(),
            requires: None,
            sha256: sha256_hex(&source),
        });
    }
    let path = folder().join("index.json");
    let written = serde_json::to_string_pretty(&index).unwrap() + "\n";
    if std::env::var_os("UPDATE_CATALOG").is_some() {
        std::fs::write(&path, &written).unwrap();
    }
    let hint = "run `UPDATE_CATALOG=1 cargo test the_index_describes_the_plugins`, with a new version in the plugin";
    assert!(std::fs::read_to_string(path).unwrap_or_default() == written, "index.json is out of date: {hint}");
}

/// A catalogue of one plugin, whose answers the test changes.
type Shelf = Arc<Mutex<(Value, String)>>;

async fn serve(shelf: Shelf) -> String {
    let answer = move |uri: Uri| async move {
        let (index, source) = shelf.lock().unwrap().clone();
        match uri.path() {
            "/c/index.json" if index.is_null() => StatusCode::BAD_GATEWAY.into_response(),
            "/c/index.json" => Json(index).into_response(),
            "/c/hello.js" => source.into_response(),
            _ => StatusCode::NOT_FOUND.into_response(),
        }
    };
    testing::serve(Router::new().fallback(answer)).await
}

fn hello(version: &str) -> (Value, String) {
    let source = format!("export default {{ id: 'hello', name: 'Hello', version: '{version}' }}");
    let entry = |id: &str, requires: &str| {
        json!({ "id": id, "name": "Hello", "description": { "en": "Hi" }, "version": version, "homepage": null,
                "requires": requires, "sha256": sha256_hex(&source) })
    };
    let entries = [entry("hello", "2.0.0"), entry("later", "99.0.0"), entry("../hello", "2.0.0")];
    (json!({ "plugins": entries }), source)
}

#[tokio::test]
async fn installs_and_updates_from_the_catalog() {
    let dir = tempfile::tempdir().unwrap();
    let shelf: Shelf = Arc::new(Mutex::new((Value::Null, String::new())));
    let mut config = Config::for_tests(dir.path());
    config.plugin_catalog = format!("{}/c/index.json", serve(shelf.clone()).await);
    let engine = testing::engine_with(config, CancellationToken::new()).await;
    let client = engine.download_client();
    let install = async || {
        let source = engine.plugins.download_from_catalog(&client, "hello").await?;
        engine.plugins.install(source).await
    };

    let error = engine.plugins.catalog(&client).await.unwrap_err();
    assert_eq!(error.to_string(), "the catalogue is unavailable: HTTP 502 Bad Gateway");
    *shelf.lock().unwrap() = hello("1.0.0");
    let ids = async || -> Vec<String> {
        engine.plugins.catalog(&client).await.unwrap().into_iter().map(|entry| entry.id).collect()
    };
    assert_eq!(ids().await, ["hello"]);
    install().await.unwrap();
    assert!(matches!(engine.plugins.download_from_catalog(&client, "later").await, Err(PluginError::NotFound)));

    // A new version keeps the plugin on.
    enable(&engine, "hello", json!({})).await.unwrap();
    *shelf.lock().unwrap() = hello("1.0.1");
    let entry = install().await.unwrap();
    assert_eq!((entry.plugin.manifest.as_ref().unwrap().version.as_str(), entry.enabled), ("1.0.1", true));
    assert_eq!(engine.plugins.catalog(&client).await.unwrap()[0].version, "1.0.1");

    // Not the file the index describes.
    shelf.lock().unwrap().1 += " ";
    let error = install().await.err().unwrap().to_string();
    assert!(error.contains("not the expected one"), "{error}");
    // The list stays once it was read.
    shelf.lock().unwrap().0 = Value::Null;
    assert_eq!(ids().await, ["hello"]);
}

#[test]
fn compares_versions() {
    for (version, than) in [("1.0.1", "1.0.0"), ("1.10.0", "1.9.3"), ("2.0", "1.9.9"), ("1.1.0-beta", "1.0.0")] {
        assert!(is_newer(version, than) && !is_newer(than, version), "{version} {than}");
    }
    assert!(!is_newer("1.0", "1.0.0") && !is_newer("1.0.0", "1.0.0"));
}

/// Turned off and empty again, it goes back to the catalogue.
#[tokio::test]
async fn removing_a_built_in_plugin_forgets_its_settings() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    enable(&engine, "plex", json!({ "url": "http://plex", "token": "t" })).await.unwrap();
    engine.plugins.remove("plex").await.unwrap();
    let entry = engine.plugins.get("plex").unwrap();
    assert!(!entry.enabled && entry.values.is_empty());
    assert!(db::plugins::list(&engine.db).await.unwrap().is_empty());
}

fn ok(body: Value) -> Response {
    Json(body).into_response()
}

#[tokio::test]
async fn sorts_by_month() {
    let dir = tempfile::tempdir().unwrap();
    let engine = with(dir.path(), "by-month", json!({})).await;
    let entry = engine.plugins.get("by-month").unwrap();
    let ask = async |name: &str, file: &str, format: &str| {
        let mut plugin = entry.prepare(entry.plugin.manifest.as_ref().unwrap());
        plugin.settings = json!({ "format": format });
        let package = json!({ "name": name, "files": [{ "name": file }] });
        engine.plugins.runner.call(&plugin, "organize", vec![package], Value::Null, RUN_LIMIT).await.unwrap()
    };
    let now = chrono::Local::now();
    for (format, expected) in [("2026/12", "%Y/%m"), ("2026-12", "%Y-%m")] {
        assert_eq!(ask("Holiday 2025", "photos.zip", format).await["path"], now.format(expected).to_string());
    }
    for name in ["Severance.S02E01.1080p.mkv", "Show 2x05.avi", "Heat.1995.MULTi.1080p.mkv", "Show_S01E02.mkv"] {
        assert!(ask("x", name, "2026/12").await.is_null(), "{name}");
    }
}

/// Each library is scanned once for all the packages it holds, and only it.
#[tokio::test]
async fn scans_book_libraries() {
    let libraries = json!([
        { "id": "a", "name": "Books", "root": "/media/books/", "folders": ["/media/books/"] },
        { "id": "b", "name": "Other", "root": "/media/books2", "folders": ["/media/books2"] },
    ]);
    let shelves = json!({ "libraries": [
        { "id": "a", "name": "Books", "folders": [{ "fullPath": "/media/books" }] },
        { "id": "b", "name": "Other", "folders": [{ "fullPath": "/media/books2" }] },
    ] });
    for (id, list, scan, auth) in [
        ("audiobookshelf", "/api/libraries", "/api/libraries/a/scan", "Bearer k3y"),
        ("kavita", "/api/Library/libraries", "/api/Library/scan?libraryId=a", "k3y"),
        ("komga", "/api/v1/libraries", "/api/v1/libraries/a/scan", "k3y"),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let recorder = Recorder::default();
        let (libraries, shelves) = (libraries.clone(), shelves.clone());
        let server = recorder
            .serve(move |_, path| match path {
                "/api/libraries" => ok(shelves.clone()),
                "/api/authorize" => ok(json!({ "user": { "type": "root" } })),
                "/api/v2/users/me" => ok(json!({ "roles": ["ADMIN", "USER"] })),
                "/api/Library/libraries" | "/api/v1/libraries" => ok(libraries.clone()),
                _ => ().into_response(),
            })
            .await;
        let settings = json!({ "url": format!("http://{server}/"), "key": "k3y", "paths": "/downloads = /media" });
        let engine = with(dir.path(), id, settings).await;
        let message = engine.plugins.test(id).await.unwrap();
        assert!(message.starts_with("Connected to ") && message.ends_with("(Books, Other)"), "{message}");
        recorder.take();

        announce(&engine, id, &["/downloads/books/One", "/downloads/books/Two"]).await;
        assert_eq!(recorder.take(), [format!("GET {list} {auth}"), format!("POST {scan} {auth}")]);
        announce(&engine, id, &["/downloads/elsewhere"]).await;
        assert_eq!(recorder.take(), [format!("GET {list} {auth}")]);
        // Moved by Sonarr, Radarr...
        announce_packages(&engine, id, vec![json!({ "dir": "/downloads/books/x", "files": [], "external": true })])
            .await;
        assert!(recorder.take().is_empty());
    }
}

#[tokio::test]
async fn scans_the_folders_of_navidrome() {
    let dir = tempfile::tempdir().unwrap();
    let recorder = Recorder::default();
    let server = recorder
        .serve(|_, path| match path {
            "/auth/login" => ok(json!({ "username": "Bob", "isAdmin": true, "token": "jwt", "subsonicToken": "t",
                                        "subsonicSalt": "s" })),
            "/api/library" => ok(json!([{ "id": 1, "name": "Music", "path": "/music" }])),
            _ => ok(json!({ "subsonic-response": { "status": "ok" } })),
        })
        .await;
    let settings = json!({ "url": format!("http://{server}"), "user": "bob", "password": "p&ss",
                           "paths": "/downloads/music = /music" });
    let engine = with(dir.path(), "navidrome", settings).await;
    assert_eq!(engine.plugins.test("navidrome").await.unwrap(), "Connected to Navidrome (Music)");
    recorder.take();
    announce(&engine, "navidrome", &["/downloads/music/A & B/C", "/downloads/films/x"]).await;
    assert_eq!(
        recorder.take(),
        [
            r#"POST /auth/login - {"username":"bob","password":"p&ss"}"#,
            "GET /api/library Bearer jwt",
            "GET /rest/startScan?u=Bob&t=t&s=s&v=1.16.1&c=rustload&f=json&target=1%3AA%20%26%20B%2FC -",
        ]
    );
}

#[tokio::test]
async fn fires_events_in_home_assistant() {
    let dir = tempfile::tempdir().unwrap();
    let recorder = Recorder::default();
    let server = recorder
        .serve(|_, path| match path {
            "/api/config" => ok(json!({ "location_name": "Home", "version": "2026.12.3" })),
            _ => ok(json!({ "message": "fired" })),
        })
        .await;
    let settings = json!({ "url": format!("http://{server}"), "token": "t0ken" });
    let engine = with(dir.path(), "home-assistant", settings).await;
    assert_eq!(engine.plugins.test("home-assistant").await.unwrap(), "Connected to Home (Home Assistant 2026.12.3)");
    recorder.take();
    let package = json!({ "name": "Show", "dir": "/d/Show", "folder": "Series", "size": 7, "error": null,
                          "files": [{ "name": "a.mkv" }] });
    announce_packages(&engine, "home-assistant", vec![package]).await;
    let line = recorder.take().remove(0);
    let (request, body) = line.split_once('{').unwrap();
    assert_eq!(request, "POST /api/events/rustload_finished Bearer t0ken ");
    let expected = json!({ "name": "Show", "folder": "Series", "dir": "/d/Show", "size": 7, "error": null,
                           "files": ["a.mkv"] });
    assert_eq!(serde_json::from_str::<Value>(&format!("{{{body}")).unwrap(), expected);
}
