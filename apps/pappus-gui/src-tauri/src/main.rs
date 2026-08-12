#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod tray;

use commands::AppState;
use pappus_core::backend::manager::CoreManager;
use pappus_core::config::store::ConfigStore;
use pappus_core::config::{config_dir, config_path, lock_path};
use pappus_core::logging::init_logging;
use pappus_core::system_proxy::default_proxy;
use tauri::{Manager, RunEvent};

fn main() {
    let store = ConfigStore::new(config_path());
    let cfg = store.load().unwrap_or_default();
    let logs = init_logging(&cfg.logs, &config_dir().join("logs"));
    let stale = CoreManager::cleanup_stale_kernels();
    if stale > 0 {
        tracing::warn!(
            stale,
            "removed stale sing-box processes left by previous exit"
        );
    }
    let mut manager = CoreManager::new();
    let _ = manager.acquire_lock(&lock_path());
    tauri::Builder::default()
        .manage(AppState {
            manager: tokio::sync::Mutex::new(manager),
            logs,
            pac: tokio::sync::Mutex::new(None),
            warning: tokio::sync::Mutex::new(None),
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::get_subscriptions,
            commands::add_subscription,
            commands::refresh_subscription,
            commands::remove_subscription,
            commands::add_server,
            commands::update_server,
            commands::remove_server,
            commands::select_server,
            commands::set_proxy_enabled,
            commands::test_latency,
            commands::generate_qrcode,
            commands::decode_qrcode_image,
            commands::capture_qrcode,
            commands::get_logs,
            commands::clear_logs,
            commands::parse_share_link,
            commands::set_locale,
            commands::get_traffic,
            commands::get_settings,
            commands::update_settings,
            commands::set_mode,
        ])
        .setup(|app| {
            tray::build_tray(app.handle())?;
            tray::refresh_tray_servers(app.handle());
            // 系统代理自动对账：每 20 秒检查一次
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let mut tick = tokio::time::interval(std::time::Duration::from_secs(20));
                tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
                loop {
                    tick.tick().await;
                    let app2 = handle.clone();
                    let state = app2.state::<AppState>();
                    commands::reconcile_system_proxy(&state).await;
                }
            });
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| {
            if let RunEvent::ExitRequested { .. } = event {
                cleanup_on_exit(app);
            }
        });
}

fn cleanup_on_exit(app: &tauri::AppHandle) {
    tracing::info!("app exit: stopping kernel, pac server and restoring system proxy");
    let state = app.state::<AppState>();
    if let Ok(rt) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        rt.block_on(async {
            let mut manager = state.manager.lock().await;
            let _ = manager.stop().await;
            drop(manager);
            if let Some((_, tx)) = state.pac.lock().await.take() {
                let _ = tx.send(true);
            }
        });
    }
    if let Ok(proxy) = default_proxy() {
        let _ = proxy.clear();
    }
}
