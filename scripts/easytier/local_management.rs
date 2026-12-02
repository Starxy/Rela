// SPDX-License-Identifier: LGPL-3.0
// Rela's installed root service uses a private Unix socket for EasyTier management.
// Other EasyTier instances, including the isolated test manager, keep upstream TCP.
use super::standalone;
use crate::proto::common::TunnelInfo;
use async_trait::async_trait;
use easytier_core::{
    connectivity::protocol::raw::TunnelDialer,
    rpc::standalone::StandAloneClient,
    socket::SocketListener,
    tunnel::{
        SplitTunnel, Tunnel,
        framed::{FramedReader, FramedWriter},
    },
};
use std::{path::PathBuf, sync::Mutex};
use tokio::net::{UnixListener, UnixStream};
use url::Url;

fn endpoint() -> Url {
    Url::parse("unix://127.0.0.1").unwrap()
}
fn socket_path() -> Option<PathBuf> {
    std::env::var_os("RELA_MANAGEMENT_SOCKET").map(PathBuf::from)
}

struct LocalTunnel(Mutex<Option<UnixStream>>);
impl Tunnel for LocalTunnel {
    fn split(&self) -> SplitTunnel {
        let (rx, tx) = self
            .0
            .lock()
            .unwrap()
            .take()
            .expect("single RPC stream")
            .into_split();
        (
            Box::pin(FramedReader::new(rx, 4096)),
            Box::pin(FramedWriter::new(tx)),
        )
    }
    fn info(&self) -> Option<TunnelInfo> {
        Some(TunnelInfo {
            tunnel_type: "unix".into(),
            local_addr: Some(endpoint().into()),
            remote_addr: Some(endpoint().into()),
            resolved_remote_addr: None,
        })
    }
}
fn tunnel(stream: UnixStream) -> Box<dyn Tunnel> {
    Box::new(LocalTunnel(Mutex::new(Some(stream))))
}

struct Dial(PathBuf);
#[async_trait]
impl TunnelDialer for Dial {
    async fn connect(&self) -> anyhow::Result<Box<dyn Tunnel>> {
        let stream = UnixStream::connect(&self.0).await?;
        anyhow::ensure!(
            stream.peer_cred()?.uid() == 0,
            "unexpected management service owner"
        );
        Ok(tunnel(stream))
    }
    fn remote_url(&self) -> Url {
        endpoint()
    }
}
pub type RuntimeRpcClient = StandAloneClient<Box<dyn TunnelDialer>>;
pub fn runtime_rpc_client(remote: Url) -> RuntimeRpcClient {
    let dialer: Box<dyn TunnelDialer> = match socket_path() {
        Some(path) => Box::new(Dial(path)),
        None => Box::new(standalone::runtime_rpc_dialer(remote)),
    };
    StandAloneClient::new(dialer)
}

#[derive(Debug)]
struct Listen {
    path: PathBuf,
    listener: Option<UnixListener>,
}
#[async_trait]
impl SocketListener for Listen {
    type Accepted = Box<dyn Tunnel>;
    async fn listen(&mut self) -> anyhow::Result<()> {
        self.listener = Some(UnixListener::bind(&self.path)?);
        Ok(())
    }
    async fn accept(&mut self) -> anyhow::Result<Self::Accepted> {
        let listener = self
            .listener
            .as_ref()
            .ok_or_else(|| anyhow::anyhow!("RPC not listening"))?;
        loop {
            let (stream, _) = listener.accept().await?;
            if stream.peer_cred()?.uid() == 0 {
                return Ok(tunnel(stream));
            }
        }
    }
    fn local_url(&self) -> Url {
        endpoint()
    }
}
pub type RuntimeRpcListener = Box<dyn SocketListener<Accepted = Box<dyn Tunnel>>>;
pub fn runtime_rpc_listener(addr: std::net::SocketAddr) -> RuntimeRpcListener {
    match socket_path() {
        Some(path) => Box::new(Listen {
            path,
            listener: None,
        }),
        None => Box::new(standalone::runtime_rpc_listener(addr)),
    }
}
