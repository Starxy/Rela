mod autostart;
mod deploy;
mod dpapi;
mod elevate;
mod net;
mod open;
mod scm;
#[cfg(test)]
mod scm_tests;
mod security;
mod util;
use crate::{
    engine::{Deployment, ServiceState, toml_gen::Profile},
    protocol::Result,
};
pub use elevate::entry as helper_entry;
use std::net::Ipv4Addr;
#[derive(Default)]
pub struct Windows;
impl super::PlatformOps for Windows {
    fn readings(&self) -> Result<crate::engine::process::Readings> {
        let Some((pipe, pid)) = scm::running_pipe()? else {
            return Ok(Default::default());
        };
        let dir = security::service_directory()?.join("engine");
        security::trusted(&dir)?;
        crate::engine::assets::verified(crate::engine::assets::CLI, &dir)?;
        Ok(crate::engine::process::readings(
            &dir,
            crate::engine::toml_gen::PORTAL,
            crate::engine::process::Transport::NamedPipe { name: &pipe, pid },
        ))
    }
    fn autostart(&self) -> Result<bool> {
        autostart::read()
    }
    fn set_autostart(&self, enabled: bool) -> Result<()> {
        autostart::set(enabled)
    }
    fn clipboard_read(&self) -> Result<String> {
        clipboard_win::get_clipboard_string().map_err(|_| {
            crate::protocol::AppError::new("clipboard_read", "无法读取剪贴板文本，请手动粘贴。")
        })
    }
    fn clipboard_write(&self, text: &str) -> Result<()> {
        clipboard_win::set_clipboard_string(text).map_err(|_| {
            crate::protocol::AppError::new("clipboard_write", "剪贴板正被占用，请重试。")
        })
    }
    fn open_web(&self, url: &str) -> Result<()> {
        open::open_web(url)
    }
    fn open_resource(&self, resource: &crate::config::schema::Resource) -> Result<()> {
        open::open_resource(resource)
    }
    fn user_sid(&self) -> Result<String> {
        security::current_user_sid()
    }
    fn service_state(&self) -> Result<ServiceState> {
        scm::state()
    }
    fn deployed(&self) -> Result<Option<Deployment>> {
        deploy::metadata()
    }
    fn deploy(&self, profile: &Profile) -> Result<()> {
        elevate::deploy(profile)
    }
    fn uninstall(&self) -> Result<()> {
        elevate::uninstall()
    }
    fn start_service(&self) -> Result<()> {
        scm::start()
    }
    fn stop_service(&self) -> Result<()> {
        scm::stop()
    }
    fn tun(&self, ip: Ipv4Addr) -> bool {
        net::tun_has_ip("Rela", ip)
    }
    fn ping(&self, ip: Ipv4Addr) -> Option<u32> {
        net::ping(ip)
    }
    fn protect(&self, bytes: &[u8]) -> crate::protocol::Result<Vec<u8>> {
        dpapi::transform(bytes, true)
    }
    fn unprotect(&self, bytes: &[u8]) -> crate::protocol::Result<Vec<u8>> {
        dpapi::transform(bytes, false)
    }
}
