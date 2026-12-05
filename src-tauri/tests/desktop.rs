use base64::{Engine, engine::general_purpose::STANDARD};
use rela::{
    config::{
        Settings,
        schema::{Kind, Resource},
        store::Secret,
    },
    engine::{ServiceState, cli_rpc::Stage, quit_session},
    paths::Paths,
    platform::PlatformOps,
    protocol::{AppError, Result, STORAGE},
    resources::{self, OFFLINE, ProbeResult, activate, target},
    settings::{Update, save},
    state::Backend,
};
use std::{
    net::TcpListener,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
};
#[derive(Default)]
struct Desktop {
    login: Mutex<bool>,
    running: Mutex<bool>,
    stop_error: Option<rela::protocol::AppError>,
}
impl PlatformOps for Desktop {
    fn protect(&self, _: &[u8]) -> Result<Vec<u8>> {
        Err(STORAGE)
    }
    fn unprotect(&self, _: &[u8]) -> Result<Vec<u8>> {
        Err(STORAGE)
    }
    fn autostart(&self) -> Result<bool> {
        Ok(*self.login.lock().unwrap())
    }
    fn set_autostart(&self, on: bool) -> Result<()> {
        *self.login.lock().unwrap() = on;
        Ok(())
    }
    fn service_state(&self) -> Result<ServiceState> {
        Ok(if *self.running.lock().unwrap() {
            ServiceState::Running
        } else {
            ServiceState::Stopped
        })
    }
    fn stop_service(&self) -> Result<()> {
        if let Some(error) = &self.stop_error {
            return Err(error.clone());
        }
        *self.running.lock().unwrap() = false;
        Ok(())
    }
}
#[test]
fn quit_leaves_a_foreign_service_alone_and_keeps_the_gui_on_real_stop_failure() {
    use std::cell::Cell;
    let exited = Cell::new(false);
    let foreign = Desktop {
        running: Mutex::new(true),
        stop_error: Some(rela::engine::cli_rpc::CONFLICT),
        ..Default::default()
    };
    quit_session(&foreign, || exited.set(true)).unwrap();
    assert!(exited.get() && *foreign.running.lock().unwrap());
    let failed = Desktop {
        stop_error: Some(STORAGE),
        ..Default::default()
    };
    assert!(quit_session(&failed, || panic!("must wait for service shutdown")).is_err());
}
#[test]
fn desktop_updates_are_persisted_and_failed_credential_write_rolls_back_login() {
    let dir = tempfile::tempdir().unwrap();
    let platform = Arc::new(Desktop::default());
    let state = Backend::with_platform(
        Paths::resolve(dir.path(), dir.path(), dir.path()),
        platform.clone(),
    )
    .unwrap();
    let mut data = state.lock();
    let mut s = data.snapshot.settings.clone();
    s.launch_at_login = true;
    s.auto_connect = true;
    save(
        &state,
        &mut data,
        Update {
            settings: s.clone(),
            credential: None,
            clear: false,
        },
    )
    .unwrap();
    assert!(platform.autostart().unwrap() && state.store.settings().unwrap().auto_connect);
    s.launch_at_login = false;
    assert!(
        save(
            &state,
            &mut data,
            Update {
                settings: s,
                credential: Some(STANDARD.encode([8; 32])),
                clear: false
            }
        )
        .is_err()
    );
    assert!(platform.autostart().unwrap() && state.store.settings().unwrap().launch_at_login);
    *platform.running.lock().unwrap() = true;
    data.snapshot.connection.stage = Stage::Failed;
    let settings = data.snapshot.settings.clone();
    assert_eq!(
        save(
            &state,
            &mut data,
            Update {
                settings,
                credential: None,
                clear: true
            }
        )
        .unwrap_err()
        .code,
        "disconnect_first"
    );
    quit_session(platform.as_ref(), || {
        assert_eq!(platform.service_state().unwrap(), ServiceState::Stopped)
    })
    .unwrap();
}
#[test]
fn resource_probes_report_real_open_and_closed_loopback_ports() {
    let open = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let closed = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let entry = |name: &str, port| Resource {
        id: name.into(),
        name: name.into(),
        kind: Kind::Ssh,
        address: "127.0.0.1".into(),
        port,
        description: String::new(),
    };
    let items = vec![
        entry("open", Some(open.local_addr().unwrap().port())),
        entry("closed", Some(closed.local_addr().unwrap().port())),
        entry("invalid", None),
    ];
    drop(closed);
    let results = tauri::async_runtime::block_on(resources::probe(items));
    assert!(matches!(results["open"], ProbeResult::Reachable { .. }));
    assert!(!matches!(results["closed"], ProbeResult::Reachable { .. }));
    assert_eq!(results["invalid"], ProbeResult::Unreachable);
    // Verify JSON wire format matches frontend ProbeResult union for all 3 variants.
    assert_eq!(
        serde_json::to_value(ProbeResult::Reachable { elapsed_ms: 7 }).unwrap(),
        serde_json::json!({"status": "reachable", "elapsed_ms": 7})
    );
    assert_eq!(
        serde_json::to_value(ProbeResult::TimedOut).unwrap(),
        serde_json::json!({"status": "timed_out"})
    );
    assert_eq!(
        serde_json::to_value(ProbeResult::Unreachable).unwrap(),
        serde_json::json!({"status": "unreachable"})
    );
}

#[test]
fn resource_activation_and_web_port_override_enforce_connection_rules() {
    #[derive(Default)]
    struct Recorder {
        clipboard: Mutex<String>,
        opened: Mutex<Vec<String>>,
    }
    impl PlatformOps for Recorder {
        fn protect(&self, _: &[u8]) -> Result<Vec<u8>> {
            Err(STORAGE)
        }
        fn unprotect(&self, _: &[u8]) -> Result<Vec<u8>> {
            Err(STORAGE)
        }
        fn clipboard_write(&self, text: &str) -> Result<()> {
            *self.clipboard.lock().unwrap() = text.to_owned();
            Ok(())
        }
        fn open_resource(&self, r: &Resource) -> Result<()> {
            self.opened.lock().unwrap().push(r.address.clone());
            Ok(())
        }
    }
    let rec = Recorder::default();
    let ssh = Resource {
        id: "ssh".into(),
        name: "Spark".into(),
        kind: Kind::Ssh,
        address: "192.168.200.10".into(),
        port: Some(22),
        description: String::new(),
    };
    activate(&ssh, false, &rec).unwrap();
    assert!(!rec.clipboard.lock().unwrap().contains("\n\n"));

    let web = Resource {
        id: "web".into(),
        name: "Portal".into(),
        kind: Kind::Web,
        address: "https://lab.example/app".into(),
        port: Some(8443),
        description: String::new(),
    };
    assert_eq!(target(&web).unwrap(), ("lab.example".into(), 8443));
    assert_eq!(activate(&web, false, &rec).unwrap_err(), OFFLINE);
    activate(&web, true, &rec).unwrap();
    assert_eq!(
        *rec.opened.lock().unwrap(),
        ["https://lab.example:8443/app"]
    );

    let nas = Resource {
        id: "nas".into(),
        name: "NAS".into(),
        kind: Kind::Nas,
        address: r"\\192.168.200.20\share".into(),
        port: None,
        description: String::new(),
    };
    assert_eq!(target(&nas).unwrap(), ("192.168.200.20".into(), 445));
    assert_eq!(activate(&nas, false, &rec).unwrap_err(), OFFLINE);
    activate(&nas, true, &rec).unwrap();
    assert_eq!(rec.opened.lock().unwrap().len(), 2);
}

#[test]
fn locked_keyring_recovers_with_deferred_auto_connect_and_conflict_allows_clear() {
    const LOCKED: AppError = AppError::new("keyring_unavailable", "locked");
    struct Keyring {
        locked: AtomicBool,
        conflict: AtomicBool,
    }
    impl PlatformOps for Keyring {
        fn protect(&self, bytes: &[u8]) -> Result<Vec<u8>> {
            if self.locked.load(Ordering::SeqCst) {
                return Err(LOCKED);
            }
            Ok(bytes.to_vec())
        }
        fn unprotect(&self, bytes: &[u8]) -> Result<Vec<u8>> {
            if self.locked.load(Ordering::SeqCst) {
                return Err(LOCKED);
            }
            Ok(bytes.to_vec())
        }
        fn autostart(&self) -> Result<bool> {
            Ok(false)
        }
        fn set_autostart(&self, _: bool) -> Result<()> {
            Ok(())
        }
        fn service_state(&self) -> Result<ServiceState> {
            if self.conflict.load(Ordering::SeqCst) {
                return Err(rela::engine::cli_rpc::CONFLICT);
            }
            Ok(ServiceState::Stopped)
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths::resolve(dir.path(), dir.path(), dir.path());
    let platform = Arc::new(Keyring {
        locked: AtomicBool::new(false),
        conflict: AtomicBool::new(false),
    });
    let initial = Backend::with_platform(paths.clone(), platform.clone()).unwrap();
    let key = STANDARD.encode([9u8; 32]);
    let settings = Settings {
        auto_connect: true,
        ..Default::default()
    };
    initial
        .store
        .save(
            &settings,
            "lab201",
            Some(Secret::parse(&key).unwrap()),
            false,
        )
        .unwrap();

    // Relaunch with keyring locked: auto_connect is deferred and credential_error is set.
    platform.locked.store(true, Ordering::SeqCst);
    let backend = Backend::with_platform(paths, platform.clone()).unwrap();
    {
        let d = backend.lock();
        assert!(!d.snapshot.has_credential);
        assert_eq!(
            d.snapshot.credential_error.as_ref().map(|e| e.code),
            Some("keyring_unavailable")
        );
        assert!(d.deferred_auto_connect);
    }
    // Reload while still locked keeps deferred_auto_connect armed.
    assert_eq!(
        backend.reload_credential_state().unwrap_err().code,
        "keyring_unavailable"
    );
    assert!(backend.lock().deferred_auto_connect);

    // Unlock keyring and reload: recovers credential and requests deferred auto-connect.
    platform.locked.store(false, Ordering::SeqCst);
    assert!(backend.reload_credential_state().unwrap());
    {
        let d = backend.lock();
        assert!(d.snapshot.has_credential);
        assert!(d.snapshot.credential_error.is_none());
        assert!(!d.deferred_auto_connect);
    }

    // Foreign service CONFLICT in Stage::Failed must not block clearing local credential.
    platform.conflict.store(true, Ordering::SeqCst);
    let mut data = backend.lock();
    data.snapshot.connection.stage = Stage::Failed;
    let current = data.snapshot.settings.clone();
    save(
        &backend,
        &mut data,
        Update {
            settings: current,
            credential: None,
            clear: true,
        },
    )
    .unwrap();
    assert!(!data.snapshot.has_credential);
}
