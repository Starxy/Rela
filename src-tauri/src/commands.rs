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
#[tauri::command]
pub async fn run_diagnostics(app: AppHandle) -> Result<crate::diagnostics::Report> {
    tauri::async_runtime::spawn_blocking(move || crate::diagnostics::inspect(&app))
        .await
        .map_err(|_| STORAGE)
}
fn last_report(state: &Backend, generated_at: Option<&str>) -> Result<crate::diagnostics::Report> {
    state
        .lock()
        .last_report
        .as_ref()
        .filter(|r| generated_at.is_none_or(|at| r.generated_at == at))
        .cloned()
        .ok_or(crate::protocol::AppError::new(
            "diagnostic_expired",
            "请重新检测以获取最新报告。",
        ))
}
#[tauri::command]
pub fn copy_diagnostics(state: State<'_, Backend>, generated_at: Option<String>) -> Result<()> {
    let report = last_report(&state, generated_at.as_deref())?;
    state.store.platform.clipboard_write(&report.summary())
}
#[tauri::command]
pub fn export_diagnostics(
    state: State<'_, Backend>,
    generated_at: Option<String>,
) -> Result<String> {
    let report = last_report(&state, generated_at.as_deref())?;
    crate::diagnostics::export(&state.paths.logs, &report)
}
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<crate::updater::Release>> {
    tauri::async_runtime::spawn_blocking(move || crate::updater::check(&app))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub fn ignore_update(app: AppHandle, version: String) -> Result<()> {
    crate::updater::ignore(&app, &version)
}
#[tauri::command]
pub fn open_release_page(app: AppHandle, version: String) -> Result<()> {
    crate::updater::open(&app, &version)
}
