//! Who may talk to the receiver, and how an iPhone finds this PC.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Whether a request from `peer` is allowed: private and link-local
/// addresses only (10/8, 172.16/12, 192.168/16, 169.254/16, IPv6 unique
/// local fc00::/7 and link-local fe80::/10), plus this PC itself (loopback,
/// used by the end-to-end test). Anything else, a public address reaching
/// the PC through port forwarding or a VPN, is refused.
pub fn is_allowed_peer(peer: IpAddr) -> bool {
    match peer {
        IpAddr::V4(v4) => allowed_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            // A dual-stack socket reports IPv4 peers as ::ffff:a.b.c.d.
            Some(v4) => allowed_v4(v4),
            None => allowed_v6(v6),
        },
    }
}

fn allowed_v4(ip: Ipv4Addr) -> bool {
    ip.is_private() || ip.is_link_local() || ip.is_loopback()
}

fn allowed_v6(ip: Ipv6Addr) -> bool {
    let first = ip.segments()[0];
    ip.is_loopback()
        // fc00::/7, unique local
        || (first & 0xfe00) == 0xfc00
        // fe80::/10, link-local
        || (first & 0xffc0) == 0xfe80
}

/// Whether `ip` belongs in the pairing data: a private IPv4 address a phone
/// on the same network can reach (not loopback or a self-assigned
/// 169.254 address, which means the network isn't working).
pub fn is_pairing_address(ip: Ipv4Addr) -> bool {
    ip.is_private()
}

/// This PC's private IPv4 addresses, best first: 192.168 (home Wi-Fi), then
/// 10/8 and 172.16/12 (offices, hotspots, but also virtual adapters).
pub fn private_ipv4_addresses() -> Vec<Ipv4Addr> {
    let found = match if_addrs::get_if_addrs() {
        Ok(found) => found,
        Err(e) => {
            log::warn!("couldn't list this PC's network addresses: {}", e.kind());
            return Vec::new();
        }
    };
    let addresses = found.into_iter().filter_map(|i| match i.ip() {
        IpAddr::V4(v4) if !i.is_loopback() => Some(v4),
        _ => None,
    });
    rank_addresses(addresses)
}

/// Keeps the pairing addresses, without duplicates, home networks first.
pub fn rank_addresses(addresses: impl IntoIterator<Item = Ipv4Addr>) -> Vec<Ipv4Addr> {
    let mut out: Vec<Ipv4Addr> = Vec::new();
    for ip in addresses {
        if is_pairing_address(ip) && !out.contains(&ip) {
            out.push(ip);
        }
    }
    out.sort_by_key(|ip| match ip.octets() {
        [192, 168, ..] => 0,
        [10, ..] => 1,
        _ => 2,
    });
    out
}

/// This PC's host name for mDNS (`<name>.local`), lowercase. Windows
/// answers `<computer name>.local` itself (since Windows 10 1709), so
/// nothing more is needed on the PC.
pub fn mdns_host() -> Option<String> {
    let name = gethostname::gethostname().into_string().ok()?;
    host_label(&name).map(|h| format!("{h}.local"))
}

/// A host name as one mDNS label: letters, digits, hyphens and underscores
/// (Windows allows `_` in computer names, and mDNS, RFC 6762, takes any
/// characters; Windows answers such names), at most 63.
pub fn host_label(name: &str) -> Option<String> {
    let label = name.split('.').next()?.trim().to_ascii_lowercase();
    let ok = !label.is_empty()
        && label.len() <= 63
        && label
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !label.starts_with('-')
        && !label.ends_with('-');
    ok.then_some(label)
}

/// The PC's name as people know it (the Windows computer name), for the
/// pairing data and the ping answer.
pub fn pc_name() -> String {
    std::env::var("COMPUTERNAME")
        .ok()
        .or_else(|| gethostname::gethostname().into_string().ok())
        .map(|n| n.trim().to_owned())
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "This PC".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allowed(ip: &str) -> bool {
        is_allowed_peer(ip.parse().unwrap())
    }

    #[test]
    fn private_and_link_local_peers_are_allowed() {
        for ip in [
            "10.0.0.1",
            "10.255.255.254",
            "172.16.0.1",
            "172.31.255.254",
            "192.168.1.20",
            "169.254.10.10",
            "127.0.0.1",
            "fd12:3456::1",
            "fc00::1",
            "fe80::1",
            "febf::1",
            "::1",
            "::ffff:192.168.1.20",
        ] {
            assert!(allowed(ip), "{ip} should be allowed");
        }
    }

    #[test]
    fn public_peers_are_refused() {
        for ip in [
            "8.8.8.8",
            "1.1.1.1",
            "172.15.255.255",
            "172.32.0.1",
            "192.169.0.1",
            "100.64.0.1",
            "0.0.0.0",
            "255.255.255.255",
            "2001:4860:4860::8888",
            "fec0::1",
            "::ffff:8.8.8.8",
            "::",
        ] {
            assert!(!allowed(ip), "{ip} should be refused");
        }
    }

    #[test]
    fn pairing_addresses_are_private_ipv4_home_first() {
        let ranked = rank_addresses(
            [
                "172.20.1.2",
                "127.0.0.1",
                "10.0.0.5",
                "169.254.3.4",
                "192.168.1.20",
                "8.8.8.8",
                "192.168.1.20",
            ]
            .map(|s| s.parse::<Ipv4Addr>().unwrap()),
        );
        let ranked: Vec<String> = ranked.iter().map(ToString::to_string).collect();
        assert_eq!(ranked, ["192.168.1.20", "10.0.0.5", "172.20.1.2"]);
    }

    #[test]
    fn host_labels() {
        assert_eq!(
            host_label("DESKTOP-AB12CD").as_deref(),
            Some("desktop-ab12cd")
        );
        assert_eq!(
            host_label("laptop.corp.example.com").as_deref(),
            Some("laptop")
        );
        assert_eq!(host_label("MY_PC").as_deref(), Some("my_pc"));
        assert_eq!(host_label("bad name"), None);
        assert_eq!(host_label("-x"), None);
        assert_eq!(host_label(""), None);
        assert_eq!(host_label(&"a".repeat(64)), None);
    }

    #[test]
    fn this_pc_has_a_name_and_a_host() {
        assert!(!pc_name().is_empty());
        if let Some(host) = mdns_host() {
            assert!(host.ends_with(".local"));
        }
    }
}
