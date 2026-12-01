use super::{
    activate, assets,
    cli_rpc::{Connection, Stage},
    observe,
    toml_gen::Profile,
};
use crate::{
    protocol::{AppError, KEY, NETWORK_KEY, Result, STORAGE},
    state::{Backend, publish},
};
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver, RecvTimeoutError, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Connect,
    Auto,
    Disconnect,
    Reconnect,
    Focus,
    Uninstall,
    Quit,
}
pub struct Control {
    tx: Sender<(u64, Action)>,
    epoch: AtomicU64,
}
pub fn launch(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    app.manage(Control {
        tx,
        epoch: AtomicU64::new(0),
    });
    let handle = app.clone();
    thread::spawn(move || run(handle, rx));
    let _ = submit(app, Action::Focus);
}
pub fn submit(app: &AppHandle, action: Action) -> Result<()> {
    let c = app.state::<Control>();
    let state = app.state::<Backend>();
    let mut d = state.lock();
    let id = if action == Action::Focus {
        c.epoch.load(Ordering::SeqCst)
    } else {
        if matches!(action, Action::Auto | Action::Connect | Action::Reconnect)
            && !d.snapshot.has_credential
        {
            return Err(KEY);
        }
        let stage = match action {
            Action::Auto | Action::Connect | Action::Reconnect => Stage::Starting,
            _ => Stage::Stopping,
        };
        d.snapshot.connection = Connection {
            stage,
            ..Default::default()
        };
        publish(app, &mut d);
        c.epoch.fetch_add(1, Ordering::SeqCst) + 1
    };
    c.tx.send((id, action)).map_err(|_| STORAGE)
}
fn active(app: &AppHandle, id: u64) -> bool {
    app.state::<Control>().epoch.load(Ordering::SeqCst) == id
}
fn update(app: &AppHandle, id: u64, new: Connection) {
    let state = app.state::<Backend>();
    let mut d = state.lock();
    if active(app, id) && new != d.snapshot.connection {
        d.snapshot.connection = new;
        publish(app, &mut d)
    }
}
fn run(app: AppHandle, rx: Receiver<(u64, Action)>) {
    let state = app.state::<Backend>();
    let mut since = Instant::now();
    let mut active_peers = Vec::new();
    loop {
        let stage = state.lock().snapshot.connection.stage;
        let wait = if stage.transitioning() || stage == Stage::Stopping {
            Some(800)
        } else if stage == Stage::Connected {
            Some(5000)
        } else {
            None
        };
        let event = match wait {
            Some(ms) => match rx.recv_timeout(Duration::from_millis(ms)) {
                Ok(a) => Some(a),
                Err(RecvTimeoutError::Timeout) => None,
                Err(_) => break,
            },
            None => match rx.recv() {
                Ok(a) => Some(a),
                Err(_) => break,
            },
        };
        let (id, action) = event.unwrap_or_else(|| {
            (
                app.state::<Control>().epoch.load(Ordering::SeqCst),
                Action::Focus,
            )
        });
        if !active(&app, id) {
            continue;
        }
        let p = state.store.platform.as_ref();
        let outcome = (|| -> Result<()> {
            match action {
                Action::Quit | Action::Disconnect | Action::Uninstall => {
                    if action == Action::Quit {
                        return super::quit_session(p, || app.exit(0));
                    }
                    if action == Action::Uninstall {
                        p.uninstall()?;
                        p.set_autostart(false)?;
                        let mut d = state.lock();
                        d.snapshot.settings.launch_at_login = false;
                        state.store.write_settings(&d.snapshot.settings)?;
                        publish(&app, &mut d);
                    } else {
                        p.stop_service()?
                    }
                    active_peers.clear();
                    update(&app, id, Connection::default());
                    return Ok(());
                }
                Action::Connect | Action::Auto | Action::Reconnect => {
                    if action == Action::Reconnect {
                        p.stop_service()?
                    }
                    let profile = {
                        let d = state.lock();
                        let e = &d.snapshot.effective;
                        let key = state.store.credential()?.ok_or(KEY)?;
                        if key.network_name != e.network {
                            return Err(NETWORK_KEY);
                        }
                        Profile::new(&d.snapshot.settings, e, key.credential_secret)
                    };
                    assets::verify(&assets::bundle()?)?;
                    activate(
                        p,
                        &profile,
                        action != Action::Auto,
                        |stage| {
                            update(
                                &app,
                                id,
                                Connection {
                                    stage,
                                    ..Default::default()
                                },
                            )
                        },
                        || active(&app, id),
                    )?;
                    {
                        let mut d = state.lock();
                        d.snapshot.pending_changes = d.snapshot.effective.network
                            != profile.network
                            || d.snapshot.effective.peers != profile.peers
                            || d.snapshot.settings.device_name != profile.device_name
                            || d.snapshot.settings.private_mode != profile.private_mode
                            || d.snapshot.settings.disable_p2p != profile.disable_p2p;
                        d.active_network = Some(profile.network);
                    }
                    active_peers = profile.peers;
                    since = Instant::now();
                }
                Action::Focus => (),
            }
            if !active(&app, id) {
                return Ok(());
            }
            let gateway = state.lock().snapshot.settings.gateway_ip;
            let mut connection = observe::read(p, gateway)?.connection;
            if stage == Stage::Failed && action == Action::Focus && connection.stage == Stage::Idle
            {
                return Ok(());
            }
            if connection.stage == Stage::Connected {
                let mut d = state.lock();
                if d.active_network.is_none() {
                    // Adopt a still-running service only if its protected deployment matches this profile.
                    if let Some(key) = state.store.credential()? {
                        let e = &d.snapshot.effective;
                        let profile = Profile::new(&d.snapshot.settings, e, key.credential_secret);
                        if key.network_name == e.network
                            && p.deployed()?
                                == Some(super::Deployment::desired(&profile, p.user_sid()?)?)
                        {
                            active_peers = profile.peers;
                            d.active_network = Some(profile.network);
                        }
                    }
                    d.snapshot.pending_changes = d.active_network.is_none();
                }
            }
            if connection.stage == Stage::Idle && stage.transitioning() {
                return Err(AppError::new(
                    "service_stopped",
                    "网络服务已停止，请重试或查看诊断。",
                ));
            }
            if connection.stage.transitioning() {
                if !stage.transitioning() {
                    since = Instant::now()
                }
                if since.elapsed() > Duration::from_secs(45) {
                    if active(&app, id) {
                        p.stop_service()?;
                    }
                    if connection.stage == Stage::ConnectingPeer {
                        return Err(super::reachability::handshake_error(&active_peers));
                    }
                    let reason = match connection.stage {
                        Stage::AcquiringIp => "未能分配虚拟 IP，请联系实验室管理员。",
                        Stage::WaitingTun => "虚拟网卡未就绪，请检查本机网络驱动。",
                        _ => "网络引擎未响应，请查看连接诊断。",
                    };
                    return Err(AppError::new("connection_timeout", reason));
                }
            }
            connection.active_peers = active_peers.clone();
            update(&app, id, connection);
            Ok(())
        })();
        if let Err(error) = outcome {
            update(
                &app,
                id,
                Connection {
                    stage: Stage::Failed,
                    error: Some(error),
                    ..Default::default()
                },
            )
        }
    }
}
