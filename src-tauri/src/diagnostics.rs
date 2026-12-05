use crate::{
    engine::{
        ServiceState, assets,
        cli_rpc::Stage,
        observe::{self, Observation},
        reachability,
    },
    protocol::{AppError, Result, STORAGE},
    resources::{self, ProbeResult},
    state::{Backend, publish},
};
use chrono::Utc;
use serde::Serialize;
use std::{collections::BTreeMap, net::Ipv4Addr, path::Path};
use tauri::{AppHandle, Manager};

#[derive(Clone, Serialize)]
pub struct Check {
    pub title: &'static str,
    pub status: &'static str,
    pub detail: String,
    pub level: &'static str,
}
impl Check {
    fn new(
        title: &'static str,
        status: &'static str,
        level: &'static str,
        detail: impl Into<String>,
    ) -> Self {
        Self {
            title,
            status,
            detail: detail.into(),
            level,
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
#[derive(Clone, Copy)]
pub struct ProbeSummary {
    pub reachable: usize,
    pub timed_out: usize,
    pub unreachable: usize,
}
impl ProbeSummary {
    fn from_results(results: &BTreeMap<String, ProbeResult>) -> Self {
        let mut summary = Self {
            reachable: 0,
            timed_out: 0,
            unreachable: 0,
        };
        for result in results.values() {
            match result {
                ProbeResult::Reachable { .. } => summary.reachable += 1,
                ProbeResult::TimedOut => summary.timed_out += 1,
                ProbeResult::Unreachable => summary.unreachable += 1,
            }
        }
        summary
    }
}
fn service_check(integrity: bool, o: Option<&Observation>) -> Check {
    let engine = if integrity {
        "网络引擎组件校验通过"
    } else {
        "组件校验失败"
    };
    let service = match o.map(|v| v.service) {
        None if !integrity => "已跳过服务与接口查询",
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
    let (status, level) = if integrity && o.is_some_and(|v| v.matches) {
        ("正常", "ok")
    } else if !integrity || o.is_none_or(|v| v.service == ServiceState::Running) {
        ("异常", "attention")
    } else {
        ("未连接", "muted")
    };
    Check::new(
        "网络引擎与服务",
        status,
        level,
        format!("{engine}，{service}，{rpc}。"),
    )
}
fn adapter_check(own: Option<&Observation>) -> Check {
    let ip = own.and_then(|v| v.ip);
    let tun = own.is_some_and(|v| v.tun);
    Check::new(
        "虚拟网卡与地址",
        if tun { "正常" } else { "未就绪" },
        if tun { "ok" } else { "muted" },
        match ip {
            Some(ip) if tun => format!("虚拟网卡已绑定 {ip}。"),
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
        if count > 0 { "ok" } else { "muted" },
        detail,
    )
}
fn route_check(own: Option<&Observation>, gateway: Option<Ipv4Addr>) -> Check {
    let c = own.map(|v| &v.connection);
    let route = c.and_then(|v| v.method).map_or("尚无跳板路由", |m| {
        if m == "direct" { "直连" } else { "中继" }
    });
    let target = c
        .and_then(|v| v.target)
        .or(gateway)
        .map(|ip| ip.to_string())
        .unwrap_or_else(|| "未配置".into());
    let latency = c.and_then(|v| v.latency_ms);
    let rtt = latency.map_or_else(
        || "暂无实测延迟".into(),
        |ms| {
            if ms == 0 {
                "<1 ms".into()
            } else {
                format!("{ms} ms")
            }
        },
    );
    let connected = own.is_some_and(|v| v.connection.stage == Stage::Connected);
    let (status, level) = if latency.is_some() {
        ("正常", "ok")
    } else if connected && gateway.is_some() {
        ("不可达", "attention")
    } else {
        ("待检测", "muted")
    };
    Check::new(
        "路由与实验室跳板",
        status,
        level,
        format!("{route}，实验室跳板 {target}，{rtt}。"),
    )
}
fn resource_check(total: usize, probes: Option<ProbeSummary>) -> Check {
    let (status, level, detail) = match (total, probes) {
        (0, _) => ("无资源", "muted", "当前网络没有资源条目。".into()),
        (_, None) => (
            "未检测",
            "muted",
            format!("共 {total} 项，连接当前网络后检测。"),
        ),
        (_, Some(p)) if p.reachable == total => (
            "正常",
            "ok",
            format!("{} / {total} 项资源端口可达。", p.reachable),
        ),
        (_, Some(p)) => {
            let suffix = match (p.timed_out, p.unreachable) {
                (0, 0) => String::new(),
                (t, 0) => format!("（{t} 项超时）"),
                (0, u) => format!("（{u} 项不可达）"),
                (t, u) => format!("（{t} 项超时，{u} 项不可达）"),
            };
            (
                "部分或全部不可达",
                "attention",
                format!("{} / {total} 项资源端口可达{suffix}。", p.reachable),
            )
        }
    };
    Check::new("实验室资源探测", status, level, detail)
}
// Only these typed observations can enter a report. The store, source URLs, resource
// descriptions, CLI output, and original node.config are never serialized.
pub fn report_with_probes(
    integrity: bool,
    o: Option<&Observation>,
    gateway: Option<Ipv4Addr>,
    tcp: Option<bool>,
    error: Option<&AppError>,
    total: usize,
    probes: Option<ProbeSummary>,
) -> Report {
    let own = o.filter(|v| v.matches);
    Report {
        generated_at: Utc::now().to_rfc3339(),
        version: env!("CARGO_PKG_VERSION"),
        checks: vec![
            service_check(integrity, o),
            adapter_check(own),
            connector_check(own, tcp, error),
            route_check(own, gateway),
            resource_check(total, probes),
        ],
    }
}
pub fn report(
    integrity: bool,
    o: Option<&Observation>,
    gateway: Option<Ipv4Addr>,
    tcp: Option<bool>,
    error: Option<&AppError>,
    total: usize,
    reachable: Option<usize>,
) -> Report {
    let probes = reachable.map(|online| ProbeSummary {
        reachable: online,
        timed_out: 0,
        unreachable: 0,
    });
    report_with_probes(integrity, o, gateway, tcp, error, total, probes)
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
            s.effective.gateway,
            s.effective.resources.clone(),
            s.resources_ready,
            s.connection.error.clone(),
            d.probe_epoch,
        )
    };
    let integrity = assets::bundle()
        .and_then(|path| assets::verify(&path))
        .is_ok();
    let mut observation = if integrity {
        observe::read(state.store.platform.as_ref(), gateway).ok()
    } else {
        None
    };
    let own = observation.as_ref().filter(|v| v.matches);
    let tcp = if own.is_none_or(|v| v.connected_peers == 0) {
        tauri::async_runtime::block_on(reachability::tcp(&peers))
    } else {
        None
    };
    let total = items.len();
    let probes = (ready && own.is_some_and(|v| v.connection.stage == Stage::Connected))
        .then(|| tauri::async_runtime::block_on(resources::probe(items.clone())));
    if let (Some(obs), Some(results)) = (observation.as_mut(), probes.as_ref()) {
        resources::apply_gateway_probe_fallback(&mut obs.connection, &items, results);
    }
    let mut d = state.lock();
    let matched = d.probe_epoch == epoch && d.snapshot.resources_ready;
    let summary = if matched && let Some(results) = probes {
        let summary = ProbeSummary::from_results(&results);
        d.snapshot.availability = results;
        if let Some(active) = d.probe_task.take() {
            active.abort.abort();
        }
        d.snapshot.probing = false;
        publish(app, &mut d);
        Some(summary)
    } else {
        None
    };
    let total_now = if matched {
        total
    } else {
        d.snapshot.effective.resources.len()
    };
    let result = report_with_probes(
        integrity,
        observation.as_ref(),
        gateway,
        tcp,
        error.as_ref(),
        total_now,
        summary,
    );
    d.last_report = Some(result.clone());
    result
}
pub fn export(to: &Path, report: &Report) -> Result<String> {
    let stamp = Utc::now().format("%Y%m%d-%H%M%S");
    let suffix = &uuid::Uuid::new_v4().simple().to_string()[..8];
    let file = to.join(format!("diagnostics-{stamp}-{suffix}.json"));
    crate::config::store::atomic(
        &file,
        &serde_json::to_vec_pretty(report).map_err(|_| STORAGE)?,
    )?;
    Ok(file.to_string_lossy().into())
}
