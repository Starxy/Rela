use crate::{
    protocol::{Result, STORAGE},
    state::{Backend, Snapshot},
};
use tauri::{AppHandle, State};
#[tauri::command]
pub fn get_app_snapshot(state: State<'_, Backend>) -> Snapshot {
    state.lock().snapshot.clone()
}
#[tauri::command]
pub async fn sync_remote_config(app: AppHandle) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || crate::state::sync(&app))
        .await
        .map_err(|_| STORAGE)?
}
