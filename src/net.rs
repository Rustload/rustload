//! Network addresses: which are local, networks in CIDR notation, and the host names a browser can
//! only reach Rustload by when it really is on the same network.

use std::{
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    str::FromStr,
};

/// The IPv4 address an IPv6 one stands for: mapped (`::ffff:a.b.c.d`), or translated by NAT64
/// (`64:ff9b::a.b.c.d`). Checks on the IPv6 form would miss what it really leads to.
pub fn canonical(ip: IpAddr) -> IpAddr {
    match ip.to_canonical() {
        IpAddr::V6(v6) if v6.segments()[..6] == [0x64, 0xff9b, 0, 0, 0, 0] => {
            let [.., a, b, c, d] = v6.octets();
            IpAddr::V4(Ipv4Addr::new(a, b, c, d))
        }
        ip => ip,
    }
}

/// This computer or its local network: loopback, private and link-local addresses.
pub fn is_local(ip: IpAddr) -> bool {
    match canonical(ip) {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}

/// Not reachable from the internet: a link found there has no business leading to it. Adds to
/// [`is_local`] the unspecified address (this computer), carrier-grade NAT (also Tailscale) and
/// multicast. `198.18.0.0/15` is left out: proxies such as Clash answer it for every public name.
pub fn is_internal(ip: IpAddr) -> bool {
    let ip = canonical(ip);
    is_local(ip)
        || ip.is_unspecified()
        || ip.is_multicast()
        || match ip {
            IpAddr::V4(v4) => {
                let [a, b, ..] = v4.octets();
                a == 0 || (a == 100 && (64..128).contains(&b)) || v4.is_broadcast()
            }
            IpAddr::V6(_) => false,
        }
}

/// Addresses sharing a prefix: `10.0.0.0/8`, `fd00::/8`, or a single address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    address: IpAddr,
    prefix: u32,
}

impl Network {
    pub fn contains(&self, ip: IpAddr) -> bool {
        match (self.address, ip.to_canonical()) {
            (IpAddr::V4(network), IpAddr::V4(ip)) => {
                let mask = u32::MAX.checked_shl(32 - self.prefix).unwrap_or(0);
                network.to_bits() & mask == ip.to_bits() & mask
            }
            (IpAddr::V6(network), IpAddr::V6(ip)) => {
                let mask = u128::MAX.checked_shl(128 - self.prefix).unwrap_or(0);
                network.to_bits() & mask == ip.to_bits() & mask
            }
            _ => false,
        }
    }
}

impl FromStr for Network {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text, None),
        };
        let address: IpAddr = address.trim().parse().map_err(|_| ())?;
        let bits = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(prefix) => prefix.trim().parse().ok().filter(|prefix| *prefix <= bits).ok_or(())?,
            None => bits,
        };
        Ok(Self { address, prefix })
    }
}

/// The IP address of a host as written in a URL or a `Host` header (`[::1]`), if it is one.
pub fn host_ip(host: &str) -> Option<IpAddr> {
    match host.strip_prefix('[') {
        Some(rest) => rest.strip_suffix(']')?.parse::<Ipv6Addr>().ok().map(IpAddr::V6),
        None => host.parse::<Ipv4Addr>().ok().map(IpAddr::V4),
    }
}

/// `host` or `host:port` without the port.
pub fn strip_port(authority: &str) -> &str {
    if authority.starts_with('[') {
        return authority.find(']').map_or(authority, |end| &authority[..=end]);
    }
    authority.split_once(':').map_or(authority, |(host, _)| host)
}

/// Suffixes no public domain can use: they only exist on local networks.
const LOCAL_SUFFIXES: [&str; 4] = [".local", ".lan", ".home.arpa", ".internal"];

/// Whether `host` cannot be a public domain name: an IP address, a name without a dot
/// (`localhost`, a container, a computer) or a local suffix. A site attacking Rustload through DNS
/// rebinding necessarily uses a public domain.
pub fn is_local_name(host: &str) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    if host.is_empty() {
        return false;
    }
    host_ip(&host).is_some()
        || (!host.contains(['.', '[', ']']) && host.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c)))
        || LOCAL_SUFFIXES.iter().any(|suffix| host.len() > suffix.len() && host.ends_with(suffix))
}

/// Whether `host` is one of `allowed`: exact names, or `*.example.com` for every name below a domain.
pub fn is_listed(host: &str, allowed: &[String]) -> bool {
    let host = host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase();
    allowed.iter().any(|entry| match entry.strip_prefix('*') {
        Some(suffix) => host.len() > suffix.len() && host.ends_with(suffix),
        None => host == *entry,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ip(text: &str) -> IpAddr {
        text.parse().unwrap()
    }

    #[test]
    fn tells_local_addresses_from_public_ones() {
        for local in ["127.0.0.1", "10.1.2.3", "172.17.0.1", "192.168.1.5", "169.254.169.254", "::1", "fe80::1"] {
            assert!(is_local(ip(local)) && is_internal(ip(local)), "{local}");
        }
        assert!(is_local(ip("::ffff:192.168.1.5")) && is_local(ip("fd12::1")) && is_local(ip("64:ff9b::10.0.0.1")));
        for internal in ["100.64.1.1", "0.0.0.0", "::", "224.0.0.1", "255.255.255.255"] {
            assert!(!is_local(ip(internal)) && is_internal(ip(internal)), "{internal}");
        }
        for public in ["1.1.1.1", "172.32.0.1", "100.128.0.1", "198.18.0.7", "2606:4700::1111", "::ffff:8.8.8.8"] {
            assert!(!is_local(ip(public)) && !is_internal(ip(public)), "{public}");
        }
    }

    #[test]
    fn matches_networks() {
        let contains = |network: &str, address: &str| network.parse::<Network>().unwrap().contains(ip(address));
        assert!(contains("172.16.0.0/12", "172.31.255.1"));
        assert!(!contains("172.16.0.0/12", "172.32.0.1"));
        assert!(contains("10.0.0.2", "10.0.0.2") && !contains("10.0.0.2", "10.0.0.3"));
        assert!(contains("10.0.0.0/8", "::ffff:10.9.9.9"));
        assert!(contains("0.0.0.0/0", "8.8.8.8") && !contains("0.0.0.0/0", "::1"));
        assert!(contains("fd00::/8", "fd12::1") && !contains("fd00::/8", "fe80::1"));
        assert!(contains("::/0", "2001:db8::1"));
        for invalid in ["", "10.0.0.0/33", "::/129", "10.0.0", "proxy", "10.0.0.0/", "10.0.0.0/-1"] {
            assert!(invalid.parse::<Network>().is_err(), "{invalid}");
        }
    }

    #[test]
    fn recognises_names_that_are_not_public_domains() {
        for host in
            ["127.0.0.1", "203.0.113.9", "[::1]", "localhost", "NAS", "my_nas", "nas.local", "a.b.lan", "x.home.arpa"]
        {
            assert!(is_local_name(host), "{host}");
        }
        assert!(is_local_name("rustload.internal") && is_local_name("localhost."));
        for host in ["", "example.com", "evil.com.", "local.example.com", ".lan", "nas.lan.evil.com", "[::1", "a b"] {
            assert!(!is_local_name(host), "{host}");
        }
    }

    #[test]
    fn matches_allowed_hosts() {
        let allowed = ["rustload.example.com".to_owned(), "*.example.org".to_owned()];
        assert!(is_listed("Rustload.Example.com", &allowed) && is_listed("a.b.example.org.", &allowed));
        for host in ["example.com", "x.rustload.example.com", "example.org", "badexample.org", ""] {
            assert!(!is_listed(host, &allowed), "{host}");
        }
    }

    #[test]
    fn strips_ports() {
        assert_eq!(strip_port("example.com:8800"), "example.com");
        assert_eq!(strip_port("example.com"), "example.com");
        assert_eq!(strip_port("[::1]:8800"), "[::1]");
        assert_eq!(strip_port("[::1]"), "[::1]");
    }
}
