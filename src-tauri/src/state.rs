use crate::{
    config::{
        Effective, Settings, current_manifest, default_gateway, merge,
        schema::Cache,
        store::{Credential, Store},
        sync::{Http, fetch_manifest},
    },
    engine::cli_rpc::Stage,
    paths::Paths,
    platform::Native,
    protocol::{AppError, Result},
};
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, PartialEq, Eq)]
pub struct ActiveProfile {
    pub network: String,
    pub peers: Vec<String>,
    pub device_name: String,
    pub private_mode: bool,
    pub disable_p2p: bool,
}
impl ActiveProfile {
    pub fn from_profile(p: &crate::engine::toml_gen::Profile) -> Self {
        Self {
            network: p.network.clone(),
            peers: p.peers.clone(),
            device_name: p.device_name.clone(),
            private_mode: p.private_mode,
            disable_p2p: p.disable_p2p,
        }
    }
    pub fn matches(&self, settings: &Settings, effective: &Effective) -> bool {
        self.network == effective.network
            && self.peers == effective.peers
            && self.device_name == settings.device_name
            && self.private_mode == settings.private_mode
            && self.disable_p2p == settings.disable_p2p
    }
}

#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub update: Option<crate::updater::Release>,
    pub resources_ready: bool,
    pub version: &'static str,
    pub engine_version: String,
    pub pending_changes: bool,
    pub availability: std::collections::BTreeMap<String, crate::resources::ProbeResult>,
    pub probing: bool,
    pub connection: crate::engine::cli_rpc::Connection,
    pub revision: u64,
    pub settings: Settings,
    pub effective: Effective,
    pub default_network: String,
    pub default_peers: Vec<String>,
    pub default_gateway: Option<std::net::Ipv4Addr>,
    pub has_credential: bool,
    pub credential_error: Option<AppError>,
    pub synced_at: Option<String>,
    pub manifest_version: u64,
    pub sync_status: String,
    pub syncing: bool,
}
pub struct Data {
    pub release: Option<crate::updater::Release>,
    pub last_report: Option<crate::diagnostics::Report>,
    pub active_network: Option<String>,
    pub active_profile: Option<ActiveProfile>,
    pub deferred_auto_connect: bool,
    pub probe_epoch: u64,
    pub(crate) probe_task: Option<crate::resources::ActiveProbe>,
    probe_key: Option<(
        Option<std::net::Ipv4Addr>,
        Vec<crate::config::schema::Resource>,
    )>,
    pub snapshot: Snapshot,
    pub cache: Option<Cache>,
}
pub struct Backend {
    pub diagnosing: Mutex<()>,
    pub checking: Mutex<()>,
    pub storage_lock: Mutex<()>,
    pub paths: Paths,
    pub store: Store,
    pub data: Mutex<Data>,
    pub syncing: Mutex<()>,
    http: Mutex<Option<Http>>,
}
impl Backend {
    pub fn load(paths: Paths) -> Result<Self> {
        Self::with_platform(paths, Arc::new(Native))
    }
    pub fn with_platform(
        paths: Paths,
        platform: Arc<dyn crate::platform::PlatformOps>,
    ) -> Result<Self> {
        let store = Store {
            directory: paths.config.clone(),
            platform,
        };
        let mut settings = store.settings()?;
        settings.launch_at_login = store
            .platform
            .autostart()
            .unwrap_or(settings.launch_at_login);
        let cache = store.cache();
        let manifest = current_manifest(cache.as_ref());
        let effective = merge(&settings, cache.as_ref());
        let key = store.credential();
        let has_credential = key
            .as_ref()
            .ok()
            .and_then(|k| k.as_ref())
            .is_some_and(|c| c.network_name == effective.network);
        let credential_error = key.err();
        let deferred_auto_connect = settings.auto_connect
            && credential_error
                .as_ref()
                .is_some_and(|e| e.code == "keyring_unavailable");
        let snapshot = Snapshot {
            update: None,
            resources_ready: false,
            version: env!("CARGO_PKG_VERSION"),
            engine_version: crate::engine::assets::LOCK.version.clone(),
            pending_changes: false,
            availability: Default::default(),
            probing: false,
            connection: Default::default(),
            revision: 0,
            settings,
            effective,
            default_network: manifest.network.clone(),
            default_peers: manifest.peer.clone(),
            default_gateway: default_gateway(manifest),
            has_credential,
            credential_error,
            synced_at: cache.as_ref().map(|c| c.synced_at.clone()),
            manifest_version: manifest.version,
            sync_status: "等待同步".into(),
            syncing: false,
        };
        Ok(Self {
            paths,
            store,
            data: Mutex::new(Data {
                release: None,
                last_report: None,
                snapshot,
                cache,
                active_network: None,
                active_profile: None,
                deferred_auto_connect,
                probe_epoch: 0,
                probe_task: None,
                probe_key: None,
            }),
            storage_lock: Mutex::new(()),
            syncing: Mutex::new(()),
            checking: Mutex::new(()),
            diagnosing: Mutex::new(()),
            http: Mutex::new(None),
        })
    }
    pub fn lock(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn http(&self) -> Result<Http> {
        let mut slot = self.http.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(client) = slot.as_ref() {
            return Ok(client.clone());
        }
        let client = Http::new()?;
        *slot = Some(client.clone());
        Ok(client)
    }
    pub(crate) fn load_settings(&self) -> Result<Settings> {
        let mut settings = self.store.settings()?;
        settings.launch_at_login = self
            .store
            .platform
            .autostart()
            .unwrap_or(settings.launch_at_login);
        Ok(settings)
    }
    pub fn reload_credential_state(&self) -> Result<bool> {
        let _storage = self.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
        let key = self.store.credential();
        let outcome = match &key {
            Ok(_) => Ok(()),
            Err(err) => Err(err.clone()),
        };
        let mut d = self.lock();
        let auto = apply_credential(&mut d, key);
        outcome.map(|()| auto)
    }
}

pub(crate) fn apply_loaded(
    data: &mut Data,
    settings: Settings,
    key: Result<Option<Credential>>,
) -> bool {
    let s = &mut data.snapshot;
    let previous_network = s.effective.network.clone();
    let previous_peers = s.effective.peers.clone();
    let previous_settings = s.settings.clone();
    s.settings = settings;
    let manifest = current_manifest(data.cache.as_ref());
    s.effective = merge(&s.settings, data.cache.as_ref());
    s.default_network = manifest.network.clone();
    s.default_peers = manifest.peer.clone();
    s.default_gateway = default_gateway(manifest);
    if let Some(active) = data.active_profile.as_ref() {
        s.pending_changes = !active.matches(&s.settings, &s.effective);
    } else if s.connection.stage == Stage::Connected
        && (previous_network != s.effective.network
            || previous_peers != s.effective.peers
            || previous_settings.device_name != s.settings.device_name
            || previous_settings.private_mode != s.settings.private_mode
            || previous_settings.disable_p2p != s.settings.disable_p2p)
    {
        s.pending_changes = true;
    }
    s.synced_at = data.cache.as_ref().map(|c| c.synced_at.clone());
    s.manifest_version = manifest.version;
    apply_credential(data, key)
}

fn apply_credential(data: &mut Data, key: Result<Option<Credential>>) -> bool {
    let network = data.snapshot.effective.network.clone();
    data.snapshot.has_credential = key
        .as_ref()
        .ok()
        .and_then(|k| k.as_ref())
        .is_some_and(|c| c.network_name == network);
    data.snapshot.credential_error = key.err();
    let auto = data.deferred_auto_connect
        && data.snapshot.has_credential
        && data.snapshot.settings.auto_connect
        && data.snapshot.connection.stage == Stage::Idle;
    if auto || data.snapshot.has_credential || !data.snapshot.settings.auto_connect {
        data.deferred_auto_connect = false;
    }
    auto
}

pub fn publish(app: &AppHandle, data: &mut Data) {
    let stage = data.snapshot.connection.stage;
    let connected = stage == Stage::Connected;
    if matches!(stage, Stage::Idle | Stage::Failed) {
        data.snapshot.pending_changes = false;
        data.active_network = None;
        data.active_profile = None;
    } else if let Some(active) = data.active_profile.as_ref() {
        data.snapshot.pending_changes =
            !active.matches(&data.snapshot.settings, &data.snapshot.effective);
    } else if connected {
        data.snapshot.pending_changes = true;
    }
    data.snapshot.resources_ready =
        connected && data.active_network.as_ref() == Some(&data.snapshot.effective.network);
    let next = data.snapshot.resources_ready.then(|| {
        (
            data.snapshot.connection.virtual_ip,
            data.snapshot.effective.resources.clone(),
        )
    });
    if data.probe_key != next {
        data.probe_key = next;
        data.probe_epoch += 1;
        if let Some(active) = data.probe_task.take() {
            active.abort.abort();
        }
        data.snapshot.availability.clear();
        if data.snapshot.resources_ready && !data.snapshot.effective.resources.is_empty() {
            let _ = crate::resources::start(app, data);
        } else {
            data.snapshot.probing = false;
        }
    }
    if data.snapshot.resources_ready {
        crate::resources::apply_gateway_probe_fallback(
            &mut data.snapshot.connection,
            &data.snapshot.effective.resources,
            &data.snapshot.availability,
        );
    }
    data.snapshot.revision += 1;
    crate::tray::refresh(app, &data.snapshot);
    let _ = app.emit("rela://state-changed", &data.snapshot);
}

pub fn reload_credential(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let _storage = state.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
    let key = state.store.credential();
    let outcome = match &key {
        Ok(_) => Ok(()),
        Err(err) => Err(err.clone()),
    };
    let trigger_auto = {
        let mut d = state.lock();
        let auto = apply_credential(&mut d, key);
        publish(app, &mut d);
        auto
    };
    drop(_storage);
    if trigger_auto {
        let _ = crate::engine::worker::submit(app, crate::engine::worker::Action::Auto);
    }
    outcome
}

pub fn sync(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let (result, trigger_auto, refresh_gateway) = {
        let _guard = state.syncing.lock().unwrap_or_else(|p| p.into_inner());
        let mut outcome = None;
        for attempt in 0..2 {
            let (custom, previous) = {
                let mut d = state.lock();
                d.snapshot.syncing = true;
                d.snapshot.sync_status = "同步中".into();
                publish(app, &mut d);
                (
                    d.snapshot.settings.custom_resources_url.clone(),
                    d.cache.clone(),
                )
            };
            let fetched = state
                .http()
                .and_then(|h| fetch_manifest(&h, custom.as_deref(), previous.as_ref()));
            if attempt == 0 && state.lock().snapshot.settings.custom_resources_url != custom {
                continue;
            }
            let _storage = state.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
            if attempt == 0 && state.lock().snapshot.settings.custom_resources_url != custom {
                drop(_storage);
                continue;
            }
            let saved = fetched.and_then(|cache| {
                state.store.write_cache(&cache)?;
                let settings = state.load_settings()?;
                let key = state.store.credential();
                Ok((cache, settings, key))
            });
            let mut d = state.lock();
            let prev_gateway = d.snapshot.effective.gateway;
            let mut auto = false;
            let result = match saved {
                Ok((cache, settings, key)) => {
                    d.cache = Some(cache);
                    auto = apply_loaded(&mut d, settings, key);
                    Ok(())
                }
                Err(err) => Err(err),
            };
            let gw_changed = d.snapshot.connection.stage == Stage::Connected
                && d.snapshot.effective.gateway != prev_gateway;
            d.snapshot.syncing = false;
            d.snapshot.sync_status = if result.is_ok() {
                "已同步"
            } else if d.cache.is_some() {
                "同步失败，使用缓存清单"
            } else {
                "同步失败，使用内置清单"
            }
            .into();
            publish(app, &mut d);
            outcome = Some((result, auto, gw_changed));
            break;
        }
        outcome.unwrap_or((Err(crate::protocol::SYNC), false, false))
    };
    if trigger_auto {
        let _ = crate::engine::worker::submit(app, crate::engine::worker::Action::Auto);
    } else if refresh_gateway && app.try_state::<crate::engine::worker::Control>().is_some() {
        let _ = crate::engine::worker::submit(app, crate::engine::worker::Action::Focus);
    }
    result
}
