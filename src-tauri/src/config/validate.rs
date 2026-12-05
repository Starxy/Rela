use std::{collections::HashSet, net::IpAddr};
use url::Url;
pub fn label(s: &str, max: usize) -> bool {
    !s.is_empty() && s.trim() == s && s.chars().count() <= max && !s.chars().any(char::is_control)
}
pub fn host(s: &str) -> bool {
    s.parse::<IpAddr>().is_ok()
        || (!s.is_empty()
            && s.len() <= 253
            && s.split('.').all(|part| {
                !part.is_empty()
                    && part.len() <= 63
                    && !part.starts_with('-')
                    && !part.ends_with('-')
                    && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
            }))
}
fn parsed(s: &str) -> Option<Url> {
    if !label(s, 2048) || s.contains(['\\', '"', ' ']) {
        return None;
    }
    let u = Url::parse(s).ok()?;
    (u.has_host()
        && u.username().is_empty()
        && u.password().is_none()
        && !s
            .split_once("://")?
            .1
            .split(['/', '?', '#'])
            .next()?
            .contains('@'))
    .then_some(u)
}
pub fn web(s: &str) -> Option<Url> {
    parsed(s).filter(|u| {
        matches!(u.scheme(), "http" | "https") && u.port_or_known_default().is_some_and(|p| p > 0)
    })
}
pub fn https(s: &str) -> bool {
    web(s).is_some_and(|u| u.scheme() == "https")
}
pub fn peers(peers: &[String]) -> bool {
    let mut seen = HashSet::new();
    (1..=16).contains(&peers.len())
        && peers.iter().all(|s| {
            parsed(s).is_some_and(|u| {
                matches!(u.scheme(), "tcp" | "udp" | "quic" | "ws" | "wss")
                    && u.port_or_known_default().is_some_and(|p| p > 0)
                    && u.query().is_none()
                    && u.fragment().is_none()
                    && seen.insert(u)
            })
        })
}
pub fn unc(s: &str) -> Option<&str> {
    let mut parts = s.strip_prefix(r"\\")?.split('\\');
    let server = parts.next()?;
    if !host(server) || server == "." {
        return None;
    }
    let valid = |p: &str| {
        !p.is_empty()
            && !p.ends_with(['.', ' '])
            && !p
                .chars()
                .any(|c| c.is_control() || r#"<>:"/|?*"#.contains(c))
    };
    (valid(parts.next()?) && parts.all(valid) && s.len() <= 2048).then_some(server)
}
