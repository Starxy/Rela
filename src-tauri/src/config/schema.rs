use super::validate;
use crate::protocol::{INVALID, Result};
use serde::{Deserialize, Serialize};
use std::{collections::HashSet, net::Ipv4Addr};
pub const MAX_BYTES: usize = 512 * 1024;

#[derive(Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Ssh,
    Web,
    Nas,
}
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Resource {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub address: String,
    pub port: Option<u16>,
    #[serde(default)]
    pub description: String,
}
impl Resource {
    pub fn validate(&self) -> bool {
        validate::label(&self.id, 128)
            && validate::label(&self.name, 128)
            && self.description.chars().count() <= 1024
            && !self.description.chars().any(char::is_control)
            && match self.kind {
                Kind::Ssh => validate::host(&self.address) && self.port.is_some_and(|p| p > 0),
                Kind::Web => {
                    validate::web(&self.address).is_some() && self.port.is_none_or(|p| p > 0)
                }
                Kind::Nas => {
                    validate::unc(&self.address).is_some() && self.port.is_none_or(|p| p > 0)
                }
            }
    }
}
#[derive(Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub schema_version: u8,
    pub version: u64,
    pub network: String,
    pub peer: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gateway: Option<Ipv4Addr>,
    pub resources: Vec<Resource>,
}
impl Manifest {
    pub fn validate(&self) -> Result<()> {
        let mut ids = HashSet::new();
        if self.schema_version != 1
            || !validate::label(&self.network, 128)
            || !validate::peers(&self.peer)
            || self.gateway.is_some_and(|ip| {
                ip.is_unspecified() || ip.is_loopback() || ip.is_multicast() || ip.is_broadcast()
            })
            || self.resources.len() > 256
            || !self
                .resources
                .iter()
                .all(|r| r.validate() && ids.insert(&r.id))
        {
            return Err(INVALID);
        }
        Ok(())
    }
    pub fn parse(data: &[u8]) -> Result<Self> {
        if data.len() > MAX_BYTES {
            return Err(INVALID);
        }
        let manifest: Self = serde_json::from_slice(data).map_err(|_| INVALID)?;
        manifest.validate()?;
        Ok(manifest)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cache {
    pub manifest: Manifest,
    pub source_url: String,
    pub etag: Option<String>,
    pub synced_at: String,
}
