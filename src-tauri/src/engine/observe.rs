use super::{
    ServiceState,
    cli_rpc::{self, Connection, Connector, Node, Route, Stage},
    process::query,
    toml_gen::INSTANCE,
};
use crate::{platform::PlatformOps, protocol::Result};
use std::net::Ipv4Addr;

pub struct Observation {
    pub service: ServiceState,
    pub rpc: bool,
    pub matches: bool,
    pub connected_peers: usize,
    pub ip: Option<Ipv4Addr>,
    pub tun: bool,
    pub connection: Connection,
}
pub fn read(p: &dyn PlatformOps, gateway: Option<Ipv4Addr>) -> Result<Observation> {
    let service = p.service_state()?;
    let mut o = Observation {
        service,
        rpc: false,
        matches: false,
        connected_peers: 0,
        ip: None,
        tun: false,
        connection: Connection::default(),
    };
    if service != ServiceState::Running {
        o.connection.stage = match service {
            ServiceState::Starting => Stage::Starting,
            ServiceState::Stopping => Stage::Stopping,
            _ => Stage::Idle,
        };
        return Ok(o);
    }
    let (node, connectors, routes) = std::thread::scope(|s| {
        let node = s.spawn(|| query::<Node>("node"));
        let peers = s.spawn(|| query::<Vec<Connector>>("connector"));
        let routes = query::<Vec<Route>>("route").unwrap_or_default();
        (
            node.join().unwrap().ok(),
            peers.join().unwrap().unwrap_or_default(),
            routes,
        )
    });
    o.rpc = node.is_some();
    o.matches = node.as_ref().is_some_and(|n| n.inst_id == INSTANCE);
    o.ip = node.as_ref().and_then(|n| cli_rpc::ipv4(&n.ipv4_addr));
    o.tun = o.ip.is_some_and(|ip| p.tun(ip));
    o.connected_peers = connectors.iter().filter(|c| c.connected()).count();
    match cli_rpc::stage(true, node.as_ref(), &connectors, o.tun) {
        Ok(stage) => o.connection.stage = stage,
        Err(e) => {
            o.connection.stage = Stage::Failed;
            o.connection.error = Some(e)
        }
    }
    if o.connection.stage == Stage::Connected {
        o.connection.virtual_ip = o.ip;
        cli_rpc::metrics(&mut o.connection, &routes, gateway, |ip| p.ping(ip));
    }
    Ok(o)
}
