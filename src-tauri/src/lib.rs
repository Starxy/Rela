use tauri::Manager;
mod commands;
pub mod config;
pub mod diagnostics;
pub mod engine;
pub mod paths;
pub mod platform;
pub mod protocol;
pub mod resources;
pub mod settings;
pub mod state;
mod tray;
pub mod updater;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if !args.iter().any(|a| a == "--minimized") {
                tray::show(app, None)
            }
        }))
        .setup(|app| {
            engine::assets::set_resources(app.path().resource_dir()?);
            let paths = paths::Paths::current()?;
            let minimized = std::env::args_os().any(|a| a == "--minimized");
            let builder =
                tauri::WebviewWindowBuilder::from_config(app, &app.config().app.windows[0])?
                    .data_directory(paths.webview.clone())
                    .visible(!minimized);
            let backend = state::Backend::load(paths)?;
            let auto = {
                let d = backend.lock();
                d.snapshot.settings.auto_connect && d.snapshot.has_credential
            };
            app.manage(backend);
            builder.build()?;
            tray::install(app.handle())?;
            engine::worker::launch(app.handle());
            if auto {
                let _ = engine::worker::submit(app.handle(), engine::worker::Action::Auto);
            }
            let handle = app.handle().clone();
            let updater = handle.clone();
            std::thread::spawn(move || {
                let _ = updater::check(&updater);
            });
            std::thread::spawn(move || {
                let _ = state::sync(&handle);
            });
            Ok(())
        })
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            tauri::WindowEvent::Resized(_) if window.is_minimized().unwrap_or(false) => {
                let _ = window.hide();
            }
            tauri::WindowEvent::Focused(true) => {
                let app = window.app_handle();
                if app.try_state::<engine::worker::Control>().is_some() {
                    let _ = engine::worker::submit(app, engine::worker::Action::Focus);
                }
            }
            _ => (),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_snapshot,
            commands::reload_credential,
            commands::sync_remote_config,
            commands::connect,
            commands::disconnect,
            commands::reconnect,
            commands::complete_onboarding,
            commands::save_settings,
            commands::restore_default_peers,
            commands::probe_resources,
            commands::open_resource,
            commands::paste_credential,
            commands::copy_text,
            commands::uninstall_service,
            commands::run_diagnostics,
            commands::copy_diagnostics,
            commands::export_diagnostics,
            commands::check_update,
            commands::ignore_update,
            commands::open_release_page
        ])
        .build(tauri::generate_context!())
        .expect("无法启动 Rela")
        .run(|app, event| match event {
            #[cfg(target_os = "macos")]
            tauri::RunEvent::Reopen { .. } => tray::show(app, None),
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } if app.try_state::<engine::worker::Control>().is_some() => {
                api.prevent_exit();
                let _ = engine::worker::submit(app, engine::worker::Action::Quit);
            }
            _ => (),
        });
}
