use super::{
    assets,
    cli_rpc::{Connector, Node, Route},
    toml_gen::PORTAL,
};
use crate::protocol::{AppError, Result};
use serde::de::DeserializeOwned;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};
use zeroize::Zeroizing;
pub const RPC: AppError = AppError::new("rpc_unavailable", "尚未收到网络引擎的状态。");
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub(crate) struct Readings {
    pub node: Option<Node>,
    pub connectors: Vec<Connector>,
    pub routes: Vec<Route>,
}
pub(crate) fn readings(dir: &Path, socket: Option<&Path>) -> Readings {
    std::thread::scope(|scope| {
        let node = scope.spawn(|| query_engine(dir, PORTAL, "rela", &["node"], socket));
        let connectors = scope.spawn(|| query_engine(dir, PORTAL, "rela", &["connector"], socket));
        let routes = query_engine(dir, PORTAL, "rela", &["route"], socket).unwrap_or_default();
        Readings {
            node: node.join().unwrap().ok(),
            connectors: connectors.join().unwrap().unwrap_or_default(),
            routes,
        }
    })
}
pub fn query_at<T: DeserializeOwned>(
    dir: &Path,
    portal: &str,
    name: &str,
    args: &[&str],
) -> Result<T> {
    query_engine(dir, portal, name, args, None)
}
fn query_engine<T: DeserializeOwned>(
    dir: &Path,
    portal: &str,
    name: &str,
    args: &[&str],
    socket: Option<&Path>,
) -> Result<T> {
    let mut cmd = Command::new(dir.join(assets::CLI));
    if let Some(socket) = socket {
        cmd.env_clear()
            .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
            .env("RELA_MANAGEMENT_SOCKET", socket);
    } else {
        cmd.env_remove("RELA_MANAGEMENT_SOCKET");
    }
    cmd.current_dir(dir)
        .args([
            "--rpc-portal",
            portal,
            "--instance-name",
            name,
            "--output",
            "json",
        ])
        .args(args)
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    cmd.creation_flags(0x08000000);
    tauri::async_runtime::block_on(async {
        let mut child = cmd.spawn().map_err(|_| RPC)?;
        let result = tokio::time::timeout(Duration::from_secs(3), async {
            let mut data = Zeroizing::new(Vec::new());
            let limit = crate::config::schema::MAX_BYTES;
            child
                .stdout
                .take()
                .ok_or(RPC)?
                .take(limit as u64 + 1)
                .read_to_end(&mut data)
                .await
                .map_err(|_| RPC)?;
            if data.len() > limit || !child.wait().await.map_err(|_| RPC)?.success() {
                return Err(RPC);
            }
            serde_json::from_slice(&data).map_err(|_| RPC)
        })
        .await
        .unwrap_or(Err(RPC));
        if result.is_err() {
            let _ = child.kill().await;
        }
        result
    })
}
