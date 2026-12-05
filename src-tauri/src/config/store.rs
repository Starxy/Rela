use super::{Settings, schema::Cache};
use crate::{
    platform::PlatformOps,
    protocol::{INVALID, KEY, NETWORK_KEY, Result, STORAGE, UNREADABLE},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::Arc,
};
use tempfile::NamedTempFile;
use zeroize::{ZeroizeOnDrop, Zeroizing};

#[derive(Serialize, Deserialize, ZeroizeOnDrop)]
#[serde(transparent)]
pub struct Secret(String);
impl Secret {
    pub fn parse(input: &str) -> Result<Self> {
        let key = input.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}');
        if key.len() != 44
            || STANDARD
                .decode(key)
                .ok()
                .is_none_or(|v| Zeroizing::new(v).len() != 32)
        {
            return Err(KEY);
        }
        Ok(Self(key.into()))
    }
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Credential {
    pub network_name: String,
    pub credential_secret: Secret,
}

pub fn atomic(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or(STORAGE)?;
    fs::create_dir_all(parent).map_err(|_| STORAGE)?;
    let mut tmp = NamedTempFile::new_in(parent).map_err(|_| STORAGE)?;
    tmp.write_all(data)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| STORAGE)?;
    tmp.persist(path).map_err(|_| STORAGE)?;
    Ok(())
}
fn read(path: &Path, limit: usize) -> Result<Option<Vec<u8>>> {
    match fs::File::open(path) {
        Ok(f) => {
            let mut bytes = Vec::new();
            f.take(limit as u64 + 1)
                .read_to_end(&mut bytes)
                .map_err(|_| STORAGE)?;
            if bytes.len() > limit {
                Err(INVALID)
            } else {
                Ok(Some(bytes))
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(STORAGE),
    }
}
fn backup_corrupt(path: &Path) {
    let backup = path.with_extension("json.bak");
    if fs::rename(path, &backup).is_err() {
        let _ = fs::copy(path, &backup);
        let _ = fs::remove_file(path);
    }
}
pub struct Store {
    pub directory: PathBuf,
    pub platform: Arc<dyn PlatformOps>,
}
impl Store {
    pub fn settings(&self) -> Result<Settings> {
        let path = self.directory.join("settings.json");
        let bytes = match read(&path, 65536) {
            Ok(Some(bytes)) => bytes,
            Ok(None) => return Ok(Settings::default()),
            Err(INVALID) => {
                backup_corrupt(&path);
                return Ok(Settings::default());
            }
            Err(e) => return Err(e),
        };
        match serde_json::from_slice::<Settings>(&bytes) {
            Ok(s) if s.validate().is_ok() => Ok(s),
            _ => {
                backup_corrupt(&path);
                Ok(Settings::default())
            }
        }
    }
    pub fn cache(&self) -> Option<Cache> {
        let bytes = read(
            &self.directory.join("resources.cache.json"),
            super::schema::MAX_BYTES * 2,
        )
        .ok()??;
        let cache: Cache = serde_json::from_slice(&bytes).ok()?;
        cache.manifest.validate().ok()?;
        (!cache.is_retired_placeholder() && !cache.is_stale_mirror()).then_some(cache)
    }
    pub fn write_settings(&self, settings: &Settings) -> Result<()> {
        settings.validate()?;
        atomic(
            &self.directory.join("settings.json"),
            &serde_json::to_vec_pretty(settings).map_err(|_| INVALID)?,
        )
    }
    pub fn write_cache(&self, cache: &Cache) -> Result<()> {
        cache.manifest.validate()?;
        atomic(
            &self.directory.join("resources.cache.json"),
            &serde_json::to_vec(cache).map_err(|_| INVALID)?,
        )
    }
    pub fn credential(&self) -> Result<Option<Credential>> {
        let Some(encrypted) = read(&self.directory.join("credential.bin"), 65536)? else {
            return Ok(None);
        };
        let decrypted = Zeroizing::new(self.platform.unprotect(&encrypted)?);
        let key: Credential = serde_json::from_slice(&decrypted).map_err(|_| UNREADABLE)?;
        Secret::parse(key.credential_secret.expose()).map_err(|_| UNREADABLE)?;
        Ok(Some(key))
    }
    // Callers serialize mutations. A crash between renames is fail-closed:
    // every connect independently checks the encrypted credential's network binding.
    pub fn save(
        &self,
        settings: &Settings,
        network: &str,
        replacement: Option<Secret>,
        clear: bool,
    ) -> Result<()> {
        self.save_with_network_change(settings, network, true, replacement, clear)
    }
    pub fn save_with_network_change(
        &self,
        settings: &Settings,
        network: &str,
        network_changed: bool,
        replacement: Option<Secret>,
        clear: bool,
    ) -> Result<()> {
        settings.validate()?;
        let path = self.directory.join("credential.bin");
        if clear && replacement.is_some() {
            return Err(INVALID);
        }
        let changed = clear || replacement.is_some();
        // Best-effort snapshot for rollback; oversized/corrupt files must still be clearable/replaceable.
        let old = if changed {
            read(&path, 65536).ok().flatten()
        } else {
            None
        };
        if let Some(key) = replacement {
            let bytes = Zeroizing::new(
                serde_json::to_vec(&Credential {
                    network_name: network.into(),
                    credential_secret: key,
                })
                .map_err(|_| KEY)?,
            );
            atomic(&path, &self.platform.protect(&bytes)?)?;
        } else if clear {
            match fs::remove_file(&path) {
                Ok(()) => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(_) => return Err(STORAGE),
            }
        } else if network_changed
            && self
                .credential()?
                .is_some_and(|c| c.network_name != network)
        {
            return Err(NETWORK_KEY);
        }
        let result = self.write_settings(settings);
        if result.is_err() && changed {
            if let Some(bytes) = old {
                let _ = atomic(&path, &bytes);
            } else if path.exists() {
                let _ = fs::remove_file(&path);
            }
        }
        result
    }
}
