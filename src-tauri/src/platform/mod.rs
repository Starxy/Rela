use crate::protocol::Result;
use crate::{
    engine::{Deployment, ServiceState, toml_gen::Profile},
    protocol::AppError,
};
use std::net::Ipv4Addr;
const UNSUPPORTED: AppError = AppError::new("unsupported_platform", "此平台尚未支持网络服务。");
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use windows::Windows as Native;
#[cfg(unix)]
pub mod unix;
#[cfg(unix)]
pub use unix::Native;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod os;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod os;

pub trait PlatformOps: Send + Sync {
    fn readings(&self) -> Result<crate::engine::process::Readings> {
        Err(UNSUPPORTED)
    }
    fn autostart(&self) -> Result<bool> {
        Err(UNSUPPORTED)
    }
    fn set_autostart(&self, _: bool) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn clipboard_read(&self) -> Result<String> {
        Err(UNSUPPORTED)
    }
    fn clipboard_write(&self, _: &str) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn open_resource(&self, _: &crate::config::schema::Resource) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn open_web(&self, _: &str) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn user_sid(&self) -> Result<String> {
        Err(UNSUPPORTED)
    }
    fn service_state(&self) -> Result<ServiceState> {
        Err(UNSUPPORTED)
    }
    fn deployed(&self) -> Result<Option<Deployment>> {
        Err(UNSUPPORTED)
    }
    fn deploy(&self, _: &Profile) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn start_service(&self) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn stop_service(&self) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn uninstall(&self) -> Result<()> {
        Err(UNSUPPORTED)
    }
    fn tun(&self, _: Ipv4Addr) -> bool {
        false
    }
    fn ping(&self, _: Ipv4Addr) -> Option<u32> {
        None
    }
    fn protect(&self, bytes: &[u8]) -> Result<Vec<u8>>;
    fn unprotect(&self, bytes: &[u8]) -> Result<Vec<u8>>;
}
