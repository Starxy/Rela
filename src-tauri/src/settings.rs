use crate::{
    config::{Settings, merge, store::Secret},
    engine::cli_rpc::Stage,
    protocol::{AppError, INVALID, Result},
    state::{Backend, Data, publish},
};
use serde::Deserialize;
use tauri::{AppHandle, Manager};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Update {
    pub settings: Settings,
    pub credential: Option<String>,
    #[serde(default)]
    pub clear: bool,
}
pub fn save(state: &Backend, data: &mut Data, mut update: Update) -> Result<()> {
    let old = &data.snapshot.settings;
    update
        .settings
        .ignored_release_version
        .clone_from(&old.ignored_release_version);
    update.settings.validate()?;
    let stage = data.snapshot.connection.stage;
    if (update.clear || update.credential.is_some())
        && (stage != Stage::Idle
            && (stage != Stage::Failed
                || !matches!(
                    state.store.platform.service_state()?,
                    crate::engine::ServiceState::Stopped
                        | crate::engine::ServiceState::NotInstalled
                )))
    {
        return Err(AppError::new(
            "disconnect_first",
            "请先断开连接，再修改凭据。",
        ));
    }
    let credential = update
        .credential
        .as_deref()
        .map(Secret::parse)
        .transpose()?;
    let effective = merge(&update.settings, data.cache.as_ref());
    let changed = old.device_name != update.settings.device_name
        || old.private_mode != update.settings.private_mode
        || old.disable_p2p != update.settings.disable_p2p
        || effective.peers != data.snapshot.effective.peers
        || effective.network != data.snapshot.effective.network;
    let toggle = old.launch_at_login != update.settings.launch_at_login;
    if toggle {
        state
            .store
            .platform
            .set_autostart(update.settings.launch_at_login)?;
    }
    if let Err(e) = state.store.save(
        &update.settings,
        &effective.network,
        credential,
        update.clear,
    ) {
        if toggle {
            state.store.platform.set_autostart(old.launch_at_login)?;
        }
        return Err(e);
    }
    if changed && data.snapshot.connection.stage == Stage::Connected {
        data.snapshot.pending_changes = true
    }
    state.refresh(data)
}
pub fn apply(app: &AppHandle, update: Update) -> Result<()> {
    let state = app.state::<Backend>();
    let mut d = state.lock();
    save(&state, &mut d, update)?;
    publish(app, &mut d);
    Ok(())
}
pub fn restore(app: &AppHandle) -> Result<()> {
    let state = app.state::<Backend>();
    let mut d = state.lock();
    let mut s = d.snapshot.settings.clone();
    s.network_override = None;
    s.peers_override = None;
    save(
        &state,
        &mut d,
        Update {
            settings: s,
            credential: None,
            clear: false,
        },
    )?;
    publish(app, &mut d);
    Ok(())
}
pub fn onboarding(
    app: &AppHandle,
    key: String,
    device: Option<String>,
    network: Option<String>,
    peers: Option<Vec<String>>,
) -> Result<()> {
    let state = app.state::<Backend>();
    let mut d = state.lock();
    if d.snapshot.has_credential {
        return Err(INVALID);
    }
    let mut s = d.snapshot.settings.clone();
    if let Some(device) = device {
        s.device_name = device;
    }
    s.network_override = network;
    s.peers_override = peers;
    save(
        &state,
        &mut d,
        Update {
            settings: s,
            credential: Some(key),
            clear: false,
        },
    )?;
    publish(app, &mut d);
    drop(d);
    crate::engine::worker::submit(app, crate::engine::worker::Action::Connect)
}
