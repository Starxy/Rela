// SPDX-License-Identifier: LGPL-3.0
use crate::{
    instance::factory::NativeInstanceManager,
    proto::{common::TunnelInfo, rpc::standalone::{self, RuntimeRpcListener}},
    rpc_service::{ApiRpcServer, ReadOnlyApiRpcServer},
};
use anyhow::Context;
use async_trait::async_trait;
use cidr::IpCidr;
use easytier_core::{
    connectivity::protocol::raw::TunnelDialer,
    rpc::standalone::StandAloneClient,
    socket::SocketListener,
    tunnel::{SplitTunnel, Tunnel, framed::{FramedReader, FramedWriter}},
};
use socket2::{Domain, Protocol, Socket, Type};
use std::{
    ffi::{OsStr, c_void},
    fs::{File, OpenOptions},
    io::{ErrorKind, Write},
    mem::size_of,
    net::{Ipv4Addr, SocketAddrV4},
    os::windows::{ffi::OsStrExt, fs::OpenOptionsExt, io::{AsRawSocket, FromRawHandle}},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::net::windows::named_pipe::{NamedPipeClient, NamedPipeServer, ServerOptions};
use url::Url;

const PIPE_PORTAL: &str = "pipe://rela";
const PIPE_PREFIX: &str = r"\\.\pipe\Starxy.Rela.";
const PIPE_CLIENT_ACCESS: u32 = 0x0012_019B;
const INVALID_HANDLE: *mut c_void = -1isize as *mut c_void;

#[repr(C)]
struct SecurityAttributes { length: u32, descriptor: *mut c_void, inherit_handle: i32 }
#[repr(C)]
struct TokenUser { sid: *mut c_void, _attributes: u32 }

#[link(name = "advapi32")]
unsafe extern "system" {
    fn ConvertStringSecurityDescriptorToSecurityDescriptorW(s: *const u16, rev: u32, out: *mut *mut c_void, sz: *mut u32) -> i32;
    fn ConvertSidToStringSidW(sid: *const c_void, out: *mut *mut u16) -> i32;
    fn OpenProcessToken(proc: *mut c_void, access: u32, token: *mut *mut c_void) -> i32;
    fn GetTokenInformation(tok: *mut c_void, cls: u32, info: *mut c_void, len: u32, ret: *mut u32) -> i32;
}
#[link(name = "kernel32")]
unsafe extern "system" {
    fn LocalFree(mem: *mut c_void) -> *mut c_void;
    fn CloseHandle(handle: *mut c_void) -> i32;
    fn GetCurrentProcess() -> *mut c_void;
    fn GetNamedPipeServerProcessId(pipe: *mut c_void, server_pid: *mut u32) -> i32;
    fn CreateFileW(name: *const u16, acc: u32, shr: u32, sa: *const SecurityAttributes, disp: u32, fl: u32, tmpl: *mut c_void) -> *mut c_void;
    fn MoveFileExW(src: *const u16, dst: *const u16, flags: u32) -> i32;
}
#[link(name = "ws2_32")]
unsafe extern "system" {
    fn setsockopt(s: usize, level: i32, optname: i32, optval: *const u8, optlen: i32) -> i32;
}

struct LocalAlloc(*mut c_void);
impl Drop for LocalAlloc {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { LocalFree(self.0); }
        }
    }
}
struct RawHandleGuard(*mut c_void);
impl RawHandleGuard {
    fn into_raw(mut self) -> *mut c_void {
        std::mem::replace(&mut self.0, null_mut())
    }
}
impl Drop for RawHandleGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CloseHandle(self.0); }
        }
    }
}

fn wide(value: impl AsRef<OsStr>) -> Vec<u16> {
    value.as_ref().encode_wide().chain(Some(0)).collect()
}
fn parse_sddl(sddl: &str) -> anyhow::Result<LocalAlloc> {
    let mut raw = null_mut();
    let ok = unsafe { ConvertStringSecurityDescriptorToSecurityDescriptorW(wide(sddl).as_ptr(), 1, &mut raw, null_mut()) };
    anyhow::ensure!(ok != 0 && !raw.is_null(), "failed to parse SDDL");
    Ok(LocalAlloc(raw))
}
fn valid_sid(sid: &str) -> bool {
    sid.starts_with("S-1-")
        && sid.len() <= 192
        && sid.split('-').skip(1).all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}
fn current_user_sid() -> anyhow::Result<String> {
    let mut token = null_mut();
    anyhow::ensure!(unsafe { OpenProcessToken(GetCurrentProcess(), 0x0008, &mut token) } != 0 && !token.is_null(), "OpenProcessToken failed");
    let token = RawHandleGuard(token);
    let mut needed = 0u32;
    unsafe { GetTokenInformation(token.0, 1, null_mut(), 0, &mut needed); }
    anyhow::ensure!(needed > 0 && needed <= 64 * 1024, "invalid token size");
    let mut buf = vec![0usize; (needed as usize).div_ceil(size_of::<usize>())];
    anyhow::ensure!(unsafe { GetTokenInformation(token.0, 1, buf.as_mut_ptr().cast(), needed, &mut needed) } != 0, "GetTokenInformation failed");
    let user = unsafe { &*buf.as_ptr().cast::<TokenUser>() };
    let mut raw_sid = null_mut();
    anyhow::ensure!(unsafe { ConvertSidToStringSidW(user.sid, &mut raw_sid) } != 0 && !raw_sid.is_null(), "ConvertSidToStringSidW failed");
    let _alloc = LocalAlloc(raw_sid.cast());
    let sid = unsafe {
        let mut len = 0;
        while *raw_sid.add(len) != 0 { len += 1; }
        String::from_utf16_lossy(std::slice::from_raw_parts(raw_sid, len))
    };
    anyhow::ensure!(valid_sid(&sid), "invalid current user SID");
    Ok(sid)
}
fn authorized_sid(config: &Path) -> anyhow::Result<String> {
    match std::fs::read(config.with_file_name("deployed.json")) {
        Ok(bytes) => {
            let v: serde_json::Value = serde_json::from_slice(&bytes).context("invalid deployed.json")?;
            let sid = v.get("authorized_user_sid").and_then(|s| s.as_str()).context("missing authorized_user_sid")?;
            anyhow::ensure!(valid_sid(sid), "invalid authorized_user_sid");
            Ok(sid.to_owned())
        }
        Err(err) if err.kind() == ErrorKind::NotFound => current_user_sid(),
        Err(err) => Err(err).context("could not read deployed.json"),
    }
}
fn pipe_endpoint() -> Url {
    Url::parse("pipe://127.0.0.1").unwrap()
}

struct PipeTunnel<T>(Mutex<Option<T>>);
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin + 'static> Tunnel for PipeTunnel<T> {
    fn split(&self) -> SplitTunnel {
        let (rx, tx) = tokio::io::split(self.0.lock().unwrap().take().expect("single RPC stream"));
        (Box::pin(FramedReader::new(rx, 4096)), Box::pin(FramedWriter::new(tx)))
    }
    fn info(&self) -> Option<TunnelInfo> {
        Some(TunnelInfo {
            tunnel_type: "pipe".into(),
            local_addr: Some(pipe_endpoint().into()),
            remote_addr: Some(pipe_endpoint().into()),
            resolved_remote_addr: None,
        })
    }
}

fn create_pipe_instance(name: &str, sddl: &str, first: bool) -> anyhow::Result<NamedPipeServer> {
    let sd = parse_sddl(sddl)?;
    let mut attrs = SecurityAttributes { length: size_of::<SecurityAttributes>() as u32, descriptor: sd.0, inherit_handle: 0 };
    let mut opts = ServerOptions::new();
    opts.first_pipe_instance(first).reject_remote_clients(true);
    unsafe { opts.create_with_security_attributes_raw(name, (&mut attrs as *mut SecurityAttributes).cast()) }
        .context("failed to create Rela management named pipe")
}

#[derive(Debug)]
struct PipeListener { name: String, sddl: String, next: Option<NamedPipeServer> }
#[async_trait]
impl SocketListener for PipeListener {
    type Accepted = Box<dyn Tunnel>;
    async fn listen(&mut self) -> anyhow::Result<()> {
        self.next = Some(create_pipe_instance(&self.name, &self.sddl, true)?);
        Ok(())
    }
    async fn accept(&mut self) -> anyhow::Result<Self::Accepted> {
        let server = match self.next.take() {
            Some(server) => server,
            None => create_pipe_instance(&self.name, &self.sddl, false)?,
        };
        server.connect().await?;
        self.next = create_pipe_instance(&self.name, &self.sddl, false).ok();
        Ok(Box::new(PipeTunnel(Mutex::new(Some(server)))))
    }
    fn local_url(&self) -> Url { pipe_endpoint() }
}

fn write_pipe_record(record_path: &Path, pipe_name: &str, sid: &str, self_hosted: bool) -> anyhow::Result<()> {
    let access = if self_hosted { "FA" } else { "0x120089" };
    let sd = parse_sddl(&format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;{access};;;{sid})"))?;
    let attrs = SecurityAttributes { length: size_of::<SecurityAttributes>() as u32, descriptor: sd.0, inherit_handle: 0 };
    let mut tmp = record_path.as_os_str().to_os_string();
    tmp.push(format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let tmp_path = PathBuf::from(tmp);
    let raw = unsafe { CreateFileW(wide(&tmp_path).as_ptr(), 0x4000_0000, 0, &attrs, 1, 0x80, null_mut()) };
    if raw == INVALID_HANDLE {
        return Err(std::io::Error::last_os_error()).context("failed to create RPC record temp file");
    }
    let write_res = (|| -> std::io::Result<()> {
        let mut file = unsafe { File::from_raw_handle(raw) };
        writeln!(file, "{} {pipe_name}", std::process::id())?;
        file.sync_all()
    })();
    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).context("failed to write RPC record");
    }
    if unsafe { MoveFileExW(wide(&tmp_path).as_ptr(), wide(record_path).as_ptr(), 0x1 | 0x8) } == 0 {
        let err = std::io::Error::last_os_error();
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err).context("failed to publish RPC record");
    }
    Ok(())
}

fn port_available_exclusively(port: u16) -> bool {
    for ip in [Ipv4Addr::UNSPECIFIED, Ipv4Addr::LOCALHOST] {
        let Ok(sock) = Socket::new(Domain::IPV4, Type::STREAM, Some(Protocol::TCP)) else { return false; };
        let enable: i32 = 1;
        let rc = unsafe { setsockopt(sock.as_raw_socket() as usize, 0xFFFF, !0x0004, (&enable as *const i32).cast(), size_of::<i32>() as i32) };
        if rc != 0 || sock.bind(&SocketAddrV4::new(ip, port).into()).is_err() {
            return false;
        }
    }
    true
}

#[allow(dead_code)]
enum ServerKind { Full(ApiRpcServer<RuntimeRpcListener>), ReadOnlyPipe(ReadOnlyApiRpcServer<PipeListener>) }
enum RecordGuard { DeleteOnClose(#[allow(dead_code)] File), RemoveOnDrop(PathBuf) }
impl Drop for RecordGuard {
    fn drop(&mut self) {
        if let Self::RemoveOnDrop(path) = self { let _ = std::fs::remove_file(path); }
    }
}
pub struct RpcHandle { _record: Option<RecordGuard>, _server: ServerKind }

pub async fn serve(
    portal: Option<String>,
    whitelist: Option<Vec<IpCidr>>,
    manager: Arc<NativeInstanceManager>,
    configs: Option<&[PathBuf]>,
) -> anyhow::Result<RpcHandle> {
    if portal.as_deref() == Some(PIPE_PORTAL) {
        let Some([config]) = configs else { anyhow::bail!("pipe RPC requires one config file"); };
        let sid = authorized_sid(config)?;
        let self_hosted = current_user_sid()? == sid;
        let pipe_name = format!("{PIPE_PREFIX}{}.{}", std::process::id(), uuid::Uuid::new_v4().simple());
        let client_access = if self_hosted { "FA" } else { "0x12019B" };
        let pipe_sddl = format!("D:P(A;;FA;;;SY)(A;;FA;;;BA)(A;;{client_access};;;{sid})");
        easytier_core::management::set_redact_node_config(true);
        let listener = PipeListener { name: pipe_name.clone(), sddl: pipe_sddl, next: None };
        let server = ReadOnlyApiRpcServer::from_tunnel(listener, manager).serve().await?;
        let record_path = config.with_extension("rpc");
        write_pipe_record(&record_path, &pipe_name, &sid, self_hosted)?;
        return Ok(RpcHandle { _record: Some(RecordGuard::RemoveOnDrop(record_path)), _server: ServerKind::ReadOnlyPipe(server) });
    }
    let Some(base) = portal.as_deref().and_then(|s| s.strip_suffix('+')) else {
        let server = ApiRpcServer::new(portal, whitelist, manager)?.serve().await?;
        return Ok(RpcHandle { _record: None, _server: ServerKind::Full(server) });
    };
    let base: SocketAddrV4 = base.parse()?;
    anyhow::ensure!(*base.ip() == Ipv4Addr::LOCALHOST && base.port() != 0, "expected a loopback RPC address");
    let Some([config]) = configs else { anyhow::bail!("automatic RPC requires one config file"); };
    for port in base.port()..=u16::MAX {
        if !port_available_exclusively(port) { continue; }
        let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
        let server = ApiRpcServer::new(Some(addr.to_string()), whitelist.clone(), manager.clone())?;
        match server.serve().await {
            Ok(server) => {
                let mut record = OpenOptions::new()
                    .write(true).create(true).truncate(true).custom_flags(0x0400_0000)
                    .open(config.with_extension("rpc"))
                    .context("could not publish the bound RPC port")?;
                writeln!(record, "{} {port}", std::process::id())?;
                return Ok(RpcHandle { _record: Some(RecordGuard::DeleteOnClose(record)), _server: ServerKind::Full(server) });
            }
            Err(error) => {
                let cause = anyhow::Error::new(error);
                if !cause.chain().filter_map(|e| e.downcast_ref::<std::io::Error>())
                    .any(|e| matches!(e.kind(), ErrorKind::AddrInUse | ErrorKind::PermissionDenied))
                {
                    return Err(cause);
                }
            }
        }
    }
    anyhow::bail!("no available loopback RPC port at or above {base}")
}

struct PipeDialer { pipe_name: String, expected_pid: Option<String> }
#[async_trait]
impl TunnelDialer for PipeDialer {
    async fn connect(&self) -> anyhow::Result<Box<dyn Tunnel>> {
        anyhow::ensure!(
            self.pipe_name.strip_prefix(PIPE_PREFIX).is_some_and(|s| !s.is_empty() && !s.contains(['\\', '/', '\0'])),
            "invalid Rela management pipe name"
        );
        let expected_pid = match self.expected_pid.as_deref() {
            Some(raw) => {
                let pid: u32 = raw.parse().context("invalid RELA_MANAGEMENT_PID")?;
                anyhow::ensure!(pid != 0, "invalid RELA_MANAGEMENT_PID");
                Some(pid)
            }
            None => None,
        };
        let wide_name = wide(&self.pipe_name);
        let flags = 0x4000_0000 | 0x0010_0000 | 0x0001_0000; // OVERLAPPED | SQOS_PRESENT | SECURITY_IDENTIFICATION
        let mut last_err = None;
        for attempt in 0..20 {
            let raw = unsafe { CreateFileW(wide_name.as_ptr(), PIPE_CLIENT_ACCESS, 0, null(), 3, flags, null_mut()) };
            if raw != INVALID_HANDLE {
                let guard = RawHandleGuard(raw);
                if let Some(expected) = expected_pid {
                    let mut server_pid = 0u32;
                    anyhow::ensure!(unsafe { GetNamedPipeServerProcessId(guard.0, &mut server_pid) } != 0, "GetNamedPipeServerProcessId failed");
                    anyhow::ensure!(server_pid == expected, "pipe server PID mismatch");
                }
                let client = unsafe { NamedPipeClient::from_raw_handle(guard.into_raw()) }
                    .context("failed to register named pipe handle")?;
                return Ok(Box::new(PipeTunnel(Mutex::new(Some(client)))));
            }
            let err = std::io::Error::last_os_error();
            if err.raw_os_error() == Some(231) && attempt < 19 {
                tokio::time::sleep(Duration::from_millis(25)).await;
                continue;
            }
            last_err = Some(err);
            break;
        }
        Err(last_err.unwrap_or_else(|| std::io::Error::from(ErrorKind::TimedOut)))
            .context("failed to connect to Rela management pipe")
    }
    fn remote_url(&self) -> Url { pipe_endpoint() }
}

pub type RuntimeRpcClient = StandAloneClient<Box<dyn TunnelDialer>>;
pub fn runtime_rpc_client(remote: Url) -> RuntimeRpcClient {
    let dialer: Box<dyn TunnelDialer> = match std::env::var_os("RELA_MANAGEMENT_PIPE") {
        Some(raw) => Box::new(PipeDialer {
            pipe_name: raw.to_string_lossy().into_owned(),
            expected_pid: std::env::var_os("RELA_MANAGEMENT_PID").map(|v| v.to_string_lossy().into_owned()),
        }),
        None => Box::new(standalone::runtime_rpc_dialer(remote)),
    };
    StandAloneClient::new(dialer)
}
