use crate::protocol::{AppError, Result};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::LazyLock,
};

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
    let exe = std::env::current_exe().map_err(|_| INTEGRITY)?;
    let path = exe.parent().ok_or(INTEGRITY)?.join("engine");
    #[cfg(debug_assertions)]
    if !path.exists() {
        return Ok(Path::new(env!("CARGO_MANIFEST_DIR")).join("binaries/easytier"));
    }
    Ok(path)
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
    for name in ["easytier-core.exe", "easytier-cli.exe", "wintun.dll"] {
        verified(name, dir)?;
    }
    Ok(())
}
