use serde::Serialize;
use std::{error::Error, fmt};

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
pub struct AppError {
    pub code: &'static str,
    pub message: &'static str,
}
pub type Result<T> = std::result::Result<T, AppError>;
impl AppError {
    pub const fn new(code: &'static str, message: &'static str) -> Self {
        Self { code, message }
    }
}
impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message)
    }
}
impl Error for AppError {}
pub const INVALID: AppError = AppError::new("invalid_config", "配置格式不正确，请检查输入。");
pub const STORAGE: AppError = AppError::new("storage_error", "无法读写本机配置，请检查目录权限。");
pub const KEY: AppError = AppError::new(
    "invalid_credential",
    "凭据格式不正确，请完整复制管理员提供的凭据。",
);
pub const UNREADABLE: AppError =
    AppError::new("credential_unreadable", "本机无法解密此凭据，请重新粘贴。");
pub const NETWORK_KEY: AppError = AppError::new(
    "credential_network_mismatch",
    "更换网络时，请同时填写该网络的新凭据。",
);
pub const SYNC: AppError =
    AppError::new("sync_failed", "配置源暂时不可用，正在使用上次可用的线路。");
