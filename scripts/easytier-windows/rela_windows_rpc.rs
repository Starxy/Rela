// SPDX-License-Identifier: LGPL-3.0
use crate::{
    instance::factory::NativeInstanceManager, proto::rpc::standalone::RuntimeRpcListener,
    rpc_service::ApiRpcServer,
};
use anyhow::Context;
use cidr::IpCidr;
use std::{
    fs::{File, OpenOptions},
    io::{ErrorKind, Write},
    net::{Ipv4Addr, SocketAddrV4},
    os::windows::fs::OpenOptionsExt,
    path::PathBuf,
    sync::Arc,
};

pub(super) async fn serve(
    portal: Option<String>,
    whitelist: Option<Vec<IpCidr>>,
    manager: Arc<NativeInstanceManager>,
    configs: Option<&[PathBuf]>,
) -> anyhow::Result<(ApiRpcServer<RuntimeRpcListener>, Option<File>)> {
    let Some(base) = portal.as_deref().and_then(|s| s.strip_suffix('+')) else {
        let server = ApiRpcServer::new(portal, whitelist, manager)?
            .serve()
            .await?;
        return Ok((server, None));
    };
    let base: SocketAddrV4 = base.parse()?;
    anyhow::ensure!(
        *base.ip() == Ipv4Addr::LOCALHOST && base.port() != 0,
        "expected a loopback RPC address"
    );
    let Some([config]) = configs else {
        anyhow::bail!("automatic RPC requires one config file");
    };
    for port in base.port()..=u16::MAX {
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let server = ApiRpcServer::new(Some(addr.to_string()), whitelist.clone(), manager.clone())?;
        match server.serve().await {
            Ok(server) => {
                // The service owns the config directory. Windows removes the record
                // when this process exits, including after a crash or forced stop.
                const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x04000000;
                let mut record = OpenOptions::new()
                    .write(true)
                    .create(true)
                    .truncate(true)
                    .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
                    .open(config.with_extension("rpc"))
                    .context("could not publish the bound RPC port")?;
                writeln!(record, "{} {port}", std::process::id())?;
                return Ok((server, Some(record)));
            }
            Err(error) => {
                let cause = anyhow::Error::new(error);
                let occupied = cause
                    .chain()
                    .filter_map(|e| e.downcast_ref::<std::io::Error>())
                    .any(|e| {
                        matches!(e.kind(), ErrorKind::AddrInUse | ErrorKind::PermissionDenied)
                    });
                if !occupied {
                    return Err(cause);
                }
            }
        }
    }
    anyhow::bail!("no available loopback RPC port at or above {base}")
}
