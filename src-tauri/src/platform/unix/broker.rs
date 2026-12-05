use super::{SERVICE, os};
use crate::{
    config::store::atomic,
    engine::{
        Deployment, ServiceState, assets,
        cli_rpc::CONFLICT,
        process::{self, Readings},
        toml_gen::{PORTAL, Profile},
    },
    protocol::{Result, STORAGE},
};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{self, Read, Write},
    net::Shutdown,
    os::unix::{
        fs::PermissionsExt,
        net::{UnixListener, UnixStream},
    },
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

#[derive(Serialize, Deserialize)]
pub(super) enum Request<P> {
    Inspect,
    Observe,
    Configure { profile: P, engine: String },
    Start,
    Stop,
}
#[derive(Serialize, Deserialize)]
pub(super) struct Status {
    pub state: ServiceState,
    pub deployment: Option<Deployment>,
    pub engine: String,
    pub readings: Option<Readings>,
}
type Reply = std::result::Result<Status, ()>;
fn socket() -> PathBuf {
    Path::new(os::ROOT).join("control.sock")
}

fn limit(stream: &UnixStream) -> Result<()> {
    let timeout = Some(Duration::from_secs(10));
    stream
        .set_read_timeout(timeout)
        .and_then(|()| stream.set_write_timeout(timeout))
        .map_err(|_| SERVICE)
}
fn receive(stream: &UnixStream, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
    let mut data = Zeroizing::new(Vec::new());
    stream
        .take(limit as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|_| SERVICE)?;
    if data.len() > limit {
        return Err(SERVICE);
    }
    Ok(data)
}
pub(super) fn request(op: Request<&Profile>) -> Result<Option<Status>> {
    let mut stream = match UnixStream::connect(socket()) {
        Ok(s) => s,
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
            ) =>
        {
            return Ok(None);
        }
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => return Err(CONFLICT),
        Err(_) => return Err(SERVICE),
    };
    if os::peer_uid(&stream)? != 0 {
        return Err(CONFLICT);
    }
    limit(&stream)?;
    serde_json::to_writer(&mut stream, &op).map_err(|_| SERVICE)?;
    stream.shutdown(Shutdown::Write).map_err(|_| SERVICE)?;
    let reply: Reply = serde_json::from_slice(&receive(
        &stream,
        3 * crate::config::schema::MAX_BYTES + 4096,
    )?)
    .map_err(|_| SERVICE)?;
    reply.map(Some).map_err(|_| SERVICE)
}

struct Engine {
    root: PathBuf,
    owner: u32,
    child: Option<Child>,
}
impl Drop for Engine {
    fn drop(&mut self) {
        let _ = self.stop();
    }
}
impl Engine {
    fn metadata(&self) -> Result<Option<Deployment>> {
        match fs::read(self.root.join("deployed.json")) {
            Ok(data) => Ok(serde_json::from_slice(&data).ok()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(STORAGE),
        }
    }
    fn stop(&mut self) -> Result<()> {
        if let Some(child) = &mut self.child {
            if child.try_wait().map_err(|_| SERVICE)?.is_none() {
                // Give EasyTier time to release the tunnel and routes.
                unsafe {
                    libc::kill(child.id() as libc::pid_t, libc::SIGTERM);
                }
                let end = Instant::now() + Duration::from_secs(2);
                while child.try_wait().map_err(|_| SERVICE)?.is_none() {
                    if Instant::now() >= end {
                        child
                            .kill()
                            .and_then(|()| child.wait())
                            .map_err(|_| SERVICE)?;
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(40));
                }
            }
            self.child = None;
        }
        Ok(())
    }
    fn handle(&mut self, op: Request<Profile>) -> Result<Status> {
        if let Some(child) = &mut self.child
            && child.try_wait().map_err(|_| SERVICE)?.is_some()
        {
            self.child = None;
        }
        let socket = self.root.join("engine.sock");
        let mut readings = None;
        match op {
            Request::Inspect => (),
            Request::Observe => {
                if self.child.is_some() {
                    readings = Some(process::readings(
                        Path::new(os::ENGINE_DIR),
                        PORTAL,
                        process::Transport::UnixSocket(&socket),
                    ));
                }
            }
            Request::Stop => self.stop()?,
            Request::Configure { profile, engine } => {
                if engine != assets::hash(env!("RELA_ENGINE_MANIFEST").as_bytes()) {
                    return Err(SERVICE);
                }
                let config = profile.render()?;
                let deployment = Deployment::desired(&profile, self.owner.to_string())?;
                self.stop()?;
                // A failed second rename must make the next connection redeploy.
                super::install::remove_file(&self.root.join("deployed.json"))?;
                atomic(&self.root.join("core.toml"), config.as_bytes())?;
                atomic(
                    &self.root.join("deployed.json"),
                    &serde_json::to_vec(&deployment).map_err(|_| STORAGE)?,
                )?;
            }
            Request::Start if self.child.is_none() => {
                let meta = self.metadata()?.ok_or(SERVICE)?;
                let config = self.root.join("core.toml");
                if meta.authorized_user_sid != self.owner.to_string()
                    || meta.config_sha256
                        != assets::hash(&Zeroizing::new(fs::read(&config).map_err(|_| STORAGE)?))
                    || meta.engine_sha256 != assets::hash(env!("RELA_ENGINE_MANIFEST").as_bytes())
                {
                    return Err(SERVICE);
                }
                assets::verify(Path::new(os::ENGINE_DIR))?;
                super::install::remove_file(&socket)?;
                self.child = Some(
                    Command::new(Path::new(os::ENGINE_DIR).join(assets::CORE))
                        .args(["--disable-env-parsing", "--config-file"])
                        .arg(config)
                        .args([
                            "--rpc-portal",
                            PORTAL,
                            "--rpc-portal-whitelist",
                            "127.0.0.1/32",
                            "--no-listener",
                        ])
                        .current_dir(&self.root)
                        .env_clear()
                        .env("RELA_MANAGEMENT_SOCKET", &socket)
                        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .spawn()
                        .map_err(|_| SERVICE)?,
                );
            }
            Request::Start => (),
        }
        Ok(Status {
            state: if self.child.is_some() {
                ServiceState::Running
            } else {
                ServiceState::Stopped
            },
            deployment: self.metadata()?,
            readings,
            engine: assets::hash(env!("RELA_ENGINE_MANIFEST").as_bytes()),
        })
    }
}

static STOP: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_stop(_: libc::c_int) {
    STOP.store(true, Ordering::SeqCst);
}

fn install_signal_handlers() {
    STOP.store(false, Ordering::SeqCst);
    let mut action: libc::sigaction = unsafe { std::mem::zeroed() };
    action.sa_sigaction = handle_stop as *const () as libc::sighandler_t;
    action.sa_flags = 0;
    unsafe {
        libc::sigemptyset(&mut action.sa_mask);
        libc::sigaction(libc::SIGTERM, &action, std::ptr::null_mut());
        libc::sigaction(libc::SIGINT, &action, std::ptr::null_mut());
    }
}

pub(super) fn serve(owner: u32) -> Result<()> {
    install_signal_handlers();
    let path = socket();
    super::install::remove_file(&path)?;
    // Bind privately, then grant this desktop user access. Check peer credentials on
    // every connection as Unix socket mode enforcement differs between kernels.
    unsafe {
        libc::umask(0o077);
    }
    let listener = UnixListener::bind(&path).map_err(|_| SERVICE)?;
    std::os::unix::fs::chown(&path, Some(owner), None).map_err(|_| SERVICE)?;
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|_| SERVICE)?;
    let mut engine = Engine {
        root: PathBuf::from(os::ROOT),
        owner,
        child: None,
    };
    while !STOP.load(Ordering::SeqCst) {
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Err(SERVICE),
        };
        if !matches!(os::peer_uid(&stream), Ok(id) if id == owner || id == 0)
            || limit(&stream).is_err()
        {
            continue;
        }
        let result = receive(&stream, 65536)
            .and_then(|b| serde_json::from_slice(&b).map_err(|_| SERVICE))
            .and_then(|op| engine.handle(op));
        let _ = serde_json::to_writer(&mut stream, &result.map_err(|_| ()));
        let _ = stream.flush();
    }
    let _ = engine.stop();
    let _ = super::install::remove_file(&path);
    Ok(())
}
