use super::{
    assets,
    cli_rpc::{Connector, Node, Route},
};
use crate::protocol::{AppError, Result};
use serde::de::DeserializeOwned;
use std::{path::Path, process::Stdio, time::Duration};
use tokio::{io::AsyncReadExt, process::Command};
use zeroize::Zeroizing;
pub const RPC: AppError = AppError::new("rpc_unavailable", "尚未收到网络引擎的状态。");
#[derive(Default, serde::Serialize, serde::Deserialize)]
pub struct Readings {
    pub node: Option<Node>,
    pub connectors: Vec<Connector>,
    pub routes: Vec<Route>,
}
#[derive(Clone, Copy)]
pub(crate) enum Transport<'a> {
    Tcp,
    #[cfg(unix)]
    UnixSocket(&'a Path),
    #[cfg(windows)]
    NamedPipe {
        name: &'a str,
        pid: u32,
    },
}
#[derive(Clone)]
enum OwnedTransport {
    Tcp,
    #[cfg(unix)]
    UnixSocket(std::path::PathBuf),
    #[cfg(windows)]
    NamedPipe {
        name: String,
        pid: u32,
    },
}
impl Transport<'_> {
    fn into_owned(self) -> OwnedTransport {
        match self {
            Self::Tcp => OwnedTransport::Tcp,
            #[cfg(unix)]
            Self::UnixSocket(p) => OwnedTransport::UnixSocket(p.to_path_buf()),
            #[cfg(windows)]
            Self::NamedPipe { name, pid } => OwnedTransport::NamedPipe {
                name: name.to_owned(),
                pid,
            },
        }
    }
}
impl OwnedTransport {
    fn borrowed(&self) -> Transport<'_> {
        match self {
            Self::Tcp => Transport::Tcp,
            #[cfg(unix)]
            Self::UnixSocket(p) => Transport::UnixSocket(p),
            #[cfg(windows)]
            Self::NamedPipe { name, pid } => Transport::NamedPipe { name, pid: *pid },
        }
    }
}
pub(crate) fn readings(dir: &Path, portal: &str, transport: Transport<'_>) -> Readings {
    let dir_node = dir.to_path_buf();
    let dir_conn = dir.to_path_buf();
    let portal_node = portal.to_owned();
    let portal_conn = portal.to_owned();
    let owned = transport.into_owned();
    let transport_conn = owned.clone();
    tauri::async_runtime::block_on(async move {
        let node = tauri::async_runtime::spawn(async move {
            query_engine_async(&dir_node, &portal_node, "rela", &["node"], owned.borrowed()).await
        });
        let connectors = tauri::async_runtime::spawn(async move {
            query_engine_async(
                &dir_conn,
                &portal_conn,
                "rela",
                &["connector"],
                transport_conn.borrowed(),
            )
            .await
        });
        let routes = query_engine_async(dir, portal, "rela", &["route"], transport)
            .await
            .unwrap_or_default();
        Readings {
            node: node.await.ok().and_then(Result::ok),
            connectors: connectors
                .await
                .ok()
                .and_then(Result::ok)
                .unwrap_or_default(),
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
    tauri::async_runtime::block_on(query_engine_async(dir, portal, name, args, Transport::Tcp))
}
#[cfg(windows)]
pub fn query_pipe<T: DeserializeOwned>(
    dir: &Path,
    pipe: &str,
    pid: u32,
    name: &str,
    args: &[&str],
) -> Result<T> {
    tauri::async_runtime::block_on(query_engine_async(
        dir,
        super::toml_gen::PORTAL,
        name,
        args,
        Transport::NamedPipe { name: pipe, pid },
    ))
}
async fn query_engine_async<T: DeserializeOwned>(
    dir: &Path,
    portal: &str,
    name: &str,
    args: &[&str],
    transport: Transport<'_>,
) -> Result<T> {
    let mut cmd = Command::new(dir.join(assets::CLI));
    match transport {
        Transport::Tcp => {
            cmd.env_remove("RELA_MANAGEMENT_SOCKET")
                .env_remove("RELA_MANAGEMENT_PIPE")
                .env_remove("RELA_MANAGEMENT_PID");
        }
        #[cfg(unix)]
        Transport::UnixSocket(socket) => {
            cmd.env_clear()
                .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
                .env("RELA_MANAGEMENT_SOCKET", socket);
        }
        #[cfg(windows)]
        Transport::NamedPipe { name, pid } => {
            cmd.env_clear()
                .env("RELA_MANAGEMENT_PIPE", name)
                .env("RELA_MANAGEMENT_PID", pid.to_string());
            if let Some(root) = std::env::var_os("SystemRoot") {
                cmd.env("SystemRoot", root);
            }
        }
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
}
