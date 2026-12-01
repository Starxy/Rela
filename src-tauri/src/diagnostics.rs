use crate::{
    engine::{
        ServiceState, assets,
        cli_rpc::Stage,
        observe::{self, Observation},
        reachability,
    },
    protocol::{AppError, Result, STORAGE},
    resources,
    state::Backend,
};
use chrono::Utc;
use serde::Serialize;
use std::{net::Ipv4Addr, path::Path};
use tauri::{AppHandle, Manager};

#[derive(Clone, Serialize)]
pub struct Check {
    pub title: &'static str,
    pub status: &'static str,
    pub detail: String,
}
impl Check {
    fn new(title: &'static str, status: &'static str, detail: impl Into<String>) -> Self {
        Self {
            title,
            status,
            detail: detail.into(),
        }
    }
}
#[derive(Clone, Serialize)]
pub struct Report {
    pub generated_at: String,
    pub version: &'static str,
    pub checks: Vec<Check>,
}
impl Report {
    pub fn summary(&self) -> String {
        let lines = self
            .checks
            .iter()
            .map(|c| format!("{} · {}　{}", c.title, c.status, c.detail))
            .collect::<Vec<_>>();
        format!(
            "Rela {} · {}\n{}",
            self.version,
            self.generated_at,
            lines.join("\n")
        )
    }
}
fn service_check(integrity: bool, o: Option<&Observation>) -> Check {
    let engine = if integrity {
        "三个组件校验通过"
    } else {
        "组件校验失败"
    };
    let service = match o.map(|v| v.service) {
        None => "无法核验同名服务",
        Some(ServiceState::NotInstalled) => "服务尚未安装",
        Some(ServiceState::Stopped) => "服务已停止",
        Some(ServiceState::Starting) => "服务正在启动",
        Some(ServiceState::Stopping) => "服务正在停止",
        Some(ServiceState::Running) => "服务运行中",
    };
    let rpc = match o {
        Some(v) if v.matches => "RPC 实例匹配",
        Some(v) if v.rpc => "RPC 实例不匹配",
        _ => "RPC 未就绪",
    };
    let status = if integrity && o.is_some_and(|v| v.matches) {
        "正常"
    } else if !integrity || o.is_none_or(|v| v.service == ServiceState::Running) {
        "异常"
    } else {
        "未连接"
    };
    Check::new(
        "网络引擎与服务",
        status,
        format!("{engine}，{service}，{rpc}。"),
    )
}
fn adapter_check(own: Option<&Observation>) -> Check {
    let ip = own.and_then(|v| v.ip);
    let tun = own.is_some_and(|v| v.tun);
    Check::new(
        "虚拟网卡与地址",
        if tun { "正常" } else { "未就绪" },
        match ip {
            Some(ip) if tun => format!("Rela 网卡已绑定 {ip}。"),
            Some(ip) => format!("引擎已分配 {ip}，网卡尚未绑定。"),
            None => "尚未获得虚拟 IPv4。".into(),
        },
    )
}
fn connector_check(
    own: Option<&Observation>,
    tcp: Option<bool>,
    error: Option<&AppError>,
) -> Check {
    let count = own.map_or(0, |v| v.connected_peers);
    let detail = if count > 0 {
        format!("{count} 个接入节点已建立连接。")
    } else {
        match tcp {
            Some(false) => "配置的接入节点端口均未响应。",
            Some(true)
                if own.is_some() || error.is_some_and(|e| e.code == "handshake_incomplete") =>
            {
                "节点端口可达，握手尚未完成。请向管理员确认凭据授权。"
            }
            Some(true) => "节点端口可达，等待本机网络引擎建立连接。",
            None if own.is_some() => "尚未完成节点握手。",
            None => "等待本机网络引擎。",
        }
        .into()
    };
    Check::new(
        "节点连接与凭据",
        if count > 0 { "正常" } else { "未连接" },
        detail,
    )
}
fn route_check(own: Option<&Observation>, gateway: Option<Ipv4Addr>) -> Check {
    let c = own.map(|v| &v.connection);
    let route = c.and_then(|v| v.method).map_or("尚无远端路由", |m| {
        if m == "direct" { "直连" } else { "中继" }
    });
    let target = c
        .and_then(|v| v.target)
        .or(gateway)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "未选定".into());
    let latency = c.and_then(|v| v.latency_ms);
    let rtt = latency.map_or_else(|| "暂无实测延迟".into(), |ms| format!("{ms} ms"));
    Check::new(
        "路由与网关",
        if latency.is_some() {
            "正常"
        } else {
            "待检测"
        },
        format!("{route}，探测目标 {target}，{rtt}。"),
    )
}
// Only these typed observations can enter a report. The store, source URLs, resource
// descriptions, CLI output, and original node.config are never serialized.
pub fn report(
    integrity: bool,
    o: Option<&Observation>,
    gateway: Option<Ipv4Addr>,
    tcp: Option<bool>,
    error: Option<&AppError>,
    total: usize,
    reachable: Option<usize>,
) -> Report {
    let own = o.filter(|v| v.matches);
    let (label, detail) = match (total, reachable) {
        (0, _) => ("无资源", "当前网络没有资源条目。".into()),
        (_, None) => ("未检测", format!("共 {total} 项，连接当前网络后检测。")),
        (_, Some(online)) => (
            if online == total {
                "正常"
            } else {
                "部分或全部不可达"
            },
            format!("{online} / {total} 项资源端口可达。"),
        ),
    };
    Report {
        generated_at: Utc::now().to_rfc3339(),
        version: env!("CARGO_PKG_VERSION"),
        checks: vec![
            service_check(integrity, o),
            adapter_check(own),
            connector_check(own, tcp, error),
            route_check(own, gateway),
            Check::new("实验室资源探测", label, detail),
        ],
    }
}
pub fn inspect(app: &AppHandle) -> Report {
    let state = app.state::<Backend>();
    let _guard = state.diagnosing.lock().unwrap_or_else(|e| e.into_inner());
    let (peers, gateway, items, ready, error, epoch) = {
        let d = state.lock();
        let s = &d.snapshot;
        let peers = if s.connection.active_peers.is_empty() {
            &s.effective.peers
        } else {
            &s.connection.active_peers
        };
        (
            peers.clone(),
            s.settings.gateway_ip,
            s.effective.resources.clone(),
            s.resources_ready,
            s.connection.error.clone(),
            d.probe_epoch,
        )
    };
    let integrity = assets::bundle()
        .and_then(|path| assets::verify(&path))
        .is_ok();
    let observation = observe::read(state.store.platform.as_ref(), gateway).ok();
    let own = observation.as_ref().filter(|v| v.matches);
    let tcp = if own.is_none_or(|v| v.connected_peers == 0) {
        tauri::async_runtime::block_on(reachability::tcp(&peers))
    } else {
        None
    };
    let total = items.len();
    let reachable =
        (ready && own.is_some_and(|v| v.connection.stage == Stage::Connected)).then(|| {
            tauri::async_runtime::block_on(resources::probe(items))
                .values()
                .filter(|v| **v)
                .count()
        });
    let mut d = state.lock();
    let result = report(
        integrity,
        observation.as_ref(),
        gateway,
        tcp,
        error.as_ref(),
        total,
        reachable.filter(|_| d.probe_epoch == epoch && d.snapshot.resources_ready),
    );
    d.last_report = Some(result.clone());
    result
}
pub fn export(to: &Path, report: &Report) -> Result<String> {
    let file = to.join(format!("diagnostics-{}.json", uuid::Uuid::new_v4()));
    crate::config::store::atomic(
        &file,
        &serde_json::to_vec_pretty(report).map_err(|_| STORAGE)?,
    )?;
    Ok(file.to_string_lossy().into())
}
