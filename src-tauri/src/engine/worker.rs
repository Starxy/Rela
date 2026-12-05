use super::{
    ServiceState, activate, assets,
    cli_rpc::{Connection, Stage},
    observe,
    toml_gen::Profile,
};
use crate::{
    protocol::{AppError, KEY, NETWORK_KEY, Result, STORAGE},
    state::{ActiveProfile, Backend, publish},
};
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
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
    quitting: AtomicBool,
}
pub fn launch(app: &AppHandle) {
    let (tx, rx) = mpsc::channel();
    app.manage(Control {
        tx,
        epoch: AtomicU64::new(0),
        quitting: AtomicBool::new(false),
    });
    let handle = app.clone();
    thread::spawn(move || run(handle, rx));
    let _ = submit(app, Action::Focus);
}
pub fn submit(app: &AppHandle, action: Action) -> Result<()> {
    let c = app.state::<Control>();
    if action == Action::Quit {
        if c.quitting.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let state = app.state::<Backend>();
        let mut d = state.lock();
        d.snapshot.connection = Connection {
            stage: Stage::Stopping,
            ..Default::default()
        };
        publish(app, &mut d);
        let id = c.epoch.fetch_add(1, Ordering::SeqCst) + 1;
        if c.tx.send((id, Action::Quit)).is_err() {
            c.quitting.store(false, Ordering::SeqCst);
            return Err(STORAGE);
        }
        return Ok(());
    }
    if c.quitting.load(Ordering::SeqCst) {
        return Ok(());
    }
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
fn update(app: &AppHandle, id: u64, new: Connection, force: bool) {
    let state = app.state::<Backend>();
    let mut d = state.lock();
    if active(app, id) && (force || new != d.snapshot.connection) {
        d.snapshot.connection = new;
        publish(app, &mut d)
    }
}
fn clear_active(state: &Backend) {
    let mut d = state.lock();
    d.active_network = None;
    d.active_profile = None;
    d.snapshot.pending_changes = false;
}
fn run(app: AppHandle, rx: Receiver<(u64, Action)>) {
    let state = app.state::<Backend>();
    let mut since = Instant::now();
    let mut active_peers = Vec::new();
    let mut failed_adopt_rev: Option<u64> = None;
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
        let is_poll = event.is_none();
        let (id, action) = event.unwrap_or_else(|| {
            (
                app.state::<Control>().epoch.load(Ordering::SeqCst),
                Action::Focus,
            )
        });
        if action != Action::Quit && !active(&app, id) {
            continue;
        }
        let p = state.store.platform.as_ref();
        let outcome = (|| -> Result<()> {
            match action {
                Action::Quit | Action::Disconnect | Action::Uninstall => {
                    if action == Action::Quit {
                        let res = super::quit_session(p, || app.exit(0));
                        if res.is_err() {
                            app.state::<Control>()
                                .quitting
                                .store(false, Ordering::SeqCst);
                        }
                        return res;
                    }
                    if action == Action::Uninstall {
                        p.uninstall()?;
                        p.set_autostart(false)?;
                        let _storage = state.storage_lock.lock().unwrap_or_else(|e| e.into_inner());
                        let mut settings = state.lock().snapshot.settings.clone();
                        settings.launch_at_login = false;
                        state.store.write_settings(&settings)?;
                        let mut d = state.lock();
                        d.snapshot.settings.launch_at_login = false;
                        d.active_network = None;
                        d.active_profile = None;
                        d.snapshot.pending_changes = false;
                        publish(&app, &mut d);
                    } else {
                        p.stop_service()?;
                        clear_active(&state);
                    }
                    failed_adopt_rev = None;
                    active_peers.clear();
                    update(&app, id, Connection::default(), false);
                    return Ok(());
                }
                Action::Connect | Action::Auto | Action::Reconnect => {
                    if action == Action::Reconnect {
                        p.stop_service()?;
                        clear_active(&state);
                    }
                    failed_adopt_rev = None;
                    let (settings, effective) = {
                        let d = state.lock();
                        (d.snapshot.settings.clone(), d.snapshot.effective.clone())
                    };
                    let key = state.store.credential()?.ok_or(KEY)?;
                    if key.network_name != effective.network {
                        return Err(NETWORK_KEY);
                    }
                    let profile = Profile::new(&settings, &effective, key.credential_secret);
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
                                false,
                            )
                        },
                        || active(&app, id),
                    )?;
                    if !active(&app, id) {
                        return Ok(());
                    }
                    {
                        let mut d = state.lock();
                        let running = ActiveProfile::from_profile(&profile);
                        d.snapshot.pending_changes =
                            !running.matches(&d.snapshot.settings, &d.snapshot.effective);
                        d.active_network = Some(profile.network);
                        d.active_profile = Some(running);
                    }
                    active_peers = profile.peers;
                    since = Instant::now();
                }
                Action::Focus => {
                    let needs_reload = state
                        .lock()
                        .snapshot
                        .credential_error
                        .as_ref()
                        .is_some_and(|e| e.code == "keyring_unavailable");
                    if needs_reload {
                        let _ = crate::state::reload_credential(&app);
                        if !active(&app, id) {
                            return Ok(());
                        }
                    }
                }
            }
            if !active(&app, id) {
                return Ok(());
            }
            let gateway = state.lock().snapshot.settings.gateway_ip;
            let mut connection = match observe::read(p, gateway) {
                Ok(obs) => obs.connection,
                Err(_)
                    if action == Action::Focus
                        && stage == Stage::Connected
                        && matches!(p.service_state(), Ok(ServiceState::Running)) =>
                {
                    return Ok(());
                }
                Err(err) => return Err(err),
            };
            if stage == Stage::Failed && action == Action::Focus && connection.stage == Stage::Idle
            {
                return Ok(());
            }
            let mut state_mutated = false;
            if connection.stage == Stage::Connected {
                let candidate = {
                    let d = state.lock();
                    let rev = d.snapshot.revision;
                    (d.active_network.is_none() && (!is_poll || failed_adopt_rev != Some(rev)))
                        .then(|| {
                            (
                                rev,
                                d.snapshot.settings.clone(),
                                d.snapshot.effective.clone(),
                            )
                        })
                };
                if let Some((rev, settings, effective)) = candidate {
                    // Adopt a still-running service only if its protected deployment matches.
                    // Locked/unreadable credentials must not tear down an active connection.
                    let adopted = (|| -> Option<(ActiveProfile, Vec<String>)> {
                        let key = state.store.credential().ok()??;
                        if key.network_name != effective.network {
                            return None;
                        }
                        let profile = Profile::new(&settings, &effective, key.credential_secret);
                        let expected =
                            super::Deployment::desired(&profile, p.user_sid().ok()?).ok()?;
                        if p.deployed().ok()? == Some(expected) {
                            let peers = profile.peers.clone();
                            Some((ActiveProfile::from_profile(&profile), peers))
                        } else {
                            None
                        }
                    })();
                    if !active(&app, id) {
                        return Ok(());
                    }
                    let mut d = state.lock();
                    if d.active_network.is_none() {
                        let prev_pending = d.snapshot.pending_changes;
                        if let Some((running, peers)) = adopted {
                            active_peers = peers;
                            d.active_network = Some(running.network.clone());
                            d.snapshot.pending_changes =
                                !running.matches(&d.snapshot.settings, &d.snapshot.effective);
                            d.active_profile = Some(running);
                            failed_adopt_rev = None;
                            state_mutated = true;
                        } else {
                            d.snapshot.pending_changes = true;
                            failed_adopt_rev = Some(rev);
                            if !prev_pending {
                                state_mutated = true;
                            }
                        }
                    }
                }
            } else {
                failed_adopt_rev = None;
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
            update(&app, id, connection, state_mutated);
            Ok(())
        })();
        if let Err(error) = outcome {
            failed_adopt_rev = None;
            update(
                &app,
                id,
                Connection {
                    stage: Stage::Failed,
                    error: Some(error),
                    ..Default::default()
                },
                false,
            )
        }
    }
}
