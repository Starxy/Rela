use crate::{
    config::{Effective, Settings, store::Secret},
    protocol::{INVALID, KEY, Result},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use x25519_dalek::{X25519_BASEPOINT_BYTES, x25519};
use zeroize::Zeroizing;
pub const INSTANCE: &str = "5f9e7c9b-747a-47e5-b62b-3c2b607c312e";
pub const PORTAL: &str = "127.0.0.1:35888";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub network: String,
    pub peers: Vec<String>,
    pub device_name: String,
    pub private_mode: bool,
    pub disable_p2p: bool,
    pub key: Secret,
}
impl Profile {
    pub fn new(s: &Settings, e: &Effective, key: Secret) -> Self {
        Self {
            network: e.network.clone(),
            peers: e.peers.clone(),
            device_name: s.device_name.clone(),
            private_mode: s.private_mode,
            disable_p2p: s.disable_p2p,
            key,
        }
    }
    pub fn render(&self) -> Result<Zeroizing<String>> {
        use crate::config::validate::{label, peers};
        use std::fmt::Write as _;
        if !label(&self.network, 128) || !label(&self.device_name, 64) || !peers(&self.peers) {
            return Err(INVALID);
        }
        let public = public_key(self.key.expose())?;
        let quote = |s: &str| toml::Value::String(s.into()).to_string();
        let capacity = 1024usize.max(512 + self.peers.iter().map(|p| p.len() + 32).sum::<usize>());
        let mut text = Zeroizing::new(String::with_capacity(capacity));
        let _ = write!(
            text,
            "instance_name = \"rela\"\ninstance_id = \"{INSTANCE}\"\nhostname = {}\ndhcp = true\nlisteners = []\n\n[network_identity]\nnetwork_name = {}\n\n[secure_mode]\nenabled = true\nlocal_private_key = \"{}\"\nlocal_public_key = \"{public}\"\n\n[flags]\nprivate_mode = {}\ndisable_p2p = {}\n",
            quote(&self.device_name),
            quote(&self.network),
            self.key.expose(),
            self.private_mode,
            self.disable_p2p
        );
        // Darwin assigns the next available utun device.
        #[cfg(not(target_os = "macos"))]
        text.push_str("dev_name = \"Rela\"\n");
        // Pinning the outbound connection to a physical NIC makes a local peer
        // unreachable on a desktop with an active Ethernet or Wi-Fi interface.
        if self.peers.iter().any(|peer| {
            url::Url::parse(peer).is_ok_and(|url| {
                url.host_str().is_some_and(|host| {
                    host.eq_ignore_ascii_case("localhost")
                        || host
                            .trim_matches(['[', ']'])
                            .parse::<std::net::IpAddr>()
                            .is_ok_and(|ip| ip.is_loopback())
                })
            })
        }) {
            text.push_str("bind_device = false\n");
        }
        for peer in &self.peers {
            let _ = write!(text, "\n[[peer]]\nuri = {}\n", quote(peer));
        }
        Ok(text)
    }
}
pub fn public_key(key: &str) -> Result<String> {
    let data = Zeroizing::new(STANDARD.decode(key).map_err(|_| KEY)?);
    let private = Zeroizing::new(<[u8; 32]>::try_from(data.as_slice()).map_err(|_| KEY)?);
    Ok(STANDARD.encode(x25519(*private, X25519_BASEPOINT_BYTES)))
}
