//! Where a request comes from: the client's address behind trusted proxies, whether it was plainly
//! made from the local network, and the `Host` check that stops DNS rebinding.

use std::{
    convert::Infallible,
    net::{IpAddr, Ipv4Addr, SocketAddr},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts, Request, State},
    http::{HeaderMap, StatusCode, Uri, Version, header, request::Parts},
    middleware::Next,
    response::{IntoResponse, Response},
};

use super::AppState;
use crate::{
    error::ApiError,
    net::{self, Network},
    util::log_name,
};

const FORWARDED_FOR: &str = "x-forwarded-for";
const REAL_IP: &str = "x-real-ip";

/// The sender of a request.
#[derive(Debug, Clone, Copy)]
pub struct Client {
    /// Address counted by rate limits and shown in the logs.
    pub ip: IpAddr,
    /// The request plainly comes from the local network (see [`is_local`]).
    pub local: bool,
}

impl FromRequestParts<AppState> for Client {
    type Rejection = Infallible;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, Infallible> {
        let peer = parts.extensions.get::<ConnectInfo<SocketAddr>>().map(|ConnectInfo(peer)| peer.ip());
        Ok(Self {
            ip: client_ip(
                peer.unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED)),
                &parts.headers,
                &state.config.trusted_proxies,
            ),
            local: peer
                .is_some_and(|peer| is_local(peer, parts.version, host(&parts.headers, &parts.uri), &parts.headers)),
        })
    }
}

/// While the login is off, nothing but the address tells a request of the user from one a web site
/// makes through a domain name pointing to this server (DNS rebinding): only names that cannot be
/// public domains are served, and those of `RUSTLOAD_ALLOWED_HOSTS`.
pub async fn guard_host(State(state): State<AppState>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    if state.config.auth_enabled || path == "/api/health" {
        return next.run(request).await;
    }
    let host = host(request.headers(), request.uri());
    if net::is_local_name(host) || net::is_listed(host, &state.config.allowed_hosts) {
        return next.run(request).await;
    }
    let message = format!(
        "`{}` is not an allowed address while the login is disabled (RUSTLOAD_AUTH=false): \
         add it to the RUSTLOAD_ALLOWED_HOSTS environment variable",
        log_name(host)
    );
    if path.starts_with("/api/") {
        ApiError::new(StatusCode::FORBIDDEN, "HOST_NOT_ALLOWED", message).into_response()
    } else {
        (StatusCode::FORBIDDEN, message).into_response()
    }
}

/// Host name the request was sent to, without its port.
fn host<'a>(headers: &'a HeaderMap, uri: &'a Uri) -> &'a str {
    let authority = match headers.get(header::HOST) {
        Some(value) => value.to_str().unwrap_or_default(),
        None => uri.authority().map(|authority| authority.as_str()).unwrap_or_default(),
    };
    net::strip_port(authority.trim())
}

/// Address of the client: the peer, or, when it is a trusted proxy, the last address of
/// `X-Forwarded-For` that is not one. Whatever is before it was sent by the client itself.
fn client_ip(peer: IpAddr, headers: &HeaderMap, trusted: &[Network]) -> IpAddr {
    let is_trusted = |ip: IpAddr| trusted.iter().any(|network| network.contains(ip));
    let mut client = peer.to_canonical();
    let forwarded: Vec<&str> = values(headers, FORWARDED_FOR).collect();
    for entry in forwarded.into_iter().rev() {
        if !is_trusted(client) {
            break;
        }
        let Some(ip) = forwarded_ip(entry) else { break };
        client = ip;
    }
    client
}

/// Whether a request was plainly made from the local network: by its peer, to a local address, and
/// not relayed for anyone else. A reverse proxy is a local peer too, so any doubt means `false`.
fn is_local(peer: IpAddr, version: Version, host: &str, headers: &HeaderMap) -> bool {
    let forwarded = values(headers, header::FORWARDED.as_str())
        .flat_map(|hop| hop.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .filter(|(key, _)| key.trim().eq_ignore_ascii_case("for"))
        .map(|(_, value)| value);
    let mut relayed_for = values(headers, FORWARDED_FOR).chain(values(headers, REAL_IP)).chain(forwarded);
    net::is_local(peer)
        // Browsers never use HTTP/1.0; proxies left to their defaults do, without telling for whom.
        && version > Version::HTTP_10
        && net::is_local_name(host)
        && net::host_ip(host).is_none_or(net::is_local)
        && relayed_for.all(|entry| forwarded_ip(entry).is_some_and(net::is_local))
}

/// Comma separated values of every `name` header, in order. An unreadable header gives an empty
/// value, which is no address.
fn values<'a>(headers: &'a HeaderMap, name: &str) -> impl Iterator<Item = &'a str> {
    headers.get_all(name).into_iter().flat_map(|value| value.to_str().unwrap_or_default().split(','))
}

/// `203.0.113.5`, `203.0.113.5:4711`, `2001:db8::1`, `"[2001:db8::1]:4711"`.
fn forwarded_ip(entry: &str) -> Option<IpAddr> {
    let entry = entry.trim().trim_matches('"');
    let ip = entry.parse::<IpAddr>().ok().or_else(|| net::host_ip(net::strip_port(entry)))?;
    Some(ip.to_canonical())
}

#[cfg(test)]
mod tests {
    use axum::http::{HeaderName, HeaderValue};

    use super::*;

    fn headers(entries: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut headers = HeaderMap::new();
        for (name, value) in entries {
            headers.append(HeaderName::from_static(name), HeaderValue::from_static(value));
        }
        headers
    }

    #[test]
    fn believes_only_trusted_proxies() {
        let proxy: IpAddr = "172.18.0.2".parse().unwrap();
        let trusted: Vec<Network> = vec!["172.18.0.0/16".parse().unwrap()];
        let ip = |peer: IpAddr, value: &'static str, trusted: &[Network]| {
            client_ip(peer, &headers(&[("x-forwarded-for", value)]), trusted).to_string()
        };
        // Not configured, or sent by someone else: the header means nothing.
        assert_eq!(ip(proxy, "203.0.113.5", &[]), "172.18.0.2");
        assert_eq!(ip("198.51.100.1".parse().unwrap(), "203.0.113.5", &trusted), "198.51.100.1");
        // The first addresses are whatever the client sent.
        assert_eq!(ip(proxy, "1.1.1.1, 203.0.113.5", &trusted), "203.0.113.5");
        assert_eq!(ip(proxy, "1.1.1.1, 203.0.113.5, 172.18.0.9", &trusted), "203.0.113.5");
        assert_eq!(ip(proxy, "203.0.113.5:4711", &trusted), "203.0.113.5");
        assert_eq!(ip(proxy, "2001:db8::1", &trusted), "2001:db8::1");
        assert_eq!(ip(proxy, "203.0.113.5, garbage", &trusted), "172.18.0.2");
        assert_eq!(ip("::ffff:172.18.0.2".parse().unwrap(), "203.0.113.5", &trusted), "203.0.113.5");
        let split = headers(&[("x-forwarded-for", "1.1.1.1"), ("x-forwarded-for", "203.0.113.5")]);
        assert_eq!(client_ip(proxy, &split, &trusted).to_string(), "203.0.113.5");
        assert_eq!(client_ip(proxy, &HeaderMap::new(), &trusted), proxy);
    }

    #[test]
    fn recognises_plainly_local_requests() {
        let local = |peer: &str, host: &str, entries: &[(&'static str, &'static str)]| {
            is_local(peer.parse().unwrap(), Version::HTTP_11, host, &headers(entries))
        };
        assert!(local("192.168.1.20", "192.168.1.5", &[]));
        assert!(local("::ffff:192.168.1.20", "nas.local", &[]));
        assert!(local("127.0.0.1", "localhost", &[]) && local("::1", "[::1]", &[]));
        assert!(local("172.17.0.1", "nas", &[("x-forwarded-for", "192.168.1.20, 10.0.0.2")]));
        assert!(local("172.17.0.1", "nas", &[("forwarded", "for=192.168.1.20;proto=https, For=\"[fd00::1]:80\"")]));

        assert!(!local("203.0.113.5", "192.168.1.5", &[]));
        // Another site's name, or a public address.
        assert!(!local("192.168.1.20", "rustload.example.com", &[]) && !local("172.17.0.1", "203.0.113.9", &[]));
        assert!(!local("192.168.1.20", "", &[]));
        for (name, value) in [
            ("x-forwarded-for", "192.168.1.20, 203.0.113.5"),
            ("x-forwarded-for", ""),
            ("x-real-ip", "203.0.113.5"),
            ("forwarded", "for=203.0.113.5;proto=https"),
            ("forwarded", "proto=https;for=unknown"),
        ] {
            assert!(!local("172.17.0.1", "nas", &[(name, value)]), "{name}: {value}");
        }
        assert!(!is_local("127.0.0.1".parse().unwrap(), Version::HTTP_10, "127.0.0.1", &HeaderMap::new()));
    }

    #[test]
    fn reads_the_host() {
        let uri = Uri::from_static("http://other.example:1/x");
        assert_eq!(host(&headers(&[("host", "nas.local:8800")]), &uri), "nas.local");
        assert_eq!(host(&headers(&[("host", "[::1]:8800")]), &uri), "[::1]");
        assert_eq!(host(&HeaderMap::new(), &uri), "other.example");
        assert_eq!(host(&HeaderMap::new(), &Uri::from_static("/x")), "");
    }
}
