//! HTTP requests to servers Rustload does not choose: the client of probes and downloads, which
//! refuses to be sent from the internet to the local network, and bounded reading of answers.

use std::{
    fmt,
    net::{IpAddr, SocketAddr},
    sync::Arc,
    time::Duration,
};

use reqwest::{
    Response, Url,
    dns::{Addrs, Name, Resolve, Resolving},
    header::{self, HeaderMap, HeaderValue},
    redirect,
};
use serde::de::DeserializeOwned;

use crate::{net, settings::Settings};

const MAX_REDIRECTS: usize = 10;
/// Largest JSON document or page read from a hoster, a debrid service or GitHub.
const MAX_BODY: usize = 16 * 1024 * 1024;

/// Addresses a request may lead to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Any address: links given by the user may point to their NAS.
    Any,
    /// The internet only: a public server chose the address.
    Public,
}

#[derive(Debug, thiserror::Error)]
pub enum FetchError {
    #[error("the link redirects to a private address")]
    PrivateAddress,
    #[error("too many redirects")]
    TooManyRedirects,
    #[error(transparent)]
    Http(reqwest::Error),
}

impl From<reqwest::Error> for FetchError {
    fn from(error: reqwest::Error) -> Self {
        let mut source: Option<&(dyn std::error::Error + 'static)> = Some(&error);
        while let Some(current) = source {
            if current.is::<PrivateAddress>() {
                return Self::PrivateAddress;
            }
            source = current.source();
        }
        Self::Http(error.without_url())
    }
}

/// The client of probes and downloads. A link of the user may lead anywhere, but once a public
/// server answered with a redirect, only public addresses are reachable: a link found on the
/// internet could otherwise make Rustload query the services of the local network.
#[derive(Clone)]
pub struct DownloadClient {
    /// Reaches every address, and leaves redirects to [`Self::get`].
    any: reqwest::Client,
    /// Reaches public addresses only, redirects included.
    public: reqwest::Client,
    is_internal: fn(IpAddr) -> bool,
    /// Requests go through a proxy: connections do not tell the address of the server.
    proxied: bool,
}

impl DownloadClient {
    pub fn new(settings: &Settings) -> reqwest::Result<Self> {
        Self::build(settings, net::is_internal)
    }

    /// `is_internal` tells which addresses are out of reach from the internet.
    pub(crate) fn build(settings: &Settings, is_internal: fn(IpAddr) -> bool) -> reqwest::Result<Self> {
        let proxies = proxy_hosts();
        let proxied = !proxies.is_empty();
        let builder = || {
            let timeout = Duration::from_secs(settings.downloads.timeout_secs);
            reqwest::Client::builder()
                .user_agent(settings.downloads.user_agent.clone())
                // HTTP/2 would multiplex every "connection" over one TCP stream and defeat segmentation.
                .http1_only()
                .connect_timeout(timeout)
                .pool_max_idle_per_host(32)
                .tcp_nodelay(true)
                .tcp_keepalive(Duration::from_secs(30))
        };
        let follow = redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > MAX_REDIRECTS {
                attempt.error("too many redirects")
            } else if is_internal_literal(attempt.url(), is_internal) {
                attempt.error(PrivateAddress)
            } else {
                attempt.follow()
            }
        });
        Ok(Self {
            any: builder().redirect(redirect::Policy::none()).build()?,
            public: builder().redirect(follow).dns_resolver(PublicResolver { is_internal, exempt: proxies }).build()?,
            is_internal,
            proxied,
        })
    }

    /// The client for addresses that are always public: hosters and what they link to.
    pub fn public(&self) -> &reqwest::Client {
        &self.public
    }

    /// The client for requests of a hoster plugin. The one reaching any address does not follow
    /// redirects.
    pub fn reaching(&self, reach: Reach) -> &reqwest::Client {
        match reach {
            Reach::Any => &self.any,
            Reach::Public => self.public(),
        }
    }

    /// Sends a GET and follows redirects. `timeout` covers each request and the body of the last
    /// one. Also returns what further requests to the final address (`Response::url`) may reach.
    pub async fn get(
        &self,
        url: &str,
        mut headers: HeaderMap,
        mut reach: Reach,
        timeout: Option<Duration>,
    ) -> Result<(Response, Reach), FetchError> {
        let mut url = url.to_owned();
        for _ in 0..=MAX_REDIRECTS {
            let client = match reach {
                Reach::Any => &self.any,
                Reach::Public => {
                    if Url::parse(&url).is_ok_and(|url| is_internal_literal(&url, self.is_internal)) {
                        return Err(FetchError::PrivateAddress);
                    }
                    &self.public
                }
            };
            let mut request = client.get(&url).headers(headers.clone());
            if let Some(timeout) = timeout {
                request = request.timeout(timeout);
            }
            let response = request.send().await?;
            // The public client followed the redirects itself.
            let next = if reach == Reach::Any { redirect_target(&response) } else { None };
            let Some(next) = next else { return Ok((response, reach)) };
            if !self.is_internal_server(&response) {
                reach = Reach::Public;
            }
            carry_headers(&mut headers, response.url(), &next);
            url = next.into();
        }
        Err(FetchError::TooManyRedirects)
    }

    /// Whether the server that answered is on the local network.
    fn is_internal_server(&self, response: &Response) -> bool {
        let host = response.url().host_str().unwrap_or_default();
        match (net::host_ip(host), response.remote_addr()) {
            (Some(ip), _) => (self.is_internal)(ip),
            (None, Some(address)) if !self.proxied => (self.is_internal)(address.ip()),
            _ => net::is_local_name(host),
        }
    }
}

/// Where a redirect leads, `None` for any other answer.
fn redirect_target(response: &Response) -> Option<Url> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let location = std::str::from_utf8(response.headers().get(header::LOCATION)?.as_bytes()).ok()?;
    response.url().join(location).ok().filter(|url| matches!(url.scheme(), "http" | "https"))
}

/// The reason behind an error: reqwest's own message only says that the request failed.
pub fn root_cause(error: &(dyn std::error::Error + 'static)) -> String {
    let mut current = error;
    while let Some(source) = current.source() {
        current = source;
    }
    current.to_string()
}

/// Removes the credentials when requests go to another server than the one they were meant for.
pub fn keep_credentials_home(headers: &mut HeaderMap, from: &Url, to: &Url) {
    if from.origin() != to.origin() {
        for name in [header::AUTHORIZATION, header::COOKIE, header::PROXY_AUTHORIZATION] {
            headers.remove(name);
        }
    }
}

/// Adapts the headers to a redirect, like reqwest and browsers do: credentials stay with the server
/// they were meant for, and the next one learns where the request comes from.
fn carry_headers(headers: &mut HeaderMap, from: &Url, to: &Url) {
    keep_credentials_home(headers, from, to);
    if from.scheme() == "https" && to.scheme() == "http" {
        return;
    }
    let mut referer = from.clone();
    let _ = referer.set_username("");
    let _ = referer.set_password(None);
    referer.set_fragment(None);
    if let Ok(value) = HeaderValue::from_str(referer.as_str()) {
        headers.insert(header::REFERER, value);
    }
}

fn is_internal_literal(url: &Url, is_internal: fn(IpAddr) -> bool) -> bool {
    url.host_str().and_then(net::host_ip).is_some_and(is_internal)
}

/// A public server sent the request to the local network.
#[derive(Debug)]
struct PrivateAddress;

impl fmt::Display for PrivateAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the address is private")
    }
}

impl std::error::Error for PrivateAddress {}

/// Resolves names to their public addresses only. Filtering what is connected to, rather than
/// checking the name before, leaves no gap for a name that changes address in between.
struct PublicResolver {
    is_internal: fn(IpAddr) -> bool,
    /// Hosts of the user, wherever they are: the proxies of the environment, servers of plugins.
    exempt: Arc<[String]>,
}

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let is_internal = self.is_internal;
        let exempt = self.exempt.iter().any(|host| host.eq_ignore_ascii_case(name.as_str()));
        Box::pin(async move {
            let found: Vec<SocketAddr> = tokio::net::lookup_host((name.as_str(), 0)).await?.collect();
            let kept: Vec<SocketAddr> =
                found.iter().copied().filter(|address| exempt || !is_internal(address.ip())).collect();
            if kept.is_empty() && !found.is_empty() {
                return Err(PrivateAddress.into());
            }
            Ok(Box::new(kept.into_iter()) as Addrs)
        })
    }
}

/// A resolver giving public addresses only, except for the `trusted` hosts and the proxies.
pub fn public_resolver(mut trusted: Vec<String>) -> impl Resolve + 'static {
    trusted.extend_from_slice(&proxy_hosts());
    PublicResolver { is_internal: net::is_internal, exempt: trusted.into() }
}

/// Hosts of the proxies set in the environment, which reqwest uses.
fn proxy_hosts() -> Arc<[String]> {
    ["HTTP_PROXY", "http_proxy", "HTTPS_PROXY", "https_proxy", "ALL_PROXY", "all_proxy"]
        .iter()
        .filter_map(|name| std::env::var(name).ok())
        .filter(|value| !value.trim().is_empty())
        .filter_map(|value| {
            let value = value.trim();
            let url =
                Url::parse(value).ok().filter(Url::has_host).or_else(|| Url::parse(&format!("http://{value}")).ok());
            url?.host_str().map(str::to_owned)
        })
        .collect()
}

#[derive(Debug, thiserror::Error)]
pub enum BodyError {
    #[error(transparent)]
    Http(reqwest::Error),
    #[error("the answer is unexpectedly large")]
    TooLarge,
    #[error("unexpected answer: {0}")]
    Json(#[from] serde_json::Error),
}

/// The JSON body of a response, refused when it is unreasonably large.
pub async fn read_json<T: DeserializeOwned>(response: Response) -> Result<T, BodyError> {
    read_json_up_to(response, MAX_BODY).await
}

pub async fn read_json_up_to<T: DeserializeOwned>(response: Response, limit: usize) -> Result<T, BodyError> {
    Ok(serde_json::from_slice(&read(response, limit).await?)?)
}

/// The text of a response, like [`read_json`].
pub async fn read_text(response: Response) -> Result<String, BodyError> {
    read_text_up_to(response, MAX_BODY).await
}

pub async fn read_text_up_to(response: Response, limit: usize) -> Result<String, BodyError> {
    Ok(String::from_utf8_lossy(&read(response, limit).await?).into_owned())
}

async fn read(mut response: Response, limit: usize) -> Result<Vec<u8>, BodyError> {
    let mut body = Vec::new();
    // Counted as it comes: the announced length may be missing, or of the compressed body.
    while let Some(chunk) = response.chunk().await.map_err(|error| BodyError::Http(error.without_url()))? {
        if body.len() + chunk.len() > limit {
            return Err(BodyError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

#[cfg(test)]
mod tests {
    use axum::{Router, response::Redirect, routing::get};

    use super::*;

    fn client(is_internal: fn(IpAddr) -> bool) -> DownloadClient {
        crate::testing::install_tls();
        DownloadClient::build(&Settings::default(), is_internal).unwrap()
    }

    async fn serve(address: &str, app: Router) -> SocketAddr {
        let listener = tokio::net::TcpListener::bind(address).await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
        address
    }

    fn redirect_to(target: String) -> Router {
        Router::new().route("/go", get(move || async move { Redirect::temporary(&target) }))
    }

    async fn fetch(client: &DownloadClient, url: &str) -> Result<(String, Reach), FetchError> {
        let (response, reach) = client.get(url, HeaderMap::new(), Reach::Any, None).await?;
        Ok((read_text(response).await.unwrap(), reach))
    }

    fn nas() -> Router {
        Router::new().route("/", get(|| async { "nas" }))
    }

    #[tokio::test]
    async fn follows_redirects_inside_the_local_network() {
        let client = client(net::is_internal);
        let nas = serve("127.0.0.1:0", nas()).await;
        let relay = serve("127.0.0.1:0", redirect_to(format!("http://{nas}/"))).await;
        assert_eq!(fetch(&client, &format!("http://{nas}/")).await.unwrap(), ("nas".into(), Reach::Any));
        assert_eq!(fetch(&client, &format!("http://{relay}/go")).await.unwrap(), ("nas".into(), Reach::Any));
    }

    /// 127.0.0.1 plays the internet and 127.0.0.2 the local network (macOS has no 127.0.0.2).
    #[cfg(not(target_os = "macos"))]
    #[tokio::test]
    async fn refuses_redirects_from_the_internet_to_the_local_network() {
        let client = client(|ip| ip != IpAddr::from([127, 0, 0, 1]));
        let nas = serve("127.0.0.2:0", nas()).await;
        let public = serve("127.0.0.1:0", Router::new().route("/", get(|| async { "public" }))).await;
        let refused = |result| matches!(result, Err(FetchError::PrivateAddress));

        // The user's own link, and a public server leading to another one.
        assert_eq!(fetch(&client, &format!("http://{nas}/")).await.unwrap(), ("nas".into(), Reach::Any));
        let relay = serve("127.0.0.1:0", redirect_to(format!("http://{public}/"))).await;
        assert_eq!(fetch(&client, &format!("http://{relay}/go")).await.unwrap(), ("public".into(), Reach::Public));

        let direct = serve("127.0.0.1:0", redirect_to(format!("http://{nas}/"))).await;
        assert!(refused(fetch(&client, &format!("http://{direct}/go")).await));
        // Through another public server, and with the reach a transfer remembers.
        let twice = serve("127.0.0.1:0", redirect_to(format!("http://{direct}/go"))).await;
        assert!(refused(fetch(&client, &format!("http://{twice}/go")).await));
        let later = client.get(&format!("http://{nas}/"), HeaderMap::new(), Reach::Public, None).await;
        assert!(matches!(later, Err(FetchError::PrivateAddress)));
    }

    #[tokio::test]
    async fn refuses_names_of_private_addresses() {
        let client = client(net::is_internal);
        let nas = serve("127.0.0.1:0", nas()).await;
        let url = format!("http://localhost:{}/", nas.port());
        assert_eq!(fetch(&client, &url).await.unwrap().0, "nas");
        let public = client.get(&url, HeaderMap::new(), Reach::Public, None).await;
        assert!(matches!(public, Err(FetchError::PrivateAddress)), "{public:?}");
    }

    #[tokio::test]
    async fn stops_redirect_loops() {
        let client = client(net::is_internal);
        let looping = serve("127.0.0.1:0", redirect_to("/go".into())).await;
        assert!(matches!(fetch(&client, &format!("http://{looping}/go")).await, Err(FetchError::TooManyRedirects)));
    }

    #[test]
    fn keeps_credentials_with_their_server() {
        let url = |text: &str| Url::parse(text).unwrap();
        let mut headers = HeaderMap::new();
        headers.insert(header::COOKIE, HeaderValue::from_static("a=b"));
        headers.insert(header::RANGE, HeaderValue::from_static("bytes=0-"));
        carry_headers(&mut headers, &url("https://me:pw@a.example/x#top"), &url("https://a.example/y"));
        assert!(headers.contains_key(header::COOKIE));
        assert_eq!(headers[header::REFERER], "https://a.example/x");
        carry_headers(&mut headers, &url("https://a.example/y"), &url("https://b.example/y"));
        assert!(!headers.contains_key(header::COOKIE) && headers.contains_key(header::RANGE));
    }

    #[tokio::test]
    async fn bounds_the_answers() {
        let server = serve("127.0.0.1:0", Router::new().route("/", get(|| async { "[1, 2, 3]" }))).await;
        let answer = || async { reqwest::get(format!("http://{server}/")).await.unwrap() };
        let _ = client(net::is_internal);
        assert_eq!(read_json::<Vec<u8>>(answer().await).await.unwrap(), [1, 2, 3]);
        assert!(matches!(read_json_up_to::<Vec<u8>>(answer().await, 8).await, Err(BodyError::TooLarge)));
    }
}
