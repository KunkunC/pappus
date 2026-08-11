use pappus_core::config::config_path;
use pappus_core::config::model::ProxyMode;
use pappus_core::config::store::ConfigStore;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub fn build_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let menu = build_menu(app)?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle-proxy" => {
                let _ = app.emit("tray-toggle-proxy", ());
            }
            id if id.starts_with("select-") => {
                let server_id = id.trim_start_matches("select-").to_string();
                let _ = app.emit("tray-select-server", server_id);
            }
            id if id.starts_with("mode-") => {
                let mode = id.trim_start_matches("mode-").to_string();
                let _ = app.emit("tray-set-mode", mode);
            }
            "open" => {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.unminimize();
                    let _ = w.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                refresh_tray_servers(app);
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn refresh_tray_servers<R: Runtime>(app: &AppHandle<R>) {
    let Ok(menu) = build_menu(app) else {
        return;
    };
    if let Some(tray) = app.tray_by_id("main-tray") {
        let _ = tray.set_menu(Some(menu));
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let cfg = ConfigStore::new(config_path()).load().unwrap_or_default();

    let toggle = CheckMenuItem::with_id(
        app,
        "toggle-proxy",
        "Proxy",
        true,
        cfg.mode != ProxyMode::Manual,
        None::<&str>,
    )?;

    let mode = Submenu::with_id(app, "mode", "Mode", true)?;
    for (id, label, target) in [
        ("mode-global", "Global", ProxyMode::Global),
        ("mode-pac", "PAC", ProxyMode::Pac),
        ("mode-manual", "Manual", ProxyMode::Manual),
    ] {
        let item = CheckMenuItem::with_id(app, id, label, true, cfg.mode == target, None::<&str>)?;
        mode.append(&item)?;
    }

    let servers = Submenu::with_id(app, "servers", "Servers", true)?;
    for s in &cfg.servers {
        let item = MenuItem::with_id(
            app,
            format!("select-{}", s.id),
            s.name.clone(),
            true,
            None::<&str>,
        )?;
        servers.append(&item)?;
    }

    let open = MenuItem::with_id(app, "open", "Open Pappus", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&toggle, &mode, &servers, &sep, &open, &quit])
}
