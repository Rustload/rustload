//! What tests share: local HTTP servers standing in for the services Rustload talks to, and engines
//! with an empty database.

use std::{net::SocketAddr, path::Path, sync::Arc};

use axum::Router;
use tokio_util::sync::CancellationToken;

use crate::{config::Config, db, engine::Engine, events::EventBus, settings::SettingsStore};

/// Serves `app` on a free local port.
pub async fn spawn(app: Router) -> SocketAddr {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    address
}

/// [`spawn`] returning the address as `http://127.0.0.1:<port>`.
pub async fn serve(app: Router) -> String {
    format!("http://{}", spawn(app).await)
}

/// Every client needs it, the application installs it when it starts.
pub fn install_tls() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
}

/// A client without redirects, like the one of links that may lead to the local network.
pub fn client() -> reqwest::Client {
    install_tls();
    reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build().unwrap()
}

/// An engine that keeps everything in `dir`.
pub async fn engine(dir: &Path) -> Arc<Engine> {
    engine_with(Config::for_tests(dir), CancellationToken::new()).await
}

pub async fn engine_with(config: impl Into<Arc<Config>>, stop: CancellationToken) -> Arc<Engine> {
    install_tls();
    let config = config.into();
    std::fs::create_dir_all(&config.download_root).unwrap();
    let db = db::open(&config.database_path()).await.unwrap();
    db::categories::seed_defaults(&db).await.unwrap();
    let settings = Arc::new(SettingsStore::load(db.clone()).await.unwrap());
    Engine::new(db, config, settings, Arc::new(EventBus::new()), stop).await.unwrap()
}
