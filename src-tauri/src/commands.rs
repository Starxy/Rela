use crate::{
    config::store::Secret,
    engine::worker::{Action, submit},
    protocol::{INVALID, Result, STORAGE},
    settings::Update,
    state::{Backend, Snapshot},
};
use tauri::{AppHandle, Manager, State};
#[tauri::command]
pub fn connect(app: AppHandle) -> Result<()> {
    submit(&app, Action::Connect)
}
#[tauri::command]
pub fn disconnect(app: AppHandle) -> Result<()> {
    submit(&app, Action::Disconnect)
}
#[tauri::command]
pub fn reconnect(app: AppHandle) -> Result<()> {
    submit(&app, Action::Reconnect)
}
#[tauri::command]
pub fn get_app_snapshot(state: State<'_, Backend>) -> Snapshot {
    state.lock().snapshot.clone()
}
#[tauri::command]
pub fn get_settings(state: State<'_, Backend>) -> Snapshot {
    state.lock().snapshot.clone()
}
#[tauri::command]
pub async fn sync_remote_config(app: AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::state::sync(&app))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub fn complete_onboarding(
    app: AppHandle,
    credential: String,
    device_name: Option<String>,
    network_override: Option<String>,
    peers_override: Option<Vec<String>>,
) -> Result<()> {
    crate::settings::onboarding(
        &app,
        credential,
        device_name,
        network_override,
        peers_override,
    )
}
#[tauri::command]
pub fn save_settings(app: AppHandle, update: Update) -> Result<()> {
    crate::settings::apply(&app, update)
}
#[tauri::command]
pub fn restore_default_peers(app: AppHandle) -> Result<()> {
    crate::settings::restore(&app)
}
#[tauri::command]
pub async fn probe_resources(app: AppHandle) -> Result<()> {
    crate::resources::refresh(&app).await
}
#[tauri::command]
pub async fn open_resource(app: AppHandle, id: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::resources::open(&app, &id))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub fn paste_credential(app: AppHandle) -> Result<String> {
    let input = zeroize::Zeroizing::new(app.state::<Backend>().store.platform.clipboard_read()?);
    Ok(Secret::parse(&input)?.expose().into())
}
#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> Result<()> {
    if text.len() > 32768 {
        return Err(INVALID);
    }
    app.state::<Backend>().store.platform.clipboard_write(&text)
}
#[tauri::command]
pub fn uninstall_service(app: AppHandle) -> Result<()> {
    submit(&app, Action::Uninstall)
}
