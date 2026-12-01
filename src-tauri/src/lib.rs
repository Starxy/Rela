use tauri::Manager;
mod commands;
pub mod config;
pub mod engine;
pub mod paths;
pub mod platform;
pub mod protocol;
pub mod state;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .setup(|app| {
            let paths = paths::Paths::current()?;
            let window_config = &app.config().app.windows[0];
            let builder = tauri::WebviewWindowBuilder::from_config(app, window_config)?
                .data_directory(paths.webview.clone());
            app.manage(state::Backend::load(paths)?);
            engine::worker::launch(app.handle());
            builder.build()?;
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                let _ = state::sync(&handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_snapshot,
            commands::connect,
            commands::disconnect,
            commands::reconnect,
            commands::sync_remote_config
        ])
        .run(tauri::generate_context!())
        .expect("无法启动 Rela");
}
