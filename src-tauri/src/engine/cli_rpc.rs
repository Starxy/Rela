use super::toml_gen::INSTANCE;
use crate::protocol::{AppError, Result};
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
#[derive(Deserialize, Serialize, Default)]
pub struct Node {
    pub inst_id: String,
    #[serde(default)]
    pub ipv4_addr: String,
}
// serde discards the private node.config field without allocating or logging it.
#[derive(Deserialize, Serialize)]
pub struct Connector {
    #[serde(default)]
    url: Endpoint,
    #[serde(default = "connected_default")]
    status: serde_json::Value,
}
#[derive(Default, Deserialize, Serialize)]
struct Endpoint {
    #[serde(default)]
    url: String,
}
fn connected_default() -> serde_json::Value {
    0.into()
}
impl Connector {
    pub fn connected(&self) -> bool {
        !self.url.url.trim().is_empty()
            && (self.status.as_i64() == Some(0) || self.status.as_str() == Some("CONNECTED"))
    }
}
#[derive(Deserialize, Serialize)]
pub struct Route {
    #[serde(default)]
    pub ipv4: String,
    #[serde(default)]
    pub proxy_cidrs: String,
    #[serde(default)]
    pub path_len: u32,
    #[serde(default)]
    pub next_hop_lat: f64,
}
impl Route {
    fn sample(&self) -> Option<f64> {
        (self.next_hop_lat.is_finite() && self.next_hop_lat > 0.0).then_some(self.next_hop_lat)
    }
}
pub fn ipv4(s: &str) -> Option<Ipv4Addr> {
    s.split('/').next()?.parse::<Ipv4Addr>().ok().filter(|ip| {
        !ip.is_unspecified() && !ip.is_loopback() && !ip.is_multicast() && !ip.is_broadcast()
    })
}
#[derive(Default, Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    #[default]
    Idle,
    Deploying,
    Starting,
    ConnectingPeer,
    AcquiringIp,
    WaitingTun,
    Connected,
    Stopping,
    Failed,
}
impl Stage {
    pub fn transitioning(self) -> bool {
        matches!(
            self,
            Self::Deploying
                | Self::Starting
                | Self::ConnectingPeer
                | Self::AcquiringIp
                | Self::WaitingTun
        )
    }
}
#[derive(Default, Clone, Serialize, PartialEq)]
pub struct Connection {
    pub stage: Stage,
    pub virtual_ip: Option<Ipv4Addr>,
    pub target: Option<Ipv4Addr>,
    pub latency_ms: Option<u32>,
    pub method: Option<&'static str>,
    pub gateway_online: Option<bool>,
    pub error: Option<AppError>,
    pub active_peers: Vec<String>,
}
pub const CONFLICT: AppError = AppError::new(
    "service_conflict",
    "无法确认本机网络服务或管理接口属于 Rela。",
);
pub fn stage(running: bool, node: Option<&Node>, peers: &[Connector], tun: bool) -> Result<Stage> {
    if !running {
        return Ok(Stage::Idle);
    }
    let Some(node) = node else {
        return Ok(Stage::Starting);
    };
    if node.inst_id != INSTANCE {
        return Err(CONFLICT);
    }
    Ok(if !peers.iter().any(Connector::connected) {
        Stage::ConnectingPeer
    } else if ipv4(&node.ipv4_addr).is_none() {
        Stage::AcquiringIp
    } else if !tun {
        Stage::WaitingTun
    } else {
        Stage::Connected
    })
}
fn cidr_prefix(entry: &str, ip: Ipv4Addr) -> Option<u8> {
    let s = entry.trim();
    if let Ok(net) = s.parse::<ipnet::Ipv4Net>() {
        return net.contains(&ip).then_some(net.prefix_len());
    }
    s.parse::<Ipv4Addr>().ok().filter(|&a| a == ip).map(|_| 32)
}
pub fn gateway_route(routes: &[Route], ip: Ipv4Addr) -> Option<&Route> {
    routes
        .iter()
        .filter(|r| r.path_len > 0)
        .filter_map(|r| {
            let specificity = if ipv4(&r.ipv4) == Some(ip) {
                Some(33u8)
            } else {
                r.proxy_cidrs
                    .split(',')
                    .filter_map(|s| cidr_prefix(s, ip))
                    .max()
            }?;
            Some((specificity, r))
        })
        .min_by(|(sa, a), (sb, b)| {
            sb.cmp(sa)
                .then_with(|| a.path_len.cmp(&b.path_len))
                .then_with(|| {
                    a.sample()
                        .unwrap_or(f64::INFINITY)
                        .total_cmp(&b.sample().unwrap_or(f64::INFINITY))
                })
                .then_with(|| a.ipv4.cmp(&b.ipv4))
        })
        .map(|(_, r)| r)
}
pub fn metrics(
    conn: &mut Connection,
    routes: &[Route],
    gateway: Option<Ipv4Addr>,
    ping: impl Fn(Ipv4Addr) -> Option<u32>,
) {
    let Some(ip) = gateway else {
        conn.method = None;
        conn.target = None;
        conn.latency_ms = None;
        conn.gateway_online = None;
        return;
    };
    let best = gateway_route(routes, ip);
    conn.method = best.map(|r| if r.path_len == 1 { "direct" } else { "relay" });
    conn.target = Some(ip);
    let direct_sample = best
        .filter(|r| r.path_len == 1 && ipv4(&r.ipv4) == Some(ip))
        .and_then(Route::sample)
        .map(|ms| ms.round().max(1.0) as u32);
    conn.latency_ms = ping(ip).or(direct_sample);
    conn.gateway_online = Some(conn.latency_ms.is_some());
}
