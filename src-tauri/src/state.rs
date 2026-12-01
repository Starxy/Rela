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
    pub snapshot: Snapshot,
    pub cache: Option<Cache>,
}
pub struct Backend {
    pub paths: Paths,
    pub store: Store,
    pub data: Mutex<Data>,
    pub syncing: Mutex<()>,
}
impl Backend {
    pub fn load(paths: Paths) -> Result<Self> {
        let store = Store {
            directory: paths.config.clone(),
            platform: Arc::new(Native),
        };
        let settings = store.settings()?;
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
            data: Mutex::new(Data { snapshot, cache }),
            syncing: Mutex::new(()),
        })
    }
    pub fn lock(&self) -> MutexGuard<'_, Data> {
        self.data.lock().unwrap_or_else(|p| p.into_inner())
    }
    pub fn refresh(&self, data: &mut Data) -> Result<()> {
        let s = &mut data.snapshot;
        s.settings = self.store.settings()?;
        s.effective = merge(&s.settings, data.cache.as_ref());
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
    data.snapshot.revision += 1;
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
