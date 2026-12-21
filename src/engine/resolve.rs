//! Turns a user link into a direct download URL: pinned debrid account, then the accounts
//! supporting the host (the host's own premium account, debrid services, see
//! `DebridManager::candidates`), then a hoster (built-in or added by a plugin), then the link itself.

use std::{sync::Arc, time::Duration};

use reqwest::header::HeaderMap;

use super::{Engine, task::TaskError};
use crate::{
    checksum::FileHash,
    debrid::{DebridError, Unlocked},
    fetch::Reach,
    hosters::{Decryptor, HosterError},
    models::DownloadRow,
};

pub const DIRECT: &str = "direct";
/// Longest wait for a hoster: a silent server would keep its place in the queue forever.
const HOSTER_TIMEOUT: Duration = Duration::from_secs(90);

pub struct Resolved {
    pub url: String,
    pub filename: Option<String>,
    pub size: Option<u64>,
    /// `direct`, the debrid provider id or the name of the hoster.
    pub via: String,
    pub headers: HeaderMap,
    pub decryptor: Option<Arc<dyn Decryptor>>,
    /// Addresses the download may lead to.
    pub reach: Reach,
    /// Digest published by the provider or the hoster.
    pub hash: Option<FileHash>,
}

impl Resolved {
    fn new(url: String, filename: Option<String>, size: Option<u64>, via: &str) -> Self {
        Self {
            url,
            filename,
            size,
            via: via.to_owned(),
            headers: HeaderMap::new(),
            decryptor: None,
            reach: Reach::Any,
            hash: None,
        }
    }

    fn unlocked(unlocked: Unlocked, via: &str) -> Self {
        Self { hash: unlocked.hash, ..Self::new(unlocked.url, unlocked.filename, unlocked.size, via) }
    }

    pub fn is_direct(&self) -> bool {
        self.via == DIRECT
    }
}

pub async fn resolve(engine: &Engine, download: &DownloadRow) -> Result<Resolved, TaskError> {
    // Files of a debrid transfer must be unlocked by the account that holds the transfer.
    if let Some(account_id) = download.account_id {
        let account =
            engine.debrid.get(account_id).await.ok_or_else(|| {
                TaskError::Fatal("the debrid account holding this file is disabled or deleted".into())
            })?;
        let unlocked = engine.debrid.unlock_with(&account, &download.url, None).await.map_err(into_task_error)?;
        return Ok(Resolved::unlocked(unlocked, account.provider));
    }

    let hoster = engine.hosters.find(&download.url);
    if engine.settings.get().debrid.enabled {
        match engine.debrid.unlock(&download.url, None).await {
            Ok(Some((unlocked, account))) => return Ok(Resolved::unlocked(unlocked, account.provider)),
            Ok(None) => {}
            // No account could serve it (quota, host down...): the hoster itself may.
            Err(error) if hoster.is_some() && !matches!(error, DebridError::LinkDown(_)) => {
                tracing::info!("{}: {error}, trying without an account", download.url);
            }
            Err(error) => return Err(into_task_error(error)),
        }
    }

    if let Some(hoster) = hoster {
        let url = url::Url::parse(&download.url).map_err(|e| TaskError::Fatal(e.to_string()))?;
        let client = engine.download_client();
        let link = tokio::time::timeout(HOSTER_TIMEOUT, hoster.resolve(client.reaching(hoster.reach()), &url))
            .await
            .map_err(|_| TaskError::Transient("the server did not answer in time".into()))?
            .map_err(hoster_error)?;
        if !link.is_unchanged(&url) {
            return Ok(Resolved {
                url: link.url,
                filename: link.filename,
                size: link.size,
                via: hoster.name().into(),
                headers: link.headers,
                decryptor: link.decryptor,
                reach: link.reach,
                hash: link.hash,
            });
        }
    }

    Ok(Resolved::new(download.url.clone(), None, None, DIRECT))
}

fn hoster_error(error: HosterError) -> TaskError {
    match error {
        HosterError::Temporary(message) => TaskError::Transient(message),
        other => TaskError::Fatal(other.to_string()),
    }
}

fn into_task_error(error: DebridError) -> TaskError {
    match error {
        DebridError::LinkDown(message) => TaskError::Fatal(format!("link unavailable: {message}")),
        DebridError::Unsupported => TaskError::Fatal("no debrid account supports this host".into()),
        DebridError::Auth(message) => TaskError::Transient(format!("debrid account error: {message}")),
        other => TaskError::Transient(other.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use axum::{Router, routing::get};

    use super::*;
    use crate::{db, engine::intake, testing};

    /// `/s/<15 characters>` is the shape of the shares of Nextcloud, and of other sites.
    #[tokio::test]
    async fn leaves_to_the_link_itself_what_is_no_share() {
        let site = testing::serve(Router::new().route("/s/{id}", get(|| async { "file" }))).await;
        let dir = tempfile::tempdir().unwrap();
        let engine = testing::engine(dir.path()).await;
        let links = [format!("{site}/s/kFy9Lek5sm928xP")];
        let id = intake::add_links(&engine, &links, &Default::default()).await.unwrap();
        let download = db::downloads::list_by_package(&engine.db, id).await.unwrap().remove(0);
        assert!(engine.hosters.find(&links[0]).is_some());
        let resolved = resolve(&engine, &download).await.unwrap();
        assert!(resolved.is_direct() && resolved.url == links[0]);
    }
}
