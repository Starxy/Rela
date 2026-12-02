use crate::protocol::{AppError, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{LazyLock, OnceLock},
};

pub const CORE: &str = if cfg!(windows) {
    "easytier-core.exe"
} else {
    "easytier-core"
};
pub const CLI: &str = if cfg!(windows) {
    "easytier-cli.exe"
} else {
    "easytier-cli"
};
static RESOURCES: OnceLock<PathBuf> = OnceLock::new();

pub fn set_resources(dir: PathBuf) {
    let _ = RESOURCES.set(dir);
}

pub const INTEGRITY: AppError = AppError::new(
    "engine_integrity_failed",
    "网络引擎组件不完整，请重新解压或安装 Rela。",
);
#[derive(Deserialize)]
pub struct AssetLock {
    pub version: String,
    pub files: BTreeMap<String, String>,
}
pub static LOCK: LazyLock<AssetLock> = LazyLock::new(|| {
    serde_json::from_str(env!("RELA_ENGINE_MANIFEST")).expect("validated engine lock")
});
pub fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
pub fn bundle() -> Result<PathBuf> {
    if let Some(dir) = RESOURCES.get() {
        let path = dir.join("engine");
        if !cfg!(debug_assertions) || path.join(CLI).is_file() {
            return Ok(path);
        }
    }
    #[cfg(debug_assertions)]
    {
        let os = if cfg!(windows) {
            "easytier"
        } else {
            std::env::consts::OS
        };
        Ok(Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("binaries")
            .join(os))
    }
    #[cfg(not(debug_assertions))]
    {
        // The Windows installer helper runs before Tauri initializes.
        let exe = std::env::current_exe().map_err(|_| INTEGRITY)?;
        Ok(exe.parent().ok_or(INTEGRITY)?.join("engine"))
    }
}
pub fn verified(name: &str, dir: &Path) -> Result<Vec<u8>> {
    let expected = LOCK.files.get(name).ok_or(INTEGRITY)?;
    let bytes = fs::read(dir.join(name)).map_err(|_| INTEGRITY)?;
    if hash(&bytes) != *expected {
        return Err(INTEGRITY);
    }
    Ok(bytes)
}
pub fn verify(dir: &Path) -> Result<()> {
    for name in [CORE, CLI] {
        verified(name, dir)?;
    }
    #[cfg(windows)]
    verified("wintun.dll", dir)?;
    Ok(())
}
