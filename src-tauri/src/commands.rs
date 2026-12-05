use crate::{
    config::store::Secret,
    engine::worker::{Action, submit},
    protocol::{INVALID, Result, STORAGE},
    settings::Update,
    state::{Backend, Snapshot},
};
use tauri::{AppHandle, Manager, State};
use zeroize::Zeroizing;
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
pub async fn reload_credential(app: AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::state::reload_credential(&app))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn sync_remote_config(app: AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::state::sync(&app))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn complete_onboarding(
    app: AppHandle,
    credential: String,
    device_name: Option<String>,
    network_override: Option<String>,
    peers_override: Option<Vec<String>>,
) -> Result<()> {
    let credential = Zeroizing::new(credential);
    tauri::async_runtime::spawn_blocking(move || {
        crate::settings::onboarding(
            &app,
            credential,
            device_name,
            network_override,
            peers_override,
        )
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn save_settings(app: AppHandle, update: Update) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::settings::apply(&app, update))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn restore_default_peers(app: AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::settings::restore(&app))
        .await
        .map_err(|_| STORAGE)?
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
pub async fn paste_credential(app: AppHandle) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let input = Zeroizing::new(app.state::<Backend>().store.platform.clipboard_read()?);
        Ok(Secret::parse(&input)?.expose().into())
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn copy_text(app: AppHandle, text: String) -> Result<()> {
    if text.len() > 32768 {
        return Err(INVALID);
    }
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Backend>().store.platform.clipboard_write(&text)
    })
    .await
    .map_err(|_| STORAGE)?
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
pub async fn copy_diagnostics(app: AppHandle, generated_at: Option<String>) -> Result<()> {
    let report = last_report(&app.state::<Backend>(), generated_at.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Backend>()
            .store
            .platform
            .clipboard_write(&report.summary())
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn export_diagnostics(app: AppHandle, generated_at: Option<String>) -> Result<String> {
    let report = last_report(&app.state::<Backend>(), generated_at.as_deref())?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Backend>();
        crate::diagnostics::export(&state.paths.logs, &report)
    })
    .await
    .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn check_update(app: AppHandle) -> Result<Option<crate::updater::Release>> {
    tauri::async_runtime::spawn_blocking(move || crate::updater::check(&app))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn ignore_update(app: AppHandle, version: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::updater::ignore(&app, &version))
        .await
        .map_err(|_| STORAGE)?
}
#[tauri::command]
pub async fn open_release_page(app: AppHandle, version: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::updater::open(&app, &version))
        .await
        .map_err(|_| STORAGE)?
}
