//! Which server addresses the app is willing to talk to.

use std::net::{Ipv4Addr, Ipv6Addr};

use url::{Host, Url};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum UrlError {
    #[error("Enter a server address such as https://momentum.example.com.")]
    Invalid,
    #[error("Use only the server's address, without a path, query or sign-in details.")]
    NotAnOrigin,
    #[error("This server is on the internet, so it must use https://.")]
    HttpsRequired,
    #[error("http:// is not encrypted. Allow it for this local network server, or use https://.")]
    NeedsInsecureOptIn,
}

/// Validates what the user typed and returns the origin, such as `https://host:8443`.
///
/// `https` is always accepted. `http` is accepted for this computer, and for
/// local network addresses only when `allow_insecure` is set.
pub fn parse(input: &str, allow_insecure: bool) -> Result<Url, UrlError> {
    let input = input.trim();
    let with_scheme = if input.contains("://") {
        input.to_owned()
    } else {
        format!("https://{input}")
    };
    let url = Url::parse(&with_scheme).map_err(|_| UrlError::Invalid)?;
    let host = url.host().ok_or(UrlError::Invalid)?;

    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || url.path() != "/"
    {
        return Err(UrlError::NotAnOrigin);
    }

    match url.scheme() {
        "https" => Ok(url),
        "http" if is_this_computer(&host) => Ok(url),
        "http" if !is_local_network(&host) => Err(UrlError::HttpsRequired),
        "http" if allow_insecure => Ok(url),
        "http" => Err(UrlError::NeedsInsecureOptIn),
        _ => Err(UrlError::Invalid),
    }
}

fn is_this_computer(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => *name == "localhost" || name.ends_with(".localhost"),
        Host::Ipv4(ip) => ip.is_loopback(),
        Host::Ipv6(ip) => ip.is_loopback(),
    }
}

fn is_local_network(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => {
            !name.contains('.')
                || [".local", ".lan", ".home.arpa", ".internal"]
                    .iter()
                    .any(|suffix| name.ends_with(suffix))
        }
        Host::Ipv4(ip) => is_private_v4(*ip),
        Host::Ipv6(ip) => is_private_v6(*ip),
    }
}

fn is_private_v4(ip: Ipv4Addr) -> bool {
    // 100.64.0.0/10 is used by overlay networks such as Tailscale.
    let shared = ip.octets()[0] == 100 && (64..128).contains(&ip.octets()[1]);
    ip.is_private() || ip.is_link_local() || shared
}

fn is_private_v6(ip: Ipv6Addr) -> bool {
    ip.is_unique_local() || ip.is_unicast_link_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn origin(input: &str, allow: bool) -> Result<String, UrlError> {
        parse(input, allow).map(|u| u.origin().ascii_serialization())
    }

    #[test]
    fn assumes_https_when_no_scheme_is_given() {
        assert_eq!(
            origin(" momentum.example.com/ ", false).as_deref(),
            Ok("https://momentum.example.com")
        );
    }

    #[test]
    fn allows_http_on_this_computer() {
        for address in [
            "http://localhost:8080",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
        ] {
            assert!(parse(address, false).is_ok(), "{address}");
        }
    }

    #[test]
    fn local_network_http_needs_opting_in() {
        for address in [
            "http://192.168.1.20:8080",
            "http://homelab.local",
            "http://100.100.1.2",
        ] {
            assert_eq!(
                origin(address, false),
                Err(UrlError::NeedsInsecureOptIn),
                "{address}"
            );
            assert!(origin(address, true).is_ok(), "{address}");
        }
    }

    #[test]
    fn public_http_is_refused_even_when_opted_in() {
        for address in [
            "http://momentum.example.com",
            "http://8.8.8.8",
            "http://localhost.evil.com",
        ] {
            assert_eq!(
                origin(address, true),
                Err(UrlError::HttpsRequired),
                "{address}"
            );
        }
    }

    #[test]
    fn refuses_anything_beyond_an_origin() {
        for address in [
            "https://user:pw@example.com",
            "https://example.com/path",
            "https://example.com/?a=1",
        ] {
            assert_eq!(
                origin(address, false),
                Err(UrlError::NotAnOrigin),
                "{address}"
            );
        }
    }

    #[test]
    fn refuses_other_schemes_and_nonsense() {
        for address in ["", "ftp://example.com", "https://", "not a url"] {
            assert!(origin(address, true).is_err(), "{address:?}");
        }
    }
}
