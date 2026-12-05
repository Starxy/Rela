use crate::{
    engine::{
        cli_rpc::Stage,
        worker::{self, Action},
    },
    state::{Backend, Snapshot},
};
use tauri::{
    AppHandle, Emitter, Manager,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};
pub struct Items {
    toggle: MenuItem<tauri::Wry>,
}
pub fn show(app: &AppHandle, page: Option<&str>) {
    if let Some(win) = app.get_webview_window("main") {
        let _ = win.unminimize();
        let _ = win.show();
        let _ = win.set_focus();
    }
    if let Some(page) = page {
        let _ = app.emit("rela://navigate", page);
    }
}
pub fn install(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "连接", true, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "打开主窗口", true, None::<&str>)?;
    let resources = MenuItem::with_id(app, "resources", "实验室资源", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "退出 Rela", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&toggle, &open, &resources, &sep, &quit])?;
    TrayIconBuilder::with_id("connection")
        .icon(app.default_window_icon().unwrap().clone())
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip("Rela · 未连接")
        .on_menu_event(|app, e| match e.id().as_ref() {
            "open" => show(app, Some("home")),
            "resources" => show(app, Some("resources")),
            "quit" => {
                let _ = worker::submit(app, Action::Quit);
            }
            "toggle" => {
                let s = app.state::<Backend>().lock().snapshot.clone();
                if s.has_credential {
                    if s.connection.stage == Stage::Stopping {
                        return;
                    }
                    let a = if s.connection.stage == Stage::Connected
                        || s.connection.stage.transitioning()
                    {
                        Action::Disconnect
                    } else if s.connection.stage == Stage::Failed {
                        Action::Reconnect
                    } else {
                        Action::Connect
                    };
                    let _ = worker::submit(app, a);
                } else {
                    show(app, Some("home"));
                }
            }
            _ => (),
        })
        .on_tray_icon_event(|tray, e| {
            if matches!(
                e,
                TrayIconEvent::Click {
                    button: MouseButton::Left,
                    button_state: MouseButtonState::Up,
                    ..
                }
            ) {
                show(tray.app_handle(), None);
            }
        })
        .build(app)?;
    app.manage(Items { toggle });
    Ok(())
}
pub fn refresh(app: &AppHandle, s: &Snapshot) {
    let stage = s.connection.stage;
    let note = match stage {
        Stage::Idle => "未连接",
        Stage::Connected => "已连接",
        Stage::Failed => s
            .connection
            .error
            .as_ref()
            .map_or("连接失败", |e| e.message),
        Stage::Stopping => "正在断开",
        Stage::Deploying => "正在部署网络引擎",
        Stage::Starting => "正在启动网络服务",
        Stage::ConnectingPeer => "正在连接实验室节点",
        Stage::AcquiringIp => "正在分配虚拟 IP",
        Stage::WaitingTun => "正在等待虚拟网卡就绪",
    };
    let tip = format!(
        "Rela · {note}{}",
        s.connection
            .virtual_ip
            .map(|ip| format!(" ({ip})"))
            .unwrap_or_default()
    );
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(tray) = handle.tray_by_id("connection") {
            let _ = tray.set_tooltip(Some(tip));
        }
        if let Some(items) = handle.try_state::<Items>() {
            let _ = items.toggle.set_text(if stage == Stage::Connected {
                "断开连接"
            } else if stage.transitioning() {
                "取消连接"
            } else {
                "连接"
            });
            let _ = items.toggle.set_enabled(stage != Stage::Stopping);
        }
    });
}
