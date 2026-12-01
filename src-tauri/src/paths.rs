use crate::protocol::{Result, STORAGE};
use std::{
    env,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct Paths {
    pub config: PathBuf,
    pub logs: PathBuf,
    pub webview: PathBuf,
}
impl Paths {
    pub fn resolve(exe_dir: &Path, roaming: &Path, local: &Path) -> Self {
        let data = exe_dir.join("data");
        let (config, runtime) = if exe_dir.join("portable.txt").is_file() {
            (data.clone(), data)
        } else {
            (
                roaming.join("com.starxy.rela"),
                local.join("com.starxy.rela"),
            )
        };
        Self {
            config: config.join("config"),
            logs: runtime.join("logs"),
            webview: runtime.join("webview"),
        }
    }
    pub fn current() -> Result<Self> {
        let exe = env::current_exe().map_err(|_| STORAGE)?;
        let roaming = dirs::config_dir().ok_or(STORAGE)?;
        let local = dirs::data_local_dir().ok_or(STORAGE)?;
        Ok(Self::resolve(
            exe.parent().ok_or(STORAGE)?,
            &roaming,
            &local,
        ))
    }
}
