use pappus_core::config::config_path;
use pappus_core::config::model::ProxyMode;
use pappus_core::config::store::ConfigStore;
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Emitter, Manager, Runtime};

pub fn build_tray<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let menu = build_menu(app)?;

    let mut builder = TrayIconBuilder::with_id("main-tray")
        .menu(&menu)
        .show_menu_on_left_click(true)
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
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;
    Ok(())
}

pub fn refresh_tray_servers<R: Runtime>(app: &AppHandle<R>) {
    if let Some(tray) = app.tray_by_id("main-tray") {
        let Ok(menu) = build_menu(app) else {
            return;
        };
        let _ = tray.set_menu(Some(menu));
    }
}

fn build_menu<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
    let cfg = ConfigStore::new(config_path()).load().unwrap_or_default();

    let zh = cfg.i18n != "en";
    let label = |cn, en| if zh { cn } else { en };
    let running = app
        .state::<crate::commands::AppState>()
        .enabled
        .try_lock()
        .map(|v| *v)
        .unwrap_or(false);
    let toggle = MenuItem::with_id(
        app,
        "toggle-proxy",
        if running {
            label("关闭代理", "Stop proxy")
        } else {
            label("开启代理", "Start proxy")
        },
        running || cfg.selected_server.is_some(),
        None::<&str>,
    )?;
    let mode = Submenu::with_id(app, "mode", label("代理模式", "Mode"), true)?;
    for (id, name, target) in [
        ("mode-local", label("直连", "Direct"), ProxyMode::Local),
        (
            "mode-manual",
            label("仅本地端口", "Local ports"),
            ProxyMode::Manual,
        ),
        ("mode-global", label("全局", "Global"), ProxyMode::Global),
        ("mode-pac", "PAC", ProxyMode::Pac),
    ] {
        mode.append(&CheckMenuItem::with_id(
            app,
            id,
            name,
            true,
            cfg.mode == target,
            None::<&str>,
        )?)?;
    }
    let servers = Submenu::with_id(
        app,
        "servers",
        label("节点", "Nodes"),
        cfg.all_servers().next().is_some(),
    )?;
    let append = |parent: &Submenu<R>, s: &pappus_core::config::model::Server| {
        parent.append(&CheckMenuItem::with_id(
            app,
            format!("select-{}", s.id),
            s.name.replace('&', "&&"),
            true,
            cfg.selected_server.as_ref() == Some(&s.id),
            None::<&str>,
        )?)
    };
    for s in &cfg.servers {
        append(&servers, s)?;
    }
    for sub in &cfg.subscriptions {
        let group = Submenu::with_id(
            app,
            format!("feed-{}", sub.id),
            sub.name.replace('&', "&&"),
            !sub.nodes.is_empty(),
        )?;
        for node in &sub.nodes {
            append(&group, node)?;
        }
        servers.append(&group)?;
    }
    let open = MenuItem::with_id(
        app,
        "open",
        label("打开 Pappus", "Open Pappus"),
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", label("退出", "Quit"), true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    Menu::with_items(app, &[&toggle, &mode, &servers, &sep, &open, &quit])
}
