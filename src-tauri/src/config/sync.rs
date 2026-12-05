use super::{
    schema::{Cache, MAX_BYTES, Manifest},
    validate,
};
use crate::protocol::{Result, SYNC};
use chrono::Utc;
use reqwest::{
    blocking::Client,
    header::{CACHE_CONTROL, ETAG, IF_NONE_MATCH},
    redirect::Policy,
};
use std::{io::Read, sync::LazyLock, time::Duration};
pub const MIRROR: &str = "https://cdn.jsdelivr.net/gh/Starxy/Rela@main/resources.json";
pub const OFFICIAL: &str =
    "https://raw.githubusercontent.com/Starxy/Rela/refs/heads/main/resources.json";

impl Cache {
    pub(super) fn is_retired_placeholder(&self) -> bool {
        // Manifest versions can go backwards. Match only the published prototype
        // from the two default sources, leaving custom catalogs and rollbacks intact.
        static PLACEHOLDER: LazyLock<Manifest> = LazyLock::new(|| {
            Manifest::parse(include_bytes!("legacy-placeholder.json"))
                .expect("invalid legacy fixture")
        });
        matches!(self.source_url.as_str(), MIRROR | OFFICIAL) && self.manifest == *PLACEHOLDER
    }
    pub(super) fn is_stale_mirror(&self) -> bool {
        self.source_url == MIRROR && self.manifest.version < super::bundled_manifest().version
    }
}
pub enum Response {
    Missing,
    Unchanged,
    Bytes(Vec<u8>, Option<String>),
}
pub trait Fetch {
    fn get(&self, url: &str, etag: Option<&str>, seconds: u64) -> Result<Response>;
}
#[derive(Clone)]
pub struct Http(Client);
impl Http {
    pub fn new() -> Result<Self> {
        Client::builder()
            .https_only(true)
            .redirect(Policy::limited(3))
            .user_agent(concat!("Rela/", env!("CARGO_PKG_VERSION")))
            .build()
            .map(Self)
            .map_err(|_| SYNC)
    }
}
impl Fetch for Http {
    fn get(&self, url: &str, etag: Option<&str>, seconds: u64) -> Result<Response> {
        let mut req = self.0.get(url).timeout(Duration::from_secs(seconds));
        if matches!(url, MIRROR | OFFICIAL) {
            req = req.header(CACHE_CONTROL, "no-cache");
        }
        if let Some(tag) = etag {
            req = req.header(IF_NONE_MATCH, tag);
        }
        let res = req.send().map_err(|_| SYNC)?;
        if res.status().as_u16() == 404 {
            // A mirror may also serve its own HTML 404. Only GitHub's structured
            // response means that the releases/latest endpoint has no release.
            let mut body = Vec::new();
            res.take(8193).read_to_end(&mut body).map_err(|_| SYNC)?;
            #[derive(serde::Deserialize)]
            struct GithubError {
                message: String,
                documentation_url: String,
            }
            let missing = body.len() <= 8192
                && serde_json::from_slice::<GithubError>(&body).is_ok_and(|e| {
                    e.message == "Not Found"
                        && e.documentation_url.starts_with("https://docs.github.com/")
                });
            return if missing {
                Ok(Response::Missing)
            } else {
                Err(SYNC)
            };
        }
        if res.status().as_u16() == 304 {
            return Ok(Response::Unchanged);
        }
        if res.status().as_u16() != 200
            || res.content_length().is_some_and(|n| n > MAX_BYTES as u64)
        {
            return Err(SYNC);
        }
        let tag = res
            .headers()
            .get(ETAG)
            .and_then(|v| v.to_str().ok())
            .map(String::from);
        let mut body = Vec::new();
        res.take(MAX_BYTES as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|_| SYNC)?;
        if body.len() > MAX_BYTES {
            return Err(SYNC);
        }
        Ok(Response::Bytes(body, tag))
    }
}
pub fn fetch_manifest(
    client: &dyn Fetch,
    custom: Option<&str>,
    previous: Option<&Cache>,
) -> Result<Cache> {
    let bundled_version = super::bundled_manifest().version;
    let previous_default = previous.filter(|c| {
        matches!(c.source_url.as_str(), MIRROR | OFFICIAL) && !c.is_retired_placeholder()
    });
    let baseline_version =
        previous_default.map_or(bundled_version, |c| bundled_version.max(c.manifest.version));
    let prefer_official = custom.is_none()
        && previous_default
            .is_some_and(|c| c.source_url == OFFICIAL && c.manifest.version > bundled_version);
    let defaults = if prefer_official {
        [OFFICIAL, MIRROR]
    } else {
        [MIRROR, OFFICIAL]
    };
    let mut sources: Vec<&str> = Vec::with_capacity(3);
    for url in custom.into_iter().chain(defaults) {
        if validate::https(url) && !sources.contains(&url) {
            sources.push(url);
        }
    }
    for url in sources {
        let is_custom = custom == Some(url);
        let existing = previous.filter(|c| {
            c.source_url == url
                && (is_custom
                    || (!c.is_retired_placeholder()
                        && !(url == MIRROR && c.manifest.version < baseline_version)))
        });
        let etag = existing.and_then(|c| c.etag.as_deref());
        let response = client.get(url, etag, if url == OFFICIAL { 5 } else { 4 });
        let time = Utc::now().to_rfc3339();
        match response {
            Ok(Response::Unchanged) if etag.is_some() => {
                let mut cache = existing.unwrap().clone();
                cache.synced_at = time;
                return Ok(cache);
            }
            Ok(Response::Bytes(bytes, etag)) => {
                if let Ok(manifest) = Manifest::parse(&bytes) {
                    let cache = Cache {
                        manifest,
                        etag,
                        source_url: url.into(),
                        synced_at: time,
                    };
                    if !is_custom
                        && (cache.is_retired_placeholder()
                            || (url == MIRROR && cache.manifest.version < baseline_version))
                    {
                        continue;
                    }
                    return Ok(cache);
                }
            }
            _ => (),
        }
    }
    Err(SYNC)
}
