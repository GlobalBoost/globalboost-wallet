use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use url::{Host, Url};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EndpointScope {
    /// This computer only (127.0.0.0/8, ::1, localhost). Default.
    #[default]
    ThisComputer,
    /// Also the user's own network (10/8, 172.16/12, 192.168/16, fc00::/7, *.local).
    LocalNetwork,
}

/// Accept a model-server URL only if it points at this machine (or the LAN when allowed).
pub fn check_endpoint(raw: &str, scope: EndpointScope) -> Result<Url, String> {
    let url = Url::parse(raw.trim()).map_err(|e| format!("Not a valid address: {e}"))?;
    if url.scheme() != "http" && url.scheme() != "https" {
        return Err("Model servers are reached over http or https.".into());
    }
    if !url.username().is_empty() || url.password().is_some() {
        return Err("Do not put a user name or password in the address.".into());
    }
    let local = match url.host() {
        Some(Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            d == "localhost"
                || d.ends_with(".localhost")
                || (scope == EndpointScope::LocalNetwork && d.ends_with(".local"))
        }
        Some(Host::Ipv4(ip)) => {
            ip.is_loopback() || (scope == EndpointScope::LocalNetwork && (ip.is_private() || ip.is_link_local()))
        }
        Some(Host::Ipv6(ip)) => {
            ip.is_loopback()
                || (scope == EndpointScope::LocalNetwork && {
                    let seg = ip.segments()[0];
                    (seg & 0xfe00) == 0xfc00 || (seg & 0xffc0) == 0xfe80
                })
                || ip.to_ipv4_mapped().is_some_and(|v4| IpAddr::V4(v4).is_loopback())
        }
        None => false,
    };
    if !local {
        return Err(match scope {
            EndpointScope::ThisComputer => {
                "For privacy, the AI Studio only connects to models running on this computer (localhost). \
                 To use a model on another computer you own, allow your local network in Settings."
                    .into()
            }
            EndpointScope::LocalNetwork => {
                "For privacy, the AI Studio only connects to this computer or your own local network.".into()
            }
        });
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allows_loopback_only_by_default() {
        for ok in
            ["http://localhost:11434/v1", "http://127.0.0.1:1234/v1", "http://[::1]:8080/v1", "http://app.localhost:1"]
        {
            assert!(check_endpoint(ok, EndpointScope::ThisComputer).is_ok(), "{ok}");
        }
        for bad in [
            "https://api.openai.com/v1",
            "http://192.168.1.20:11434",
            "http://10.0.0.5:8080",
            "http://localhost.evil.com",
            "file:///etc/passwd",
            "http://user:pw@localhost:1",
        ] {
            assert!(check_endpoint(bad, EndpointScope::ThisComputer).is_err(), "{bad}");
        }
    }

    #[test]
    fn lan_when_allowed() {
        assert!(check_endpoint("http://192.168.1.20:11434", EndpointScope::LocalNetwork).is_ok());
        assert!(check_endpoint("http://gpu-box.local:11434", EndpointScope::LocalNetwork).is_ok());
        assert!(check_endpoint("http://8.8.8.8", EndpointScope::LocalNetwork).is_err());
    }
}
