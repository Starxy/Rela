use crate::{
    config::{
        Effective, Settings, merge,
        schema::Cache,
        store::Store,
        sync::{Http, fetch_manifest},
    },
    paths::Paths,
    platform::Native,
    protocol::{AppError, Result},
};
use serde::Serialize;
use std::sync::{Arc, Mutex, MutexGuard};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub update: Option<crate::updater::Release>,
    pub resources_ready: bool,
    pub version: &'static str,
    pub engine_version: String,
    pub pending_changes: bool,
    pub availability: std::collections::BTreeMap<String, bool>,
    pub probing: bool,
    pub connection: crate::engine::cli_rpc::Connection,
    pub revision: u64,
    pub settings: Settings,
    pub effective: Effective,
    pub default_network: String,
    pub default_peers: Vec<String>,
    pub has_credential: bool,
    pub credential_error: Option<AppError>,
    pub synced_at: Option<String>,
    pub manifest_version: Option<u64>,
    pub sync_status: String,
}
pub struct Data {
    pub release: Option<crate::updater::Release>,
    pub last_report: Option<crate::diagnostics::Report>,
    pub active_network: Option<String>,
    pub probe_epoch: u64,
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
    pub probe_lock: tokio::sync::Mutex<()>,
    pub paths: Paths,
    pub store: Store,
    pub data: Mutex<Data>,
    pub syncing: Mutex<()>,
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
        let effective = merge(&settings, cache.as_ref());
        let defaults = merge(&Settings::default(), cache.as_ref());
        let key = store.credential();
        let has_credential = key
            .as_ref()
            .ok()
            .and_then(|k| k.as_ref())
            .is_some_and(|c| c.network_name == effective.network);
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
            default_network: defaults.network,
            default_peers: defaults.peers,
            has_credential,
            credential_error: key.err(),
            synced_at: cache.as_ref().map(|c| c.synced_at.clone()),
            manifest_version: cache.as_ref().map(|c| c.manifest.version),
            sync_status: "等待同步".into(),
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
                probe_epoch: 0,
                probe_key: None,
            }),
            probe_lock: Default::default(),
            syncing: Mutex::new(()),
            checking: Mutex::new(()),
            diagnosing: Mutex::new(()),
        })
    }
    pub fn lock(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn refresh(&self, data: &mut Data) -> Result<()> {
        let s = &mut data.snapshot;
        s.settings = self.store.settings()?;
        s.settings.launch_at_login = self
            .store
            .platform
            .autostart()
            .unwrap_or(s.settings.launch_at_login);
        let previous_network = s.effective.network.clone();
        let previous_peers = s.effective.peers.clone();
        s.effective = merge(&s.settings, data.cache.as_ref());
        if s.connection.stage == crate::engine::cli_rpc::Stage::Connected
            && (previous_network != s.effective.network || previous_peers != s.effective.peers)
        {
            s.pending_changes = true;
        }
        let defaults = merge(&Settings::default(), data.cache.as_ref());
        s.default_network = defaults.network;
        s.default_peers = defaults.peers;
        let key = self.store.credential();
        s.has_credential = key
            .as_ref()
            .ok()
            .and_then(|k| k.as_ref())
            .is_some_and(|c| c.network_name == s.effective.network);
        s.credential_error = key.err();
        s.synced_at = data.cache.as_ref().map(|c| c.synced_at.clone());
        s.manifest_version = data.cache.as_ref().map(|c| c.manifest.version);
        Ok(())
    }
}
pub fn publish(app: &AppHandle, data: &mut Data) {
    use crate::engine::cli_rpc::Stage;
    let connected = data.snapshot.connection.stage == Stage::Connected;
    if data.snapshot.connection.stage == Stage::Idle {
        data.snapshot.pending_changes = false;
        data.active_network = None;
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
        data.snapshot.availability.clear();
        if data.snapshot.resources_ready && !data.snapshot.effective.resources.is_empty() {
            let handle = app.clone();
            tauri::async_runtime::spawn(async move {
                let _ = crate::resources::refresh(&handle).await;
            });
        }
    }
    data.snapshot.revision += 1;
    crate::tray::refresh(app, &data.snapshot);
    let _ = app.emit("rela://state-changed", &data.snapshot);
}
pub fn sync(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let Ok(_guard) = state.syncing.try_lock() else {
        return Ok(());
    };
    let (custom, previous) = {
        let mut d = state.lock();
        d.snapshot.sync_status = "同步中".into();
        publish(app, &mut d);
        (
            d.snapshot.settings.custom_resources_url.clone(),
            d.cache.clone(),
        )
    };
    let result = Http::new().and_then(|h| fetch_manifest(&h, custom.as_deref(), previous.as_ref()));
    let mut d = state.lock();
    let result = result.and_then(|cache| {
        state.store.write_cache(&cache)?;
        d.cache = Some(cache);
        state.refresh(&mut d)
    });
    d.snapshot.sync_status = if result.is_ok() {
        "已同步"
    } else {
        "同步失败，使用本地配置"
    }
    .into();
    publish(app, &mut d);
    result
}
