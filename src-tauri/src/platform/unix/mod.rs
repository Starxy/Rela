mod broker;
mod desktop;
mod install;
mod vault;

use super::{PlatformOps, os};
use crate::{
    config::schema::Resource,
    engine::{Deployment, ServiceState, toml_gen::Profile},
    protocol::{AppError, Result},
};
pub use install::helper_entry;
use std::{
    ffi::OsString,
    net::Ipv4Addr,
    time::{Duration, Instant},
};

pub(super) const SERVICE: AppError = AppError::new(
    "service_unavailable",
    "系统网络服务不可用，请检查安装状态或重新授权连接。",
);
pub(super) const AUTH: AppError =
    AppError::new("permission_required", "请在系统授权窗口确认网络服务操作。");
fn uid() -> u32 {
    unsafe { libc::getuid() }
}

#[derive(Default)]
pub struct Native;
impl PlatformOps for Native {
    fn readings(&self) -> Result<crate::engine::process::Readings> {
        Ok(broker::request(broker::Request::Observe)?
            .and_then(|s| s.readings)
            .unwrap_or_default())
    }
    fn protect(&self, data: &[u8]) -> Result<Vec<u8>> {
        vault::protect(data)
    }
    fn unprotect(&self, data: &[u8]) -> Result<Vec<u8>> {
        vault::unprotect(data)
    }
    fn clipboard_read(&self) -> Result<String> {
        desktop::clipboard_read()
    }
    fn clipboard_write(&self, text: &str) -> Result<()> {
        desktop::clipboard_write(text)
    }
    fn autostart(&self) -> Result<bool> {
        desktop::autostart()
    }
    fn set_autostart(&self, enabled: bool) -> Result<()> {
        desktop::set_autostart(enabled)
    }
    fn open_web(&self, url: &str) -> Result<()> {
        desktop::open_web(url)
    }
    fn open_resource(&self, r: &Resource) -> Result<()> {
        desktop::open_resource(r)
    }
    fn tun(&self, ip: Ipv4Addr) -> bool {
        desktop::tun(ip)
    }
    fn ping(&self, ip: Ipv4Addr) -> Option<u32> {
        desktop::ping(ip)
    }
    fn user_sid(&self) -> Result<String> {
        Ok(uid().to_string())
    }
    fn service_state(&self) -> Result<ServiceState> {
        Ok(broker::request(broker::Request::Inspect)?
            .map_or(ServiceState::NotInstalled, |s| s.state))
    }
    fn deployed(&self) -> Result<Option<Deployment>> {
        Ok(broker::request(broker::Request::Inspect)?.and_then(|s| s.deployment))
    }
    fn deploy(&self, profile: &Profile) -> Result<()> {
        let engine = crate::engine::assets::hash(env!("RELA_ENGINE_MANIFEST").as_bytes());
        let mut elevated = false;
        if !broker::request(broker::Request::Inspect)?.is_some_and(|s| s.engine == engine) {
            os::elevate("--network-install", uid())?;
            elevated = true;
        }
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = broker::request(broker::Request::Inspect)? {
                if elevated && status.engine != engine {
                    return Err(AppError::new(
                        "helper_version_mismatch",
                        "系统网络组件版本与当前应用不一致，请重新运行安装包完成更新。",
                    ));
                }
                if broker::request(broker::Request::Configure {
                    profile,
                    engine: engine.clone(),
                })?
                .is_some()
                {
                    return Ok(());
                }
            }
            if Instant::now() >= until {
                return Err(SERVICE);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    fn start_service(&self) -> Result<()> {
        broker::request(broker::Request::Start)?.ok_or(SERVICE)?;
        Ok(())
    }
    fn stop_service(&self) -> Result<()> {
        broker::request(broker::Request::Stop)?;
        Ok(())
    }
    fn uninstall(&self) -> Result<()> {
        if std::path::Path::new(os::ROOT)
            .try_exists()
            .map_err(|_| SERVICE)?
            || std::path::Path::new(os::UNIT_PATH)
                .try_exists()
                .map_err(|_| SERVICE)?
        {
            os::elevate("--network-remove", uid())?;
        }
        Ok(())
    }
}

// The only privileged entry points accept numeric UIDs or fixed operations.
fn parse_uid(value: &OsString) -> Result<u32> {
    value
        .to_str()
        .and_then(|s| s.parse().ok())
        .filter(|&id| id != 0 && id != u32::MAX)
        .ok_or(AUTH)
}
