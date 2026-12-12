//! Parsers for the adb and phone output the Wi-Fi flows read.

use serde::Serialize;

/// mDNS service a phone advertises while "Pair device with QR code" or
/// "Pair device with pairing code" is open.
pub const PAIRING_SERVICE: &str = "_adb-tls-pairing._tcp";
/// mDNS service a phone advertises while Wireless debugging is on.
pub const CONNECT_SERVICE: &str = "_adb-tls-connect._tcp";

/// One line of `adb mdns services`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MdnsService {
    /// Instance name, for example `adb-R5CT1234ABC-AbCdEf` or `studio-x1y2z3`.
    pub instance: String,
    /// Service type without the trailing dot, for example `_adb-tls-connect._tcp`.
    pub service: String,
    /// `host:port`, for example `192.168.1.20:41235`.
    pub address: String,
}

/// Parses `adb mdns services`. adb prints a header, then one
/// `instance<TAB>service<TAB>host:port` line per service. Lines that don't
/// look like that are skipped; output without the header is an error, so a
/// failed call never reads as "no phones".
pub fn parse_mdns_services(output: &str) -> Result<Vec<MdnsService>, String> {
    let mut lines = output.lines().map(str::trim);
    if !lines
        .by_ref()
        .any(|l| l.starts_with("List of discovered mdns services"))
    {
        let first = output.lines().next().unwrap_or("").trim();
        return Err(format!("unexpected `adb mdns services` output ({first:?})"));
    }
    Ok(lines
        .filter_map(|line| {
            let tokens: Vec<&str> = line.split_whitespace().collect();
            if tokens.len() < 3 {
                return None;
            }
            let service = tokens[1].trim_end_matches('.');
            if !service.starts_with("_adb") {
                return None;
            }
            let address = tokens[tokens.len() - 1];
            split_host_port(address)?;
            Some(MdnsService {
                instance: tokens[0].to_owned(),
                service: service.to_owned(),
                address: address.to_owned(),
            })
        })
        .collect())
}

/// Splits `host:port` (`192.168.1.20:5555`, `[fe80::1]:5555`). The port must be 1-65535.
pub fn split_host_port(address: &str) -> Option<(&str, u16)> {
    let (host, port) = address.rsplit_once(':')?;
    let port: u16 = port.parse().ok().filter(|p| *p > 0)?;
    let host = host
        .strip_prefix('[')
        .and_then(|h| h.strip_suffix(']'))
        .unwrap_or(host);
    let ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | ':' | '-' | '%'));
    ok.then_some((host, port))
}

/// Checks an address the user typed (`192.168.1.20:37099`) and returns it trimmed.
pub fn check_address(address: &str) -> Result<String, String> {
    let address = address.trim();
    match split_host_port(address) {
        Some(_) => Ok(address.to_owned()),
        None => Err(format!(
            "\"{address}\" isn't an address like 192.168.1.20:37099. Copy the IP address and port shown on your phone."
        )),
    }
}

/// Checks a pairing code the user typed: exactly 6 digits (spaces ignored).
pub fn check_pairing_code(code: &str) -> Result<String, String> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() == 6 && code.bytes().all(|b| b.is_ascii_digit()) {
        Ok(code)
    } else {
        Err("The pairing code is the 6 digits shown on your phone.".into())
    }
}

/// Result of `adb pair`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairOutput {
    /// Paired. `guid` is the phone's mDNS instance name (`adb-<serial>-<random>`) when adb prints it.
    Paired { guid: Option<String> },
    /// The phone rejected the code or password.
    WrongCode,
    /// Anything else, with adb's message.
    Failed(String),
}

/// Parses `adb pair` output (stdout and stderr together):
/// `Successfully paired to 192.168.1.20:37099 [guid=adb-R5CT1234ABC-AbCdEf]`.
pub fn parse_pair(output: &str) -> PairOutput {
    if let Some(line) = output.lines().find(|l| l.contains("Successfully paired")) {
        let guid = line
            .split_once("[guid=")
            .and_then(|(_, rest)| rest.split_once(']'))
            .map(|(g, _)| g.trim().to_owned())
            .filter(|g| !g.is_empty());
        return PairOutput::Paired { guid };
    }
    let lower = output.to_ascii_lowercase();
    if lower.contains("wrong password") || lower.contains("wrong pairing code") {
        return PairOutput::WrongCode;
    }
    let message = output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("adb pair failed")
        .to_owned();
    PairOutput::Failed(message)
}

/// Parses `adb connect` output. adb exits with 0 even when it fails, so the
/// text decides: `connected to X` and `already connected to X` are success.
pub fn parse_connect(output: &str) -> Result<(), String> {
    let line = output
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .unwrap_or("");
    if line.starts_with("connected to ") || line.starts_with("already connected to ") {
        Ok(())
    } else if line.is_empty() {
        Err("adb gave no answer".into())
    } else {
        Err(line.to_owned())
    }
}

/// The phone's Wi-Fi IPv4 address from `ip -f inet addr show wlan0`
/// (`inet 192.168.1.20/24 brd ... scope global wlan0`).
pub fn parse_ip_addr(output: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut tokens = line.split_whitespace();
        while let Some(token) = tokens.next() {
            if token == "inet" {
                let addr = tokens.next()?.split('/').next()?;
                return usable_ipv4(addr);
            }
        }
        None
    })
}

/// The phone's Wi-Fi IPv4 address from `ip route`
/// (`192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.20`).
/// Prefers a `wlan` interface; mobile data (`rmnet`, `ccmni`) is skipped.
pub fn parse_ip_route(output: &str) -> Option<String> {
    let mut fallback = None;
    for line in output.lines() {
        let tokens: Vec<&str> = line.split_whitespace().collect();
        let field = |name: &str| {
            tokens
                .iter()
                .position(|t| *t == name)
                .and_then(|i| tokens.get(i + 1))
                .copied()
        };
        let Some(src) = field("src").and_then(usable_ipv4) else {
            continue;
        };
        let dev = field("dev").unwrap_or("");
        if dev.starts_with("wlan") {
            return Some(src);
        }
        if fallback.is_none()
            && !dev.starts_with("rmnet")
            && !dev.starts_with("ccmni")
            && dev != "lo"
        {
            fallback = Some(src);
        }
    }
    fallback
}

fn usable_ipv4(addr: &str) -> Option<String> {
    let ip: std::net::Ipv4Addr = addr.parse().ok()?;
    (!ip.is_loopback() && !ip.is_unspecified() && !ip.is_link_local()).then(|| ip.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mdns_services_from_adb_37() {
        let out = "List of discovered mdns services\r\n\
                   adb-R5CT1234ABC-AbCdEf\t_adb-tls-connect._tcp\t192.168.1.20:41235\r\n\
                   studio-x1y2z3\t_adb-tls-pairing._tcp.\t192.168.1.20:37099\r\n\
                   garbage\r\n\
                   other\t_googlecast._tcp\t192.168.1.5:8009\r\n\r\n";
        let services = parse_mdns_services(out).unwrap();
        assert_eq!(
            services,
            [
                MdnsService {
                    instance: "adb-R5CT1234ABC-AbCdEf".into(),
                    service: CONNECT_SERVICE.into(),
                    address: "192.168.1.20:41235".into(),
                },
                MdnsService {
                    instance: "studio-x1y2z3".into(),
                    service: PAIRING_SERVICE.into(),
                    address: "192.168.1.20:37099".into(),
                },
            ]
        );
    }

    #[test]
    fn empty_mdns_list_and_missing_header() {
        assert!(
            parse_mdns_services("List of discovered mdns services\n\n")
                .unwrap()
                .is_empty()
        );
        assert!(parse_mdns_services("").is_err());
        assert!(parse_mdns_services("error: unknown command mdns\n").is_err());
    }

    #[test]
    fn host_port() {
        assert_eq!(
            split_host_port("192.168.1.20:5555"),
            Some(("192.168.1.20", 5555))
        );
        assert_eq!(split_host_port("[fe80::1]:41235"), Some(("fe80::1", 41235)));
        assert_eq!(split_host_port("192.168.1.20"), None);
        assert_eq!(split_host_port("192.168.1.20:0"), None);
        assert_eq!(split_host_port("192.168.1.20:70000"), None);
        assert_eq!(split_host_port(":5555"), None);
        assert_eq!(split_host_port("a b:5555"), None);
        assert_eq!(split_host_port("x;rm -rf:5555"), None);
    }

    #[test]
    fn typed_addresses_and_codes() {
        assert_eq!(
            check_address(" 192.168.1.20:37099 ").unwrap(),
            "192.168.1.20:37099"
        );
        assert!(check_address("192.168.1.20").is_err());
        assert_eq!(check_pairing_code("123 456").unwrap(), "123456");
        for bad in ["12345", "1234567", "12a456", ""] {
            assert!(check_pairing_code(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn pair_results() {
        assert_eq!(
            parse_pair("Successfully paired to 192.168.1.20:37099 [guid=adb-R5CT1234ABC-AbCdEf]\n"),
            PairOutput::Paired {
                guid: Some("adb-R5CT1234ABC-AbCdEf".into())
            }
        );
        assert_eq!(
            parse_pair("Successfully paired to 192.168.1.20:37099\n"),
            PairOutput::Paired { guid: None }
        );
        assert_eq!(
            parse_pair("Failed: Wrong password or connection was dropped.\n"),
            PairOutput::WrongCode
        );
        assert_eq!(
            parse_pair("error: protocol fault (couldn't read status message): No error\n"),
            PairOutput::Failed(
                "error: protocol fault (couldn't read status message): No error".into()
            )
        );
    }

    #[test]
    fn connect_results() {
        assert!(parse_connect("connected to 192.168.1.20:5555\n").is_ok());
        assert!(parse_connect("already connected to 192.168.1.20:5555\n").is_ok());
        assert_eq!(
            parse_connect("cannot connect to 127.0.0.1:1: No connection could be made because the target machine actively refused it. (10061)\n"),
            Err("cannot connect to 127.0.0.1:1: No connection could be made because the target machine actively refused it. (10061)".into())
        );
        assert!(
            parse_connect("failed to connect to '10.0.0.2:5555': Connection timed out\n").is_err()
        );
        assert!(parse_connect("").is_err());
    }

    #[test]
    fn ip_from_addr_show() {
        let out = "30: wlan0: <BROADCAST,MULTICAST,UP,LOWER_UP> mtu 1500 qdisc mq state UP group default qlen 3000\n\
                   \x20   inet 192.168.1.20/24 brd 192.168.1.255 scope global wlan0\n\
                   \x20      valid_lft forever preferred_lft forever\n";
        assert_eq!(parse_ip_addr(out).as_deref(), Some("192.168.1.20"));
        assert_eq!(parse_ip_addr("Device \"wlan0\" does not exist.\n"), None);
        assert_eq!(parse_ip_addr(""), None);
        assert_eq!(parse_ip_addr("    inet 127.0.0.1/8 scope host lo\n"), None);
    }

    #[test]
    fn ip_from_route() {
        let out = "10.12.0.0/16 dev rmnet_data0 proto kernel scope link src 10.12.3.4\n\
                   192.168.1.0/24 dev wlan0 proto kernel scope link src 192.168.1.20\n";
        assert_eq!(parse_ip_route(out).as_deref(), Some("192.168.1.20"));
        let mobile_only = "10.12.0.0/16 dev rmnet_data0 proto kernel scope link src 10.12.3.4\n";
        assert_eq!(parse_ip_route(mobile_only), None);
        let other_name = "192.168.43.0/24 dev swlan0 proto kernel scope link src 192.168.43.7\n";
        assert_eq!(parse_ip_route(other_name).as_deref(), Some("192.168.43.7"));
        assert_eq!(parse_ip_route("garbage\n"), None);
    }
}
