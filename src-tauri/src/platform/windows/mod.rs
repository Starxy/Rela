mod deploy;
mod dpapi;
mod elevate;
mod net;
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
