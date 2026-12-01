use crate::protocol::Result;
#[cfg(windows)]
pub mod windows;
#[cfg(windows)]
pub use windows::Windows as Native;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::Linux as Native;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
pub use macos::MacOs as Native;

pub trait PlatformOps: Send + Sync {
    fn protect(&self, bytes: &[u8]) -> Result<Vec<u8>>;
    fn unprotect(&self, bytes: &[u8]) -> Result<Vec<u8>>;
}
#[cfg(not(windows))]
macro_rules! unsupported_platform {
    ($platform:ty) => {
        impl super::PlatformOps for $platform {
            fn protect(&self, _: &[u8]) -> crate::protocol::Result<Vec<u8>> {
                Err(crate::protocol::STORAGE)
            }
            fn unprotect(&self, _: &[u8]) -> crate::protocol::Result<Vec<u8>> {
                Err(crate::protocol::UNREADABLE)
            }
        }
    };
}
#[cfg(not(windows))]
pub(crate) use unsupported_platform;
