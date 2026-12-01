use super::{
    schema::{Cache, MAX_BYTES, Manifest},
    validate,
};
use crate::protocol::{Result, SYNC};
use chrono::Utc;
use reqwest::{
    blocking::Client,
    header::{ETAG, IF_NONE_MATCH},
    redirect::Policy,
};
use std::{io::Read, time::Duration};
pub const MIRROR: &str = "https://cdn.jsdelivr.net/gh/Starxy/Rela@main/resources.json";
pub const OFFICIAL: &str =
    "https://raw.githubusercontent.com/Starxy/Rela/refs/heads/main/resources.json";
pub enum Response {
    Missing,
    Unchanged,
    Bytes(Vec<u8>, Option<String>),
}
pub trait Fetch {
    fn get(&self, url: &str, etag: Option<&str>, seconds: u64) -> Result<Response>;
}
pub struct Http(Client);
impl Http {
    pub fn new() -> Result<Self> {
        Client::builder()
            .https_only(true)
            .redirect(Policy::limited(3))
            .user_agent("Rela/0.2.0")
            .build()
            .map(Self)
            .map_err(|_| SYNC)
    }
}
impl Fetch for Http {
    fn get(&self, url: &str, etag: Option<&str>, seconds: u64) -> Result<Response> {
        let mut req = self.0.get(url).timeout(Duration::from_secs(seconds));
        if let Some(tag) = etag {
            req = req.header(IF_NONE_MATCH, tag);
        }
        let res = req.send().map_err(|_| SYNC)?;
        if res.status().as_u16() == 404 {
            return Ok(Response::Missing);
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
    for url in custom.into_iter().chain([MIRROR, OFFICIAL]) {
        if !validate::https(url) {
            continue;
        }
        let existing = previous.filter(|c| c.source_url == url);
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
                    return Ok(Cache {
                        manifest,
                        etag,
                        source_url: url.into(),
                        synced_at: time,
                    });
                }
            }
            _ => (),
        }
    }
    Err(SYNC)
}
