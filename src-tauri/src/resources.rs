use crate::{
    config::{
        schema::{Kind, Resource},
        validate,
    },
    platform::PlatformOps,
    protocol::{AppError, INVALID, Result},
    state::{Backend, publish},
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    io::ErrorKind,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
use tokio::{net::TcpStream, task::JoinSet, time::timeout};
pub const OFFLINE: AppError = AppError::new("not_connected", "请先连接实验室网络。");
pub fn target(r: &Resource) -> Result<(String, u16)> {
    if !r.validate() {
        return Err(INVALID);
    }
    match r.kind {
        Kind::Ssh => Ok((r.address.clone(), r.port.ok_or(INVALID)?)),
        Kind::Web => {
            let u = validate::web(&r.address).ok_or(INVALID)?;
            Ok((
                u.host_str().ok_or(INVALID)?.trim_matches(['[', ']']).into(),
                r.port
                    .or_else(|| u.port_or_known_default())
                    .ok_or(INVALID)?,
            ))
        }
        Kind::Nas => Ok((
            validate::unc(&r.address).ok_or(INVALID)?.into(),
            r.port.unwrap_or(445),
        )),
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ProbeResult {
    Reachable { elapsed_ms: u64 },
    TimedOut,
    Unreachable,
}

pub(crate) struct ActiveProbe {
    pub abort: tokio::task::AbortHandle,
    pub done: tokio::sync::watch::Receiver<bool>,
}
struct ProbeDone(tokio::sync::watch::Sender<bool>);
impl Drop for ProbeDone {
    fn drop(&mut self) {
        let _ = self.0.send(true);
    }
}

async fn probe_port(resource: &Resource) -> ProbeResult {
    let Ok((host, port)) = target(resource) else {
        return ProbeResult::Unreachable;
    };
    let start = Instant::now();
    match timeout(
        Duration::from_millis(1200),
        TcpStream::connect((host.as_str(), port)),
    )
    .await
    {
        Ok(Ok(_)) => ProbeResult::Reachable {
            elapsed_ms: start.elapsed().as_millis() as u64,
        },
        Err(_) => ProbeResult::TimedOut,
        Ok(Err(e)) if e.kind() == ErrorKind::TimedOut => ProbeResult::TimedOut,
        Ok(Err(_)) => ProbeResult::Unreachable,
    }
}

pub async fn probe(items: Vec<Resource>) -> BTreeMap<String, ProbeResult> {
    let mut jobs = JoinSet::new();
    let mut results = BTreeMap::new();
    let mut iter = items.into_iter();
    loop {
        while jobs.len() < 16 {
            let Some(r) = iter.next() else { break };
            jobs.spawn(async move {
                let result = probe_port(&r).await;
                (r.id, result)
            });
        }
        match jobs.join_next().await {
            Some(Ok((id, result))) => {
                results.insert(id, result);
            }
            Some(Err(_)) => (),
            None => break,
        }
    }
    results
}
pub fn apply_gateway_probe_fallback(
    conn: &mut crate::engine::cli_rpc::Connection,
    items: &[Resource],
    availability: &BTreeMap<String, ProbeResult>,
) {
    if conn.stage != crate::engine::cli_rpc::Stage::Connected || conn.latency_ms.is_some() {
        return;
    }
    let Some(gateway) = conn.target else {
        return;
    };
    let best = items
        .iter()
        .filter(|r| {
            target(r)
                .ok()
                .and_then(|(host, _)| host.parse::<std::net::Ipv4Addr>().ok())
                == Some(gateway)
        })
        .filter_map(|r| match availability.get(&r.id) {
            Some(ProbeResult::Reachable { elapsed_ms }) => Some(*elapsed_ms),
            _ => None,
        })
        .min();
    if let Some(ms) = best {
        conn.latency_ms = Some(ms.min(u32::MAX as u64) as u32);
        conn.gateway_online = Some(true);
    }
}
pub(crate) fn start(
    app: &AppHandle,
    d: &mut crate::state::Data,
) -> tokio::sync::watch::Receiver<bool> {
    let (tx, rx) = tokio::sync::watch::channel(false);
    let epoch = d.probe_epoch;
    let items = d.snapshot.effective.resources.clone();
    let handle = app.clone();
    d.snapshot.probing = true;
    let task = tauri::async_runtime::spawn(async move {
        let _done = ProbeDone(tx);
        let results = probe(items).await;
        let state = handle.state::<Backend>();
        let mut d = state.lock();
        if d.probe_epoch == epoch && d.snapshot.resources_ready {
            d.snapshot.availability = results;
            d.snapshot.probing = false;
            d.probe_task = None;
            publish(&handle, &mut d);
        }
    });
    d.probe_task = Some(ActiveProbe {
        abort: task.inner().abort_handle(),
        done: rx.clone(),
    });
    rx
}
pub async fn refresh(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let mut rx = {
        let mut d = state.lock();
        if !d.snapshot.resources_ready {
            return Err(OFFLINE);
        }
        if let Some(active) = d.probe_task.as_ref() {
            active.done.clone()
        } else {
            let rx = start(app, &mut d);
            publish(app, &mut d);
            rx
        }
    };
    let _ = rx.wait_for(|&done| done).await;
    Ok(())
}
pub fn open(app: &AppHandle, id: &str) -> Result<()> {
    let state = app.state::<Backend>();
    let data = state.lock();
    let connected = data.snapshot.resources_ready;
    let r = data
        .snapshot
        .effective
        .resources
        .iter()
        .find(|r| r.id == id)
        .ok_or(INVALID)?
        .clone();
    drop(data);
    activate(&r, connected, state.store.platform.as_ref())
}

pub fn activate(r: &Resource, connected: bool, platform: &dyn PlatformOps) -> Result<()> {
    if r.kind == Kind::Ssh {
        let (host, port) = target(r)?;
        let mut lines = vec![format!("{} · SSH", r.name)];
        if !r.description.is_empty() {
            lines.push(r.description.clone());
        }
        lines.extend([
            format!("主机：{host}"),
            format!("端口：{port}"),
            format!("将 USERNAME 替换为你在 {} 上的 SSH 用户名。", r.name),
            format!("ssh -p {port} USERNAME@{host}"),
        ]);
        return platform.clipboard_write(&lines.join("\n"));
    }
    if !connected {
        return Err(OFFLINE);
    }
    if r.kind == Kind::Web
        && let Some(port) = r.port
        && let Some(mut url) = validate::web(&r.address)
        && url.set_port(Some(port)).is_ok()
    {
        let mut adjusted = r.clone();
        adjusted.address = url.into();
        return platform.open_resource(&adjusted);
    }
    platform.open_resource(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Clipboard(Mutex<String>);
    impl PlatformOps for Clipboard {
        fn protect(&self, _: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn unprotect(&self, _: &[u8]) -> Result<Vec<u8>> {
            unreachable!()
        }
        fn clipboard_write(&self, text: &str) -> Result<()> {
            *self.0.lock().unwrap() = text.to_owned();
            Ok(())
        }
    }

    #[test]
    fn ssh_activation_copies_the_selected_endpoint_and_account_even_offline() {
        let clipboard = Clipboard::default();
        let mut h800 = Resource {
            id: "h800".into(),
            name: "H800".into(),
            description: "经 Spark 转发。".into(),
            kind: Kind::Ssh,
            address: "192.168.200.10".into(),
            port: Some(42022),
        };
        activate(&h800, false, &clipboard).unwrap();
        assert_eq!(
            *clipboard.0.lock().unwrap(),
            "H800 · SSH\n经 Spark 转发。\n主机：192.168.200.10\n端口：42022\n将 USERNAME 替换为你在 H800 上的 SSH 用户名。\nssh -p 42022 USERNAME@192.168.200.10"
        );
        h800.address = "::1".into();
        h800.port = Some(22);
        activate(&h800, true, &clipboard).unwrap();
        assert!(
            clipboard
                .0
                .lock()
                .unwrap()
                .ends_with("ssh -p 22 USERNAME@::1")
        );
    }
}
