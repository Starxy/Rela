use base64::{Engine, engine::general_purpose::STANDARD};
use rela::{
    config::schema::{Kind, Resource},
    engine::{ServiceState, cli_rpc::Stage, quit_session},
    paths::Paths,
    platform::PlatformOps,
    protocol::{Result, STORAGE},
    resources,
    settings::{Update, save},
    state::Backend,
};
use std::{
    net::TcpListener,
    sync::{Arc, Mutex},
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
        port: Some(port),
        description: String::new(),
    };
    let items = vec![
        entry("open", open.local_addr().unwrap().port()),
        entry("closed", closed.local_addr().unwrap().port()),
    ];
    drop(closed);
    let results = tauri::async_runtime::block_on(resources::probe(items));
    assert!(results["open"]);
    assert!(!results["closed"]);
}
