pub mod schema;
pub mod store;
pub mod sync;
pub mod validate;
use crate::protocol::{INVALID, Result};
use schema::{Cache, Manifest, Resource};
use serde::{Deserialize, Serialize};
use std::{net::Ipv4Addr, sync::LazyLock};

static BUNDLED_MANIFEST: LazyLock<Manifest> = LazyLock::new(|| {
    Manifest::parse(include_bytes!("../../../resources.json"))
        .expect("invalid bundled resources.json")
});
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u8,
    pub device_name: String,
    pub launch_at_login: bool,
    pub auto_connect: bool,
    pub network_override: Option<String>,
    pub peers_override: Option<Vec<String>>,
    pub private_mode: bool,
    pub disable_p2p: bool,
    pub gateway_ip: Option<Ipv4Addr>,
    pub custom_resources_url: Option<String>,
    pub ignored_release_version: Option<String>,
}
impl Default for Settings {
    fn default() -> Self {
        let host = hostname::get().unwrap_or_default();
        let name: String = host
            .to_string_lossy()
            .trim()
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
            .take(64)
            .collect();
        Self {
            schema_version: 1,
            device_name: if name.is_empty() {
                "Rela-PC".into()
            } else {
                name
            },
            launch_at_login: false,
            auto_connect: false,
            network_override: None,
            peers_override: None,
            private_mode: true,
            disable_p2p: true,
            gateway_ip: None,
            custom_resources_url: None,
            ignored_release_version: None,
        }
    }
}
impl Settings {
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != 1
            || !validate::label(&self.device_name, 64)
            || self
                .network_override
                .as_ref()
                .is_some_and(|n| !validate::label(n, 128))
            || self
                .peers_override
                .as_ref()
                .is_some_and(|p| !validate::peers(p))
            || self
                .custom_resources_url
                .as_ref()
                .is_some_and(|u| !validate::https(u))
        {
            return Err(INVALID);
        }
        Ok(())
    }
}
#[derive(Clone, Serialize, PartialEq)]
pub struct Effective {
    pub network: String,
    pub peers: Vec<String>,
    pub resources: Vec<Resource>,
}
pub fn bundled_manifest() -> &'static Manifest {
    &BUNDLED_MANIFEST
}
pub fn current_manifest(cache: Option<&Cache>) -> &Manifest {
    let bundled = bundled_manifest();
    match cache {
        Some(c) if !c.is_retired_placeholder() && !c.is_stale_mirror() => &c.manifest,
        _ => bundled,
    }
}
pub fn merge(s: &Settings, cache: Option<&Cache>) -> Effective {
    let manifest = current_manifest(cache);
    let network = s.network_override.as_deref().unwrap_or(&manifest.network);
    let peers = s
        .peers_override
        .clone()
        .unwrap_or_else(|| manifest.peer.clone());
    let resources = if network == manifest.network {
        manifest.resources.clone()
    } else {
        Vec::new()
    };
    Effective {
        network: network.into(),
        peers,
        resources,
    }
}
