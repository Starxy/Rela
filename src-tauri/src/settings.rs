use crate::{
    config::{
        Settings, merge,
        schema::Cache,
        store::{Credential, Secret},
    },
    engine::cli_rpc::{CONFLICT, Stage},
    protocol::{AppError, INVALID, Result},
    state::{Backend, Data, apply_loaded, publish},
};
use serde::Deserialize;
use tauri::{AppHandle, Manager};
use zeroize::{Zeroize, Zeroizing};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    pub settings: Settings,
    pub credential: Option<String>,
    #[serde(default)]
    pub clear: bool,
}
impl Drop for Update {
    fn drop(&mut self) {
        if let Some(secret) = self.credential.as_mut() {
            secret.zeroize();
        }
    }
}

fn commit(
    state: &Backend,
    old: &Settings,
    previous_network: &str,
    stage: Stage,
    cache: Option<&Cache>,
    mut update: Update,
) -> Result<(Settings, Result<Option<Credential>>)> {
    update
        .settings
        .ignored_release_version
        .clone_from(&old.ignored_release_version);
    update.settings.validate()?;
    if (update.clear || update.credential.is_some()) && stage != Stage::Idle {
        let stopped = if stage == Stage::Failed {
            match state.store.platform.service_state() {
                Ok(
                    crate::engine::ServiceState::Stopped
                    | crate::engine::ServiceState::NotInstalled,
                ) => true,
                Err(e) if e == CONFLICT => true,
                Ok(_) => false,
                Err(e) => return Err(e),
            }
        } else {
            false
        };
        if !stopped {
            return Err(AppError::new(
                "disconnect_first",
                "请先断开连接，再修改凭据。",
            ));
        }
    }
    let credential = update
        .credential
        .as_deref()
        .map(Secret::parse)
        .transpose()?;
    let effective = merge(&update.settings, cache);
    let toggle = old.launch_at_login != update.settings.launch_at_login;
    if toggle {
        state
            .store
            .platform
            .set_autostart(update.settings.launch_at_login)?;
    }
    if let Err(e) = state.store.save_with_network_change(
        &update.settings,
        &effective.network,
        effective.network != previous_network,
        credential,
        update.clear,
    ) {
        if toggle {
            let _ = state.store.platform.set_autostart(old.launch_at_login);
        }
        return Err(e);
    }
    Ok((state.load_settings()?, state.store.credential()))
}

pub fn save(state: &Backend, data: &mut Data, update: Update) -> Result<()> {
    let old = data.snapshot.settings.clone();
    let previous_network = data.snapshot.effective.network.clone();
    let stage = data.snapshot.connection.stage;
    let cache = data.cache.clone();
    let (settings, key) = commit(
        state,
        &old,
        &previous_network,
        stage,
        cache.as_ref(),
        update,
    )?;
    apply_loaded(data, settings, key);
    Ok(())
}

pub fn apply(app: &AppHandle, update: Update) -> Result<()> {
    let state = app.state::<Backend>();
    let _storage = state.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
    let (old, previous_network, stage, cache) = {
        let d = state.lock();
        (
            d.snapshot.settings.clone(),
            d.snapshot.effective.network.clone(),
            d.snapshot.connection.stage,
            d.cache.clone(),
        )
    };
    let (settings, key) = commit(
        &state,
        &old,
        &previous_network,
        stage,
        cache.as_ref(),
        update,
    )?;
    let mut d = state.lock();
    let prev_gateway = d.snapshot.effective.gateway;
    apply_loaded(&mut d, settings, key);
    let gw_changed = d.snapshot.connection.stage == Stage::Connected
        && d.snapshot.effective.gateway != prev_gateway;
    publish(app, &mut d);
    drop(d);
    drop(_storage);
    if gw_changed && app.try_state::<crate::engine::worker::Control>().is_some() {
        let _ = crate::engine::worker::submit(app, crate::engine::worker::Action::Focus);
    }
    Ok(())
}

pub fn restore(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let _storage = state.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
    let (old, previous_network, stage, cache) = {
        let d = state.lock();
        (
            d.snapshot.settings.clone(),
            d.snapshot.effective.network.clone(),
            d.snapshot.connection.stage,
            d.cache.clone(),
        )
    };
    let mut s = old.clone();
    s.peers_override = None;
    let (settings, key) = commit(
        &state,
        &old,
        &previous_network,
        stage,
        cache.as_ref(),
        Update {
            settings: s,
            credential: None,
            clear: false,
        },
    )?;
    let mut d = state.lock();
    let prev_gateway = d.snapshot.effective.gateway;
    apply_loaded(&mut d, settings, key);
    let gw_changed = d.snapshot.connection.stage == Stage::Connected
        && d.snapshot.effective.gateway != prev_gateway;
    publish(app, &mut d);
    drop(d);
    drop(_storage);
    if gw_changed && app.try_state::<crate::engine::worker::Control>().is_some() {
        let _ = crate::engine::worker::submit(app, crate::engine::worker::Action::Focus);
    }
    Ok(())
}

pub fn onboarding(
    app: &AppHandle,
    mut key: Zeroizing<String>,
    device: Option<String>,
    network: Option<String>,
    peers: Option<Vec<String>>,
) -> Result<()> {
    let state = app.state::<Backend>();
    {
        let _storage = state.storage_lock.lock().unwrap_or_else(|p| p.into_inner());
        let (old, previous_network, stage, cache) = {
            let d = state.lock();
            if d.snapshot.has_credential {
                return Err(INVALID);
            }
            (
                d.snapshot.settings.clone(),
                d.snapshot.effective.network.clone(),
                d.snapshot.connection.stage,
                d.cache.clone(),
            )
        };
        let mut s = old.clone();
        if let Some(device) = device {
            s.device_name = device;
        }
        s.network_override = network;
        s.peers_override = peers;
        let (settings, cred) = commit(
            &state,
            &old,
            &previous_network,
            stage,
            cache.as_ref(),
            Update {
                settings: s,
                credential: Some(std::mem::take(&mut *key)),
                clear: false,
            },
        )?;
        let mut d = state.lock();
        apply_loaded(&mut d, settings, cred);
        publish(app, &mut d);
    }
    crate::engine::worker::submit(app, crate::engine::worker::Action::Connect)
}
