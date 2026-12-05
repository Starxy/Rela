use crate::{
    config::sync::{Fetch, Response},
    protocol::{AppError, INVALID, Result},
    state::{Backend, publish},
};
use semver::Version;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
const API: &str = "https://api.github.com/repos/Starxy/Rela/releases/latest";
const MIRROR: &str =
    "https://gh-proxy.org/https://api.github.com/repos/Starxy/Rela/releases/latest";
const UNAVAILABLE: AppError = AppError::new("update_unavailable", "暂时无法检查新版，请稍后重试。");
#[derive(Deserialize)]
struct Remote {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}
#[derive(Clone, Serialize, PartialEq, Eq, Debug)]
pub struct Release {
    pub version: String,
    pub tag: String,
}
fn version(tag: &str) -> Result<Version> {
    if tag.len() > 90 {
        return Err(INVALID);
    }
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| INVALID)
}
pub fn latest(fetch: &dyn Fetch, current: &str) -> Result<Option<Release>> {
    for url in [API, MIRROR] {
        match fetch.get(url, None, 4) {
            Ok(Response::Bytes(bytes, _)) => {
                let Ok(r) = serde_json::from_slice::<Remote>(&bytes) else {
                    continue;
                };
                let Ok(v) = version(&r.tag_name) else {
                    continue;
                };
                return Ok((!r.draft
                    && !r.prerelease
                    && v.pre.is_empty()
                    && v.cmp_precedence(&version(current)?).is_gt())
                .then(|| Release {
                    version: v.to_string(),
                    tag: r.tag_name,
                }));
            }
            Ok(Response::Missing) => return Ok(None),
            _ => (),
        }
    }
    Err(UNAVAILABLE)
}
pub fn check(app: &AppHandle) -> Result<Option<Release>> {
    let state = app.state::<Backend>();
    let _lock = state.checking.lock().unwrap_or_else(|p| p.into_inner());
    let client = state.http().map_err(|_| UNAVAILABLE)?;
    let release = latest(&client, env!("CARGO_PKG_VERSION"))?;
    let mut d = state.lock();
    d.release = release.clone();
    d.snapshot.update = visible(
        release.clone(),
        d.snapshot.settings.ignored_release_version.as_deref(),
    );
    publish(app, &mut d);
    Ok(release)
}
pub fn visible(release: Option<Release>, ignored: Option<&str>) -> Option<Release> {
    release.filter(|r| Some(r.version.as_str()) != ignored)
}
pub fn ignore(app: &AppHandle, version: &str) -> Result<()> {
    let state = app.state::<Backend>();
    let _storage = state.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
    let mut config = {
        let d = state.lock();
        if d.release.as_ref().is_none_or(|r| r.version != version) {
            return Err(INVALID);
        }
        d.snapshot.settings.clone()
    };
    config.ignored_release_version = Some(version.into());
    state.store.write_settings(&config)?;
    let mut d = state.lock();
    d.snapshot.settings.ignored_release_version = Some(version.into());
    d.snapshot.update = visible(
        d.release.clone(),
        d.snapshot.settings.ignored_release_version.as_deref(),
    );
    publish(app, &mut d);
    Ok(())
}
pub fn open(app: &AppHandle, version: &str) -> Result<()> {
    let state = app.state::<Backend>();
    let tag = {
        let d = state.lock();
        d.release
            .as_ref()
            .filter(|r| r.version == version)
            .map(|r| r.tag.clone())
            .ok_or(INVALID)?
    };
    state.store.platform.open_web(&format!(
        "https://github.com/Starxy/Rela/releases/tag/{tag}"
    ))
}
