use crate::protocol::AppError;
use std::time::Duration;
use tokio::{net::TcpStream, task::JoinSet, time::timeout};
use url::Url;

/// Only configured stream-based connectors can be independently checked by TCP.
pub async fn tcp(peers: &[String]) -> Option<bool> {
    let mut jobs = JoinSet::new();
    let mut all_stream = true;
    for peer in peers {
        let Ok(u) = Url::parse(peer) else {
            all_stream = false;
            continue;
        };
        if !matches!(u.scheme(), "tcp" | "ws" | "wss") {
            all_stream = false;
            continue;
        }
        let (Some(host), Some(port)) = (u.host_str(), u.port_or_known_default()) else {
            all_stream = false;
            continue;
        };
        let host = host.trim_matches(['[', ']']).to_owned();
        jobs.spawn(async move {
            timeout(
                Duration::from_millis(1200),
                TcpStream::connect((host.as_str(), port)),
            )
            .await
            .is_ok_and(|result| result.is_ok())
        });
    }
    while let Some(result) = jobs.join_next().await {
        if result.is_ok_and(|ok| ok) {
            return Some(true);
        }
    }
    (all_stream && !peers.is_empty()).then_some(false)
}
pub fn handshake_error(peers: &[String]) -> AppError {
    match tauri::async_runtime::block_on(tcp(peers)) {
        Some(true) => AppError::new(
            "handshake_incomplete",
            "节点端口可达，但握手未完成。请向管理员确认凭据授权。",
        ),
        Some(false) => AppError::new(
            "peers_unreachable",
            "无法连通已配置的接入节点，请检查网络或备用线路。",
        ),
        None => AppError::new(
            "connection_timeout",
            "尚未连接接入节点，请检查线路与凭据授权。",
        ),
    }
}
