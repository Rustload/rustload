//! What a plugin may contact: the domains it declares, on the internet only, and the servers the
//! user typed in its settings, wherever they are.

use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    sync::OnceLock,
};

use reqwest::{
    Client, Method, Url,
    header::{HeaderMap, HeaderName, HeaderValue},
    redirect,
};

use crate::{
    fetch::{Reach, public_resolver, read_text_up_to, root_cause},
    net::{self, is_internal, is_local_name},
    util::host_matches,
};

/// Largest answer handed to a plugin, whose whole memory is 32 MiB.
const MAX_ANSWER: usize = 4 * 1024 * 1024;
const MAX_REDIRECTS: usize = 10;
/// Shorter secrets would hide ordinary words.
const MIN_SECRET: usize = 4;

#[derive(Debug, Clone, Default)]
pub struct Rules {
    /// Domains (and their sub-domains) the plugin declares.
    pub domains: Vec<String>,
    /// Exact hosts of the `url` settings.
    pub trusted: Vec<String>,
}

impl Rules {
    fn allows(&self, url: &Url) -> bool {
        self.trusts(url)
            || (is_public(url) && url.host_str().is_some_and(|host| self.domains.iter().any(|d| host_matches(host, d))))
    }

    fn trusts(&self, url: &Url) -> bool {
        is_http(url) && url.host_str().is_some_and(|host| self.trusted.iter().any(|trusted| trusted == host))
    }

    /// Where Rustload may be led when the plugin has it download `url`, `None` to refuse: anywhere
    /// from the servers of the user, else only on the internet.
    pub fn reach(&self, url: &str) -> Option<Reach> {
        let url = Url::parse(url).ok()?;
        if self.trusts(&url) { Some(Reach::Any) } else { is_public(&url).then_some(Reach::Public) }
    }
}

fn is_http(url: &Url) -> bool {
    matches!(url.scheme(), "http" | "https")
}

/// Whether the host may be on the internet; names are checked again when they are resolved.
fn is_public(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default();
    is_http(url) && net::host_ip(host).map_or_else(|| !is_local_name(host), |ip| !is_internal(ip))
}

/// The network of one run.
pub struct Network {
    rules: Rules,
    user_agent: String,
    secrets: Vec<String>,
    /// Built by the first request: most runs make one or none.
    client: OnceLock<Client>,
}

pub struct Answer {
    pub status: u16,
    /// After redirects.
    pub url: String,
    pub headers: BTreeMap<String, String>,
    pub body: String,
}

impl Network {
    pub fn new(rules: Rules, user_agent: String, secrets: Vec<String>) -> Self {
        Self { rules, user_agent, secrets, client: OnceLock::new() }
    }

    /// `text` without the plugin's secrets, for the logs and error messages.
    pub fn mask(&self, text: &str) -> String {
        mask(&self.secrets, text)
    }

    pub async fn fetch(
        &self,
        url: &str,
        method: &str,
        headers: &HashMap<String, String>,
        body: Option<String>,
    ) -> Result<Answer, String> {
        let url = Url::parse(url).map_err(|error| format!("invalid address: {error}"))?;
        let host = url.host_str().unwrap_or_default().to_owned();
        if !self.rules.allows(&url) {
            return Err(HostRefused(host).to_string());
        }
        let method: Method = method.to_ascii_uppercase().parse().map_err(|_| "invalid method".to_owned())?;
        let mut request = self.client()?.request(method, url).headers(header_map(headers)?);
        if let Some(body) = body {
            request = request.body(body);
        }
        let response = request.send().await.map_err(|error| unreachable(&host, &error))?;

        let mut headers = BTreeMap::<String, String>::new();
        for (name, value) in response.headers() {
            let value = String::from_utf8_lossy(value.as_bytes());
            headers
                .entry(name.to_string())
                .and_modify(|all| {
                    all.push_str(", ");
                    all.push_str(&value);
                })
                .or_insert_with(|| value.into_owned());
        }
        Ok(Answer {
            status: response.status().as_u16(),
            url: response.url().to_string(),
            headers,
            body: read_text_up_to(response, MAX_ANSWER)
                .await
                .map_err(|error| format!("cannot read the answer of {host}: {error}"))?,
        })
    }

    fn client(&self) -> Result<&Client, String> {
        if let Some(client) = self.client.get() {
            return Ok(client);
        }
        let rules = self.rules.clone();
        let follow = redirect::Policy::custom(move |attempt| {
            if attempt.previous().len() > MAX_REDIRECTS {
                attempt.error("too many redirects")
            } else if !rules.allows(attempt.url()) {
                let host = attempt.url().host_str().unwrap_or_default().to_owned();
                attempt.error(HostRefused(host))
            } else {
                attempt.follow()
            }
        });
        let client = Client::builder()
            .user_agent(self.user_agent.clone())
            .redirect(follow)
            .dns_resolver(public_resolver(self.rules.trusted.clone()))
            .build()
            .map_err(|error| error.to_string())?;
        Ok(self.client.get_or_init(|| client))
    }
}

pub fn mask(secrets: &[String], text: &str) -> String {
    let secrets = secrets.iter().filter(|secret| secret.chars().count() >= MIN_SECRET);
    secrets.fold(text.to_owned(), |text, secret| text.replace(secret, "••••"))
}

pub fn header_map(headers: &HashMap<String, String>) -> Result<HeaderMap, String> {
    headers
        .iter()
        .map(|(name, value)| {
            let invalid = || format!("invalid header `{name}`");
            let parsed: HeaderName = name.parse().map_err(|_| invalid())?;
            Ok((parsed, HeaderValue::from_str(value).map_err(|_| invalid())?))
        })
        .collect()
}

fn unreachable(host: &str, error: &reqwest::Error) -> String {
    let reason = if error.is_timeout() { "it takes too long to answer".into() } else { root_cause(error) };
    format!("cannot reach {host}: {reason}")
}

#[derive(Debug)]
struct HostRefused(String);

impl fmt::Display for HostRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the plugin is not allowed to contact `{}`: add it to its `hosts`", self.0)
    }
}

impl std::error::Error for HostRefused {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_the_hosts() {
        let rules = Rules { domains: vec!["example.com".into()], trusted: vec!["192.168.1.5".into(), "nas".into()] };
        let allows = |url: &str| rules.allows(&Url::parse(url).unwrap());
        for url in ["https://example.com/x", "http://API.example.com:8080/", "http://192.168.1.5:8096/", "http://nas/"]
        {
            assert!(allows(url), "{url}");
        }
        for url in ["https://example.org/", "https://badexample.com/", "http://192.168.1.6/", "ftp://example.com/"] {
            assert!(!allows(url), "{url}");
        }
        // Declaring a local address does not open the local network.
        let rules = Rules { domains: vec!["192.168.1.6".into(), "nas.local".into()], trusted: Vec::new() };
        for url in ["http://192.168.1.6/", "http://nas.local/"] {
            assert!(!rules.allows(&Url::parse(url).unwrap()), "{url}");
        }
    }

    #[test]
    fn downloads_only_from_the_internet_or_trusted_servers() {
        let rules = Rules { domains: Vec::new(), trusted: vec!["nas".into()] };
        assert_eq!(rules.reach("https://cdn.example.org/f.zip"), Some(Reach::Public));
        assert_eq!(rules.reach("http://nas/f.zip"), Some(Reach::Any));
        for url in ["http://127.0.0.1/", "http://[::1]/", "http://router.lan/", "file:///etc/passwd", "f.zip"] {
            assert_eq!(rules.reach(url), None, "{url}");
        }
    }

    #[test]
    fn masks_secrets() {
        assert_eq!(mask(&["s3cret".into(), String::new(), "a".into()], "a=s3cret&b"), "a=••••&b");
    }
}
