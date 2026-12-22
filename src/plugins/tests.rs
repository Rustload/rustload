use std::net::SocketAddr;

use axum::{
    Json, Router,
    body::Bytes,
    http::{HeaderMap, Method, Uri},
    response::{IntoResponse, Redirect, Response},
    routing::{any, get},
};
use url::Url;

use super::*;
use crate::{
    db::{categories::CategoryInput, packages::PackageUpdate},
    engine::{
        Engine,
        intake::{self, AddOptions},
    },
    hosters::HosterError,
    testing,
};

// ----- sandbox ----------------------------------------------------------------------------------

async fn run_for(limit: Duration, body: &str, rules: Rules) -> Result<Value, String> {
    testing::install_tls();
    let script = Script { id: "p".into(), source: format!("export default {{ async test(ctx) {{ {body} }} }}").into() };
    let network = Network::new(rules, "test".into(), vec!["s3cret".into()]);
    let call = Call { hook: "test", args: Vec::new(), settings: json!({}), packages: Value::Null, network };
    runtime::call(script, call, limit, CancellationToken::new()).await
}

async fn run(body: &str) -> Result<Value, String> {
    run_for(Duration::from_secs(20), body, Rules::default()).await
}

#[tokio::test]
async fn stops_plugins_that_never_end() {
    for body in [
        "for (;;) {}",
        "for (;;) await null",
        "for (;;) try { for (;;) {} } catch {}",
        "/(a+)+$/.test('a'.repeat(60) + 'b')",
    ] {
        assert_eq!(run(body).await.unwrap_err(), "the plugin used too much processor time", "{body}");
    }
    for body in ["await new Promise(() => {})", "await ctx.sleep(60000)"] {
        let stopped = run_for(Duration::from_secs(1), body, Rules::default()).await;
        assert_eq!(stopped.unwrap_err(), "the plugin took more than 1 seconds", "{body}");
    }
}

#[tokio::test]
async fn limits_the_memory_and_the_stack() {
    for body in [
        "const all = []; for (;;) all.push('x'.repeat(100000) + all.length)",
        "let text = 'x'; for (;;) text += text",
        "const all = []; for (;;) all.push({ a: [1, 2, 3] })",
        "return new Uint8Array(64 * 1024 * 1024).length",
        "return new Array(1e8).fill({}).length",
    ] {
        let error = run(body).await.unwrap_err();
        assert!(error.contains("out of memory") || error.contains("string too long"), "{body}: {error}");
    }
    let error = run("const deep = () => deep() + 1; return deep()").await.unwrap_err();
    assert!(error.contains("stack"), "{error}");
}

#[tokio::test]
async fn gives_access_to_nothing_else() {
    let globals = "return ['process', 'require', 'std', 'os', 'fetch', 'Deno'].filter((name) => name in globalThis)";
    assert_eq!(run(globals).await.unwrap(), json!([]));
    for module in ["fs", "std", "os", "./other.js", "file:///etc/passwd"] {
        assert!(run(&format!("await import('{module}')")).await.is_err(), "{module}");
    }
}

#[tokio::test]
async fn explains_errors() {
    assert_eq!(run("throw new Error('no such file')").await.unwrap_err(), "no such file");
    assert_eq!(run("throw 'text'").await.unwrap_err(), "text");
    assert_eq!(run("\n\nmissing()").await.unwrap_err(), "ReferenceError: missing is not defined (line 3)");
    let error = run("return (").await.unwrap_err();
    assert!(error.starts_with("SyntaxError: ") && error.ends_with("(line 1)"), "{error}");
    assert_eq!(run("return undefined").await.unwrap(), Value::Null);
}

#[tokio::test]
async fn contacts_only_its_hosts() {
    let echo = |method: Method, headers: HeaderMap, body: String| async move {
        let kind = headers.get("content-type").map(|kind| kind.to_str().unwrap().to_owned());
        Json(json!({ "method": method.as_str(), "type": kind, "x": headers["x-test"].to_str().unwrap(), "body": body }))
    };
    let port = Arc::new(std::sync::OnceLock::<u16>::new());
    let elsewhere = port.clone();
    let app = Router::new()
        .route("/echo", any(echo))
        .route("/missing", get(|| async { (axum::http::StatusCode::NOT_FOUND, "gone") }))
        .route("/big", get(|| async { vec![b'x'; 5 * 1024 * 1024] }))
        .route("/inside", get(|| async { Redirect::temporary("/missing") }))
        .route(
            "/outside",
            get(move || async move {
                Redirect::temporary(&format!("http://localhost:{}/missing", elsewhere.get().unwrap()))
            }),
        );
    let server = testing::spawn(app).await;
    port.set(server.port()).unwrap();
    let rules = Rules { domains: vec!["localhost".into(), "10.0.0.1".into()], trusted: vec!["127.0.0.1".into()] };
    let run = |body: String| run_for(Duration::from_secs(20), Box::leak(body.into_boxed_str()), rules.clone());

    let answer = run(format!(
        "const r = await ctx.fetch('http://{server}/echo', {{ method: 'PUT', headers: {{ 'X-Test': 1 }}, body: {{ a: 'é' }} }})
         return {{ ok: r.ok, status: r.status, type: r.headers['content-type'], echo: await r.json() }}"
    ));
    let echo = json!({ "method": "PUT", "type": "application/json", "x": "1", "body": "{\"a\":\"é\"}" });
    assert_eq!(answer.await.unwrap(), json!({ "ok": true, "status": 200, "type": "application/json", "echo": echo }));

    let answer =
        run(format!("const r = await ctx.fetch('http://{server}/inside'); return [r.ok, r.url, await r.text()]"));
    assert_eq!(answer.await.unwrap(), json!([false, format!("http://{server}/missing"), "gone"]));
    let error = run(format!("await ctx.fetch('http://{server}/big')")).await.unwrap_err();
    assert!(error.contains("large"), "{error}");

    // Redirected to a host of the list that is not public, then hosts and schemes out of the list.
    for url in [
        format!("http://{server}/outside"),
        format!("http://localhost:{}/missing", server.port()),
        "http://10.0.0.1/".into(),
        "https://example.com/".into(),
        "file:///etc/passwd".into(),
    ] {
        let error = run(format!("await ctx.fetch('{url}')")).await.unwrap_err();
        assert!(error.contains("not allowed to contact"), "{url}: {error}");
    }
}

// ----- plugins of an engine ---------------------------------------------------------------------

pub(super) async fn enable(engine: &Engine, id: &str, settings: Value) -> Result<Entry, PluginError> {
    let settings = settings.as_object().unwrap().clone();
    engine.plugins.update(id, Update { enabled: Some(true), settings }).await
}

/// A server recording requests as `METHOD /path?query auth body`.
#[derive(Clone, Default)]
pub(super) struct Recorder(Arc<Mutex<Vec<String>>>);

impl Recorder {
    pub(super) async fn serve(
        &self,
        answer: impl Fn(&Method, &str) -> Response + Clone + Send + Sync + 'static,
    ) -> SocketAddr {
        let requests = self.0.clone();
        let handler = move |method: Method, uri: Uri, headers: HeaderMap, body: Bytes| async move {
            let auth = ["authorization", "x-emby-token", "x-plex-token", "x-api-key", "x-nd-authorization"]
                .iter()
                .find_map(|name| headers.get(*name));
            let auth = auth.map_or("-", |value| value.to_str().unwrap());
            let line = format!("{method} {uri} {auth} {}", String::from_utf8_lossy(&body));
            requests.lock().unwrap().push(line.trim().to_owned());
            answer(&method, uri.path())
        };
        testing::spawn(Router::new().fallback(handler)).await
    }

    pub(super) fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }

    /// Waits for `count` requests.
    async fn wait(&self, count: usize) -> Vec<String> {
        for _ in 0..200 {
            if self.0.lock().unwrap().len() >= count {
                break;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        self.take()
    }
}

/// A package of one link, in `dir`.
async fn package(engine: &Engine, name: &str, dir: Option<&str>) -> PackageRow {
    let options = AddOptions { name: Some(name.into()), paused: Some(true), ..Default::default() };
    let id = intake::add_links(engine, &["https://example.com/Show.S02E01.mkv".into()], &options).await.unwrap();
    if let Some(dir) = dir {
        let update =
            PackageUpdate { dest_dir: Some(Some(dir.into())), category_id: Some(Some(1)), ..Default::default() };
        db::packages::update(&engine.db, id, update).await.unwrap();
    }
    db::packages::get(&engine.db, id).await.unwrap().unwrap()
}

async fn finish(engine: &Engine, name: &str, dir: &str) {
    let package = package(engine, name, Some(dir)).await;
    let files = db::downloads::list_by_package(&engine.db, package.id).await.unwrap();
    engine.plugins.package_event(&package, &files, NotificationEvent::PackageFinished, None).await;
}

#[tokio::test]
async fn package_hooks_receive_the_package() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let recorder = Recorder::default();
    let server = recorder.serve(|_, _| "ok".into_response()).await;
    let source = "export default { id: 'hook', name: 'Hook', settings: [{ key: 'url', label: 'URL', type: 'url' }],
        async onFinished(pkg, ctx) { await ctx.fetch(ctx.settings.url, { method: 'POST', body: ['ok', pkg, ctx.packages.length] }) },
        async onFailed(pkg, ctx) { await ctx.fetch(ctx.settings.url, { method: 'POST', body: ['ko', pkg.error] }) } }";
    engine.plugins.install(source.into()).await.unwrap();
    finish(&engine, "Ignored", "/d").await;
    enable(&engine, "hook", json!({ "url": format!("http://{server}/h") })).await.unwrap();

    let package = package(&engine, "Show", Some("/d/Show")).await;
    let files = db::downloads::list_by_package(&engine.db, package.id).await.unwrap();
    engine.plugins.package_event(&package, &files, NotificationEvent::PackageFinished, None).await;
    let requests = recorder.wait(1).await;
    let body: Value = serde_json::from_str(requests[0].strip_prefix("POST /h - ").unwrap()).unwrap();
    let link = "https://example.com/Show.S02E01.mkv";
    let expected = json!({
        "id": package.id, "name": "Show", "status": "completed", "dir": "/d/Show", "folder": "Downloads",
        "external": false, "size": 0,
        "error": null, "files": [{ "name": "Show.S02E01.mkv", "path": null, "size": null }], "links": [link],
    });
    assert_eq!(body, json!(["ok", expected, 1]));

    engine.plugins.package_event(&package, &files, NotificationEvent::ExtractFailed, Some("bad password")).await;
    assert_eq!(recorder.wait(1).await, [r#"POST /h - ["ko","bad password"]"#]);
}

#[tokio::test]
async fn organize_chooses_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let root = engine.config.download_root.clone();
    let series = CategoryInput {
        name: "Series".into(),
        path: "series".into(),
        extensions: Vec::new(),
        is_default: false,
        pattern: String::new(),
        kind: String::new(),
        layout: String::new(),
    };
    db::categories::insert(&engine.db, &series).await.unwrap();
    let place = async |answer: &str| {
        let source = format!("export default {{ id: 'sort', name: 'Sort', organize(pkg) {{ {answer} }} }}");
        engine.plugins.install(source).await.unwrap();
        enable(&engine, "sort", json!({})).await.unwrap();
        let package = package(&engine, "P", None).await;
        let dir = engine.package_dir(package.id, None).await.unwrap();
        dir.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/")
    };
    assert_eq!(place("return null").await, "P");
    assert_eq!(place("return { folder: 'series', path: 'Show/Season 2' }").await, "series/Show/Season 2/P");
    assert_eq!(place("return { path: pkg.files[0].name.split('.')[1] }").await, "S02E01/P");
    // Out of the category, a folder that does not exist, and errors.
    assert_eq!(place("return { folder: 'Series', path: '../../../etc/./x:y' }").await, "series/etc/x_y/P");
    assert_eq!(place("return { folder: 'Nope', path: 'x' }").await, "P");
    assert_eq!(place("return 'text'").await, "P");
    assert_eq!(place("for (;;) {}").await, "P");
    assert_eq!(engine.plugins.last_error("sort").unwrap(), "the plugin used too much processor time");
    assert_eq!(place("return null").await, "P");
    assert_eq!(engine.plugins.last_error("sort"), None);
}

#[tokio::test]
async fn plugins_handle_links() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let source = r#"export default { id: 'host', name: 'My host', matches: [/^https:\/\/host\.example\//],
        resolve(url) {
          if (url.endsWith('/gone')) return null
          if (url.endsWith('/down')) throw new Error('maintenance')
          if (url.endsWith('/local')) return { url: 'http://127.0.0.1/admin' }
          return { url: 'https://cdn.example/f', filename: 'f.zip', size: 42, headers: { Referer: url } }
        },
        expand(url) {
          return url.endsWith('/folder') ? { name: 'F', files: [{ url: 'https://host.example/1', name: 'a', size: 1, dir: 'd' }] } : null
        } }"#;
    engine.plugins.install(source.into()).await.unwrap();
    assert!(engine.hosters.find("https://host.example/file").is_none());
    enable(&engine, "host", json!({})).await.unwrap();
    assert!(engine.hosters.find("https://host.example.org/file").is_none());
    // Before the one that tries links of any domain looking like a Nextcloud share.
    let share = engine.hosters.find("https://host.example/s/YggdBLfdninEJX9").unwrap();
    assert_eq!(share.name(), "host");
    let hoster = engine.hosters.find("https://host.example/file").unwrap();
    assert_eq!((hoster.name(), hoster.label()), ("host", "My host"));

    let http = reqwest::Client::new();
    let resolve = |path: &str| {
        let url = Url::parse(&format!("https://host.example/{path}")).unwrap();
        let (hoster, http) = (&hoster, &http);
        async move { hoster.resolve(http, &url).await }
    };
    let link = resolve("file").await.unwrap();
    assert_eq!(
        (link.url.as_str(), link.filename.as_deref(), link.size),
        ("https://cdn.example/f", Some("f.zip"), Some(42))
    );
    assert_eq!(link.headers["referer"], "https://host.example/file");
    assert!(matches!(resolve("gone").await, Err(HosterError::Offline(_))));
    assert!(matches!(resolve("down").await, Err(HosterError::Temporary(error)) if error == "maintenance"));
    assert!(matches!(resolve("local").await, Err(HosterError::Failed(_))));

    // Through the regular intake.
    let links = ["https://host.example/folder".to_owned()];
    let id = intake::add_links(&engine, &links, &AddOptions::default()).await.unwrap();
    let files = db::downloads::list_by_package(&engine.db, id).await.unwrap();
    assert_eq!(
        (files[0].url.as_str(), files[0].rel_dir.as_str(), files[0].size),
        ("https://host.example/1", "d", Some(1))
    );
    assert_eq!(db::packages::get(&engine.db, id).await.unwrap().unwrap().name, "F");
    drop(hoster);

    engine.plugins.remove("host").await.unwrap();
    assert!(engine.hosters.find("https://host.example/file").is_none());
}

#[tokio::test]
async fn reads_the_plugins_folder() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let folder = engine.config.config_dir.join("plugins");
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, content: &str| std::fs::write(folder.join(name), content).unwrap();
    write("good.js", "export default { id: 'good', name: 'Good', test: () => 'fine' }");
    write("other.js", "export default { id: 'good', name: 'Good' }");
    write("broken.js", "export default {");
    write("loop.js", "for (;;) {}");
    write("jellyfin.js", "export default { id: 'jellyfin', name: 'Fake' }");
    write("notes.txt", "");
    engine.plugins.refresh().await.unwrap();

    let error = |id: &str| engine.plugins.get(id).unwrap().plugin.manifest.as_ref().err().cloned().unwrap_or_default();
    assert_eq!(error("good"), "");
    assert_eq!(error("other"), "the file of the plugin `good` must be named good.js");
    assert!(error("broken").starts_with("SyntaxError"), "{}", error("broken"));
    assert_eq!(error("loop"), "the plugin used too much processor time");
    assert_eq!(engine.plugins.list().len(), BUILTIN.len() + 4);
    assert!(engine.plugins.get("jellyfin").unwrap().plugin.is_builtin());
    assert!(matches!(enable(&engine, "broken", json!({})).await, Err(PluginError::Invalid(_))));
    assert_eq!(engine.plugins.test("good").await.unwrap(), "fine");

    write("good.js", "export default { id: 'good', name: 'Better', test() { throw new Error('no') } }");
    std::fs::remove_file(folder.join("loop.js")).unwrap();
    engine.plugins.refresh().await.unwrap();
    assert!(matches!(engine.plugins.test("good").await, Err(PluginError::Test(error)) if error == "no"));
    assert!(matches!(engine.plugins.get("loop"), Err(PluginError::NotFound)));
}

#[test]
fn checks_manifests() {
    let parse = |mut manifest: Value| {
        for (key, value) in [("id", json!("a")), ("name", json!("A"))] {
            manifest.as_object_mut().unwrap().entry(key).or_insert(value);
        }
        Manifest::parse(manifest)
    };
    let setting = |fields: Value| {
        let mut setting = json!({ "key": "k", "label": "K", "type": "text" });
        setting.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        parse(json!({ "settings": [setting] }))
    };
    assert!(parse(json!({ "hosts": ["example.com"] })).is_ok());
    assert!(setting(json!({ "type": "toggle", "default": true })).is_ok());
    for invalid in [
        json!({ "id": "../x" }),
        json!({ "id": "" }),
        json!({ "name": " " }),
        json!({ "hosts": ["https://example.com"] }),
        json!({ "hosts": ["com"] }),
        json!({ "homepage": "javascript:alert(1)" }),
        json!({ "matches": ["x"] }),
        json!({ "hooks": ["resolve"] }),
        json!({ "hooks": ["resolve"], "matches": ["("] }),
        json!({ "batch": 4000 }),
    ] {
        assert!(parse(invalid.clone()).is_err(), "{invalid}");
    }
    for invalid in [json!({ "type": "file" }), json!({ "type": "select" }), json!({ "type": "url", "default": "nas" })]
    {
        assert!(setting(invalid.clone()).is_err(), "{invalid}");
    }
}

#[test]
fn only_addresses_typed_by_the_user_open_the_local_network() {
    let manifest = Manifest::parse(json!({
        "id": "a", "name": "A",
        "settings": [{ "key": "url", "label": "URL", "type": "url", "default": "http://192.168.1.1/" }],
    }))
    .unwrap();
    assert!(manifest.rules(&Values::new()).trusted.is_empty());
    let stored = json!({ "url": "http://192.168.1.5:8096/x" }).as_object().unwrap().clone();
    assert_eq!(manifest.rules(&stored).trusted, ["192.168.1.5"]);
}

// ----- built-in plugins -------------------------------------------------------------------------

/// Calls `onFinished` of a built-in plugin without waiting for its batch.
pub(super) async fn announce(engine: &Engine, id: &str, dirs: &[&str]) {
    let files = json!([{ "name": "a.mkv" }]);
    announce_packages(engine, id, dirs.iter().map(|dir| json!({ "dir": dir, "files": files })).collect()).await;
}

pub(super) async fn announce_packages(engine: &Engine, id: &str, packages: Vec<Value>) {
    let entry = engine.plugins.get(id).unwrap();
    let plugin = entry.prepare(entry.active().unwrap());
    let args = vec![packages[0].clone()];
    engine.plugins.runner.call(&plugin, "onFinished", args, packages.into(), RUN_LIMIT).await.unwrap();
}

#[tokio::test]
async fn finished_packages_are_announced_together() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let recorder = Recorder::default();
    let server = recorder.serve(|_, _| Json(json!([{ "Locations": ["/media"] }])).into_response()).await;
    let source =
        include_str!("../../plugins/jellyfin.js").replace("'jellyfin'", "'copy'").replace("batch: 10", "batch: 1");
    engine.plugins.install(source).await.unwrap();
    let settings = json!({ "url": format!("http://{server}"), "key": "k3y", "paths": "/downloads=/media" });
    enable(&engine, "copy", settings).await.unwrap();
    finish(&engine, "A", "/downloads/A").await;
    finish(&engine, "B", "/downloads/B").await;
    let requests = recorder.wait(2).await;
    assert_eq!(requests.len(), 2, "{requests:?}");
    assert!(requests[1].contains("/media/A") && requests[1].contains("/media/B"), "{requests:?}");
}

#[tokio::test]
async fn refreshes_jellyfin() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let recorder = Recorder::default();
    let server = recorder
        .serve(|_, path| match path {
            "/jf/System/Info" => Json(json!({ "ServerName": "Home", "Version": "12.4.0" })).into_response(),
            "/jf/Library/VirtualFolders" => Json(json!([{ "Locations": ["/media/series"] }])).into_response(),
            _ => axum::http::StatusCode::NO_CONTENT.into_response(),
        })
        .await;
    let settings = json!({ "url": format!("http://{server}/jf/"), "key": "k3y", "paths": "/downloads = /media" });
    enable(&engine, "jellyfin", settings).await.unwrap();
    assert_eq!(engine.plugins.test("jellyfin").await.unwrap(), "Connected to Home (Jellyfin 12.4.0)");
    recorder.take();

    announce(&engine, "jellyfin", &["/downloads/series/Show"]).await;
    let auth = "MediaBrowser Token=\"k3y\"";
    let update = r#"{"Updates":[{"Path":"/media/series/Show","UpdateType":"Created"}]}"#;
    let list = format!("GET /jf/Library/VirtualFolders {auth}");
    assert_eq!(recorder.take(), [list.clone(), format!("POST /jf/Library/Media/Updated {auth} {update}")]);
    // Not a folder of the library, though its name starts like one.
    announce(&engine, "jellyfin", &["/downloads/series2/Show"]).await;
    assert_eq!(recorder.take(), [list.clone(), format!("POST /jf/Library/Refresh {auth}")]);
    // Nothing for a library, then a package Sonarr moves and announces itself.
    let dir = "/downloads/software";
    announce_packages(&engine, "jellyfin", vec![json!({ "dir": dir, "files": [{ "name": "debian.iso" }] })]).await;
    assert_eq!(recorder.take(), std::slice::from_ref(&list));
    // Beside an episode, it does not have everything scanned either.
    let show = json!({ "dir": "/downloads/series/Show", "files": [{ "name": "a.mkv" }] });
    let software = json!({ "dir": dir, "files": [{ "name": "debian.iso" }] });
    announce_packages(&engine, "jellyfin", vec![software, show]).await;
    assert_eq!(recorder.take(), [list, format!("POST /jf/Library/Media/Updated {auth} {update}")]);
    let episode = json!({ "dir": dir, "files": [{ "name": "a.mkv" }], "external": true });
    announce_packages(&engine, "jellyfin", vec![episode]).await;
    assert!(recorder.take().is_empty());
}

#[tokio::test]
async fn refreshes_emby() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let recorder = Recorder::default();
    let server = recorder
        .serve(|_, path| match path {
            "/emby/System/Info" => Json(json!({ "ServerName": "Home", "Version": "4.9" })).into_response(),
            "/emby/Library/VirtualFolders/Query" => {
                Json(json!({ "Items": [{ "Locations": ["D:\\Media"] }] })).into_response()
            }
            _ => "".into_response(),
        })
        .await;
    let settings =
        json!({ "url": format!("http://{server}/emby"), "key": "k3y", "paths": "/x = /y; /downloads = D:\\Media" });
    enable(&engine, "emby", settings).await.unwrap();
    assert_eq!(engine.plugins.test("emby").await.unwrap(), "Connected to Home (Emby 4.9)");
    recorder.take();
    announce(&engine, "emby", &["/downloads/a/b"]).await;
    let update = r#"{"Updates":[{"Path":"D:\\Media\\a\\b","UpdateType":"Created"}]}"#;
    assert_eq!(
        recorder.take(),
        [
            "GET /emby/Library/VirtualFolders/Query k3y".to_owned(),
            format!("POST /emby/Library/Media/Updated k3y {update}")
        ]
    );
}

#[tokio::test]
async fn refreshes_plex() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    let recorder = Recorder::default();
    let server = recorder
        .serve(|method, path| match path {
            "/library/sections/all" => Json(json!({ "MediaContainer": { "Directory": [
                { "key": "1", "title": "Films", "Location": [{ "id": 1, "path": "/downloads/films" }] },
                { "key": "2", "title": "Series", "Location": [{ "id": 2, "path": "/downloads/series" }] },
            ] } }))
            .into_response(),
            // As an older server does.
            "/library/sections/1/refresh" if *method == Method::POST => {
                axum::http::StatusCode::NOT_FOUND.into_response()
            }
            _ => "".into_response(),
        })
        .await;
    enable(&engine, "plex", json!({ "url": format!("http://{server}"), "token": "t0ken" })).await.unwrap();
    assert_eq!(engine.plugins.test("plex").await.unwrap(), "Connected to Plex (2 libraries)");
    recorder.take();
    announce(&engine, "plex", &["/downloads/films/A B", "/downloads/series/C"]).await;
    let list = "GET /library/sections/all t0ken";
    assert_eq!(
        recorder.take(),
        [
            list,
            "POST /library/sections/1/refresh?path=%2Fdownloads%2Ffilms%2FA%20B t0ken",
            "GET /library/sections/1/refresh?path=%2Fdownloads%2Ffilms%2FA%20B t0ken",
            "POST /library/sections/2/refresh?path=%2Fdownloads%2Fseries%2FC t0ken",
        ]
    );
    announce(&engine, "plex", &["/downloads/other"]).await;
    assert_eq!(
        recorder.take(),
        [
            list,
            "POST /library/sections/1/refresh t0ken",
            "GET /library/sections/1/refresh t0ken",
            "POST /library/sections/2/refresh t0ken",
        ]
    );
}

#[tokio::test]
async fn documented_examples_load() {
    let dir = tempfile::tempdir().unwrap();
    let engine = testing::engine(dir.path()).await;
    for document in [include_str!("../../docs/plugins.md"), include_str!("../../docs/fr/plugins.md")] {
        let blocks = document.split("```js").skip(1).map(|block| block.split("```").next().unwrap());
        let examples: Vec<&str> = blocks.filter(|block| block.contains("export default")).collect();
        assert_eq!(examples.len(), 4);
        for example in examples {
            let entry = engine.plugins.install(example.to_owned()).await.unwrap();
            let manifest = entry.plugin.manifest.as_ref().unwrap();
            if manifest.has("organize") {
                let args = vec![json!({ "name": "x", "files": [] })];
                let plugin = entry.prepare(manifest);
                let answer = engine.plugins.runner.call(&plugin, "organize", args, Value::Null, RUN_LIMIT).await;
                let path = answer.unwrap()["path"].as_str().unwrap().to_owned();
                assert_eq!(path.len(), "2026/12".len(), "{path}");
            }
        }
    }
}
